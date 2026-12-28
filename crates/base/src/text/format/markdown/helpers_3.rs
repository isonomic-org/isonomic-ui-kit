use super::*;

/// Runs the Markdown parser, turning a panic inside it into `None`.
///
/// The parser has inputs it cannot handle and panics on instead of returning
/// an error. One is a list item whose first line opens a code fence followed
/// by an ordered item ("- ```sh" then "1. next"), which hits an
/// `unreachable!` in the parser. Text views show model output and saved
/// chats, so such text must never take the app down, and it must not crash
/// again every time the same chat is opened.
pub(super) fn to_mdast_guarded(
    source: &str,
    options: &ParseOptions,
) -> Option<Result<Node, markdown::message::Message>> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        markdown::to_mdast(source, options)
    }))
    .ok()
}

/// Removes the marker line that names a registered block surface from the
/// start of `quote`, and returns that name.
///
/// As in a GitHub alert, the marker `[!name]` is alone on the first line of
/// the first paragraph, and the lines after it are that paragraph's text. The
/// name matches ASCII-case-insensitively.
pub(super) fn take_surface_marker(
    source: &str,
    quote: &mut mdast::Blockquote,
    cx: &NodeContext,
) -> Option<SharedString> {
    let Some(Node::Paragraph(paragraph)) = quote.children.first_mut() else {
        return None;
    };
    let Some(Node::Text(text)) = paragraph.children.first_mut() else {
        return None;
    };
    let (line, rest) = match text.value.split_once('\n') {
        Some((line, rest)) => (line.strip_suffix('\r').unwrap_or(line), Some(rest)),
        None => (text.value.as_str(), None),
    };
    // An escaped `\[` or a character reference reads as the same text, but
    // writes a literal, so the marker must appear as is in the source. The
    // text of an escape starts after its backslash.
    let start = text.position.as_ref()?.start.offset;
    if source.get(..start)?.ends_with('\\') || !source.get(start..)?.starts_with(line) {
        return None;
    }
    let name = line.strip_prefix("[!")?.strip_suffix(']')?;
    let name = cx.markdown_extensions.block_surface_name(name)?;
    match rest {
        // The next line goes on in this text, which starts after the line's
        // blockquote marker in the source.
        Some(rest) => {
            let rest = rest.to_string();
            let position = text.position.as_mut()?;
            let line_start =
                source[position.start.offset..].find('\n')? + position.start.offset + 1;
            let content = source[line_start..].trim_start_matches([' ', '\t']);
            let content = content.strip_prefix('>').unwrap_or(content);
            let content = content.trim_start_matches([' ', '\t']);
            let offset = source.len() - content.len();
            position.start = Point::new(position.start.line + 1, offset - line_start + 1, offset);
            text.value = rest;
            if text.value.is_empty() {
                paragraph.children.remove(0);
            }
        }
        // The marker ends the paragraph or a hard break ends its line.
        None => match paragraph.children.get(1) {
            None => {
                paragraph.children.clear();
            }
            Some(Node::Break(_)) => {
                paragraph.children.drain(..2);
            }
            Some(_) => return None,
        },
    }
    // The paragraph starts where its first remaining child does.
    match paragraph.children.first() {
        Some(first) => {
            if let Some(start) = first.position().map(|first| first.start.clone())
                && let Some(position) = paragraph.position.as_mut()
            {
                position.start = start;
            }
        }
        None => {
            quote.children.remove(0);
        }
    }
    Some(name)
}

pub(super) fn new_span(pos: Option<markdown::unist::Position>, cx: &NodeContext) -> Option<Span> {
    let pos = pos?;

    Some(Span {
        start: cx.offset + pos.start.offset,
        end: cx.offset + pos.end.offset,
    })
}

/// The `[ ]` / `[x]` marker of a task list item, which mdast does not keep.
///
/// The marker opens the item's first paragraph. Before it in the item come
/// only the list marker, whitespace, line prefixes and link reference
/// definitions, so it is the first `[` after the definitions.
pub(super) fn task_marker_span(
    source: &str,
    item: &mdast::ListItem,
    cx: &NodeContext,
) -> Option<Span> {
    item.checked?;
    let mut from = item.position.as_ref()?.start.offset;
    for definition in item
        .children
        .iter()
        .take_while(|child| !matches!(child, Node::Paragraph(_)))
    {
        from = definition.position()?.end.offset;
    }
    let bytes = source.as_bytes();
    let open = from + bytes.get(from..)?.iter().position(|&byte| byte == b'[')?;
    let close = open + bytes[open..].iter().position(|&byte| byte == b']')?;
    Some(Span {
        start: cx.offset + open,
        end: cx.offset + close + 1,
    })
}

pub(super) fn ast_to_node(source: &str, value: mdast::Node, cx: &mut NodeContext) -> BlockNode {
    let span = new_span(value.position().cloned(), cx);
    let parse_cx = MarkdownParseContext::new(source, cx.offset);
    if let Some(mut node) = cx.markdown_extensions.parse_block(&value, &parse_cx) {
        node.set_span(span);
        return BlockNode::Custom {
            node,
            state: Default::default(),
        };
    }

    match value {
        // A root only comes at the top, where `ast_to_document` takes it.
        Node::Root(_) => BlockNode::Unknown,
        Node::Paragraph(val) => {
            let mut paragraph = Paragraph::default();
            parse_inline_children(source, &mut paragraph, &val.children, cx);
            paragraph.span = new_span(val.position, cx);
            BlockNode::Paragraph(paragraph)
        }
        Node::Blockquote(val) => {
            let children = val
                .children
                .into_iter()
                .map(|c| ast_to_node(source, c, cx))
                .collect();
            BlockNode::Blockquote {
                children,
                span: new_span(val.position, cx),
            }
        }
        Node::List(list) => {
            let children = list
                .children
                .into_iter()
                .map(|c| ast_to_node(source, c, cx))
                .collect();
            BlockNode::List {
                ordered: list.ordered,
                start: list.start,
                children,
                span: new_span(list.position, cx),
            }
        }
        Node::ListItem(val) => {
            let task_marker = task_marker_span(source, &val, cx);
            let children = val
                .children
                .into_iter()
                .map(|c| ast_to_node(source, c, cx))
                .collect();
            BlockNode::ListItem {
                children,
                spread: val.spread,
                checked: val.checked,
                task_marker,
                span: new_span(val.position, cx),
            }
        }
        Node::Break(val) => BlockNode::Break {
            html: false,
            span: new_span(val.position, cx),
        },
        Node::Code(raw) => {
            let span = new_span(raw.position, cx);
            let segments = code_source_segments(source, &raw.value, span, cx.offset);
            BlockNode::CodeBlock(
                CodeBlock::new(raw.value.into(), raw.lang.map(Into::into), span)
                    .with_meta(raw.meta.map(Into::into))
                    .source_segments(segments),
            )
        }
        Node::Heading(val) => {
            let mut paragraph = Paragraph::default();
            parse_inline_children(source, &mut paragraph, &val.children, cx);

            BlockNode::Heading {
                level: val.depth,
                children: paragraph,
                span: new_span(val.position, cx),
            }
        }
        Node::Math(val) => {
            let span = new_span(val.position, cx);
            let segments = code_source_segments(source, &val.value, span, cx.offset);
            BlockNode::CodeBlock(
                CodeBlock::new(val.value.into(), None, span).source_segments(segments),
            )
        }
        Node::Html(val) if html_shows_as_text(&val.value) => {
            let mut paragraph = Paragraph::new(val.value);
            paragraph.span = new_span(val.position, cx);
            BlockNode::Paragraph(paragraph)
        }
        Node::Html(val) => match super::super::html::parse(&val.value, cx) {
            Ok(el) => BlockNode::Root {
                children: Arc::unwrap_or_clone(el.blocks),
                span: new_span(val.position, cx),
            },
            Err(err) => {
                if cfg!(debug_assertions) {
                    tracing::warn!("error parsing html: {:#?}", err);
                }

                BlockNode::Paragraph(Paragraph::new(val.value))
            }
        },
        Node::MdxFlowExpression(val) => {
            let span = new_span(val.position, cx);
            let segments = code_source_segments(source, &val.value, span, cx.offset);
            BlockNode::CodeBlock(
                CodeBlock::new(val.value.into(), Some("mdx".into()), span)
                    .source_segments(segments),
            )
        }
        Node::Yaml(val) => BlockNode::CodeBlock(CodeBlock::new(
            val.value.into(),
            Some("yml".into()),
            new_span(val.position, cx),
        )),
        Node::Toml(val) => BlockNode::CodeBlock(CodeBlock::new(
            val.value.into(),
            Some("toml".into()),
            new_span(val.position, cx),
        )),
        Node::MdxJsxTextElement(val) => {
            let mut paragraph = Paragraph::default();
            parse_inline_children(source, &mut paragraph, &val.children, cx);
            paragraph.span = new_span(val.position, cx);
            BlockNode::Paragraph(paragraph)
        }
        Node::MdxJsxFlowElement(val) => {
            let mut paragraph = Paragraph::default();
            parse_inline_children(source, &mut paragraph, &val.children, cx);
            paragraph.span = new_span(val.position, cx);
            BlockNode::Paragraph(paragraph)
        }
        Node::ThematicBreak(val) => BlockNode::HorizontalRule {
            span: new_span(val.position, cx),
        },
        Node::Table(val) => {
            let mut table = Table::default();
            table.column_aligns = val
                .align
                .clone()
                .into_iter()
                .map(|align| align.into())
                .collect();
            val.children.iter().for_each(|c| {
                if let Node::TableRow(row) = c {
                    parse_table_row(source, &mut table, row, cx);
                }
            });
            table.span = new_span(val.position, cx);

            BlockNode::Table(table)
        }
        Node::FootnoteDefinition(def) => {
            let mut paragraph = Paragraph::default();
            let prefix = format!("[{}]: ", def.identifier);
            paragraph.push(InlineNode::new(&prefix).marks(vec![(
                0..prefix.len(),
                TextMark {
                    italic: true,
                    ..Default::default()
                },
            )]));

            parse_inline_children(source, &mut paragraph, &def.children, cx);
            paragraph.span = new_span(def.position, cx);
            BlockNode::Paragraph(paragraph)
        }
        Node::Definition(def) => BlockNode::Definition {
            identifier: def.identifier.clone().into(),
            url: def.url.clone().into(),
            title: def.title.clone().map(|s| s.into()),
            span: new_span(def.position, cx),
        },
        _ => {
            if cfg!(debug_assertions) {
                tracing::warn!("unsupported node: {:#?}", value);
            }
            BlockNode::Unknown
        }
    }
}
