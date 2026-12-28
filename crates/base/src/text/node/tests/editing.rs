use super::*;

#[test]
fn block_plugin_empty_endpoint_suppresses_virtualized_copy_fallback() {
    let state = BlockState::default();
    let block = BlockNode::Custom {
        node: MarkdownNode::new("math", ())
            .text("formula")
            .markdown("$$formula$$"),
        state: state.clone(),
    };
    let after = CodeBlock::from_code("after", None::<SharedString>);
    after.set_selection(0..5);
    let document = crate::text::document::ParsedDocument {
        blocks: Arc::new(vec![block, BlockNode::CodeBlock(after)]),
        ..Default::default()
    };
    assert!(
        document
            .selected_text(SelectionFormat::Plain, Some(0..=1))
            .contains("formula")
    );
    state.set_selection(Some(BlockSelection::Empty));
    assert!(document.blocks[0].has_selection());
    for format in [SelectionFormat::Plain, SelectionFormat::Source] {
        let text = document.selected_text(format, Some(0..=1));
        assert!(text.contains("after"));
        assert!(!text.contains("formula"));
    }
}

#[test]
fn block_plugin_geometry_selects_whole_blocks_in_both_drag_directions() {
    let bounds = Bounds::new(gpui::point(px(10.), px(20.)), gpui::size(px(100.), px(40.)));
    let inside = bounds.center();
    let above = gpui::point(px(0.), px(0.));
    let below = gpui::point(px(0.), px(80.));
    for (start, end) in [(above, inside), (inside, below), (above, below)] {
        assert!(custom_block_is_selected(bounds, start, end));
        assert!(custom_block_is_selected(bounds, end, start));
    }
    assert!(!custom_block_is_selected(bounds, inside, inside));
    // Pointer travel during a click, and any drag that never leaves the
    // block, select nothing.
    for (start, end) in [
        (inside, inside + gpui::point(px(1.), px(0.))),
        (
            bounds.origin,
            bounds.bottom_right() - gpui::point(px(1.), px(1.)),
        ),
    ] {
        assert!(!custom_block_is_selected(bounds, start, end));
        assert!(!custom_block_is_selected(bounds, end, start));
    }
    assert!(!custom_block_is_selected(
        bounds,
        gpui::point(px(150.), px(30.)),
        gpui::point(px(160.), px(40.))
    ));
}

#[test]
fn consecutive_inline_objects_copy_atomically_without_neighboring_text() {
    let first = InlineNode::custom(MarkdownNode::new("math", ()).text("甲²").markdown("$甲^2$"));
    let second = InlineNode::custom(MarkdownNode::new("math", ()).text("b").markdown("$b$"));
    *first.custom_selection.lock().unwrap() = true;
    *second.custom_selection.lock().unwrap() = true;
    let paragraph = Paragraph {
        children: vec![first, second],
        ..Default::default()
    };
    assert_eq!(paragraph.selected_text(), "甲²b");
    assert_eq!(paragraph.selected_source(), "$甲^2$$b$");
    assert!(paragraph.has_selection());
    paragraph.clear_selection();
    assert_eq!(paragraph.selected_text(), "");
    assert_eq!(paragraph.selected_source(), "");
    assert!(!paragraph.has_selection());
}

#[test]
fn link_hook_replaces_or_drops_links_and_the_cache_follows_it() {
    use gpui::{Empty, TestApp};
    let mut app = TestApp::new();
    let mut window = app.open_window(|_, _| Empty);
    window.update(|_, _, cx| {
        cx.set_global(crate::Theme::default());
        let link = |url: &str| {
            TextMark::default().link(LinkMark {
                url: url.to_string().into(),
                ..Default::default()
            })
        };
        let mut by_reference = TextMark::default();
        by_reference.link = Some(LinkMark {
            identifier: Some("ref".into()),
            ..Default::default()
        });
        // "live dead cited": three links, the last a reference link.
        let paragraph = Paragraph {
            children: vec![InlineNode::new("live dead cited").marks(vec![
                (0..4, link("https://live.example")),
                (5..9, link("app://dead")),
                (10..15, by_reference.clone()),
            ])],
            ..Default::default()
        };
        let mut node_cx = NodeContext::default();
        node_cx.link_refs.insert(
            "ref".into(),
            LinkMark {
                url: "https://cited.example".into(),
                ..Default::default()
            },
        );
        let underlined = |highlights: &[(Range<usize>, InlineHighlight)], at: usize| {
            highlights.iter().any(|(range, highlight)| {
                range.contains(&at) && highlight.style.underline.is_some()
            })
        };

        let (_, highlights, links) = paragraph.plain_render(&node_cx, cx);
        assert_eq!(links.len(), 3, "without a hook every link is drawn");
        assert_eq!(links[2].1.url.as_ref(), "https://cited.example");
        assert!(underlined(&highlights, 5));

        // The hook sees resolved URLs; it drops `app://` and rewrites the
        // reference link.
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let recorded = seen.clone();
        node_cx.link_hook = Some(Arc::new(move |link: &Link, _: &App| {
            recorded.lock().unwrap().push(link.url.to_string());
            if link.url.starts_with("app://") {
                None
            } else if link.url.contains("cited") {
                Some(link.clone().url("https://moved.example"))
            } else {
                Some(link.clone())
            }
        }));
        let (_, highlights, links) = paragraph.plain_render(&node_cx, cx);
        let drawn: Vec<_> = links
            .iter()
            .map(|(range, link)| (range.clone(), link.url.to_string()))
            .collect();
        assert_eq!(
            drawn,
            [
                (0..4, "https://live.example".to_string()),
                (10..15, "https://moved.example".to_string()),
            ],
            "the cached render must follow the hook"
        );
        assert!(underlined(&highlights, 0) && underlined(&highlights, 10));
        assert!(!underlined(&highlights, 5), "a dropped link is plain text");
        assert!(
            seen.lock()
                .unwrap()
                .contains(&"https://cited.example".to_string())
        );

        // Inline code sends the paragraph through the inline flow, which
        // must apply the hook too; so must a linked custom inline.
        let flow = Paragraph {
            children: vec![
                InlineNode::new("dead").marks(vec![(0..4, link("app://dead"))]),
                InlineNode::new("code").marks(vec![(0..4, TextMark::default().code())]),
                InlineNode::custom(MarkdownNode::new("test", ()).text("x"))
                    .marks(vec![(0..1, link("app://dead"))]),
                InlineNode::custom(MarkdownNode::new("test", ()).text("y"))
                    .marks(vec![(0..1, by_reference)]),
            ],
            ..Default::default()
        };
        let items = flow.inline_flow_items(None, &[], &[], &node_cx, cx);
        for item in &items {
            if let InlineFlowItem::Text { links, .. } = item {
                assert!(links.is_empty(), "dropped link survived in the inline flow");
            }
        }
        let objects: Vec<_> = items
            .iter()
            .filter_map(|item| match item {
                InlineFlowItem::Object { link, .. } => {
                    Some(link.as_ref().map(|l| l.url.to_string()))
                }
                _ => None,
            })
            .collect();
        assert_eq!(objects, [None, Some("https://moved.example".to_string())]);
    });
}

#[test]
fn a_new_highlighter_replaces_styles_instead_of_reusing_the_cache() {
    // Swapping the highlighter is how a theme change reaches a code block:
    // the parsed document is untouched, so the styles must come from the
    // new highlighter rather than from the styles cached for the old one.
    let light: Arc<CodeBlockHighlighterFn> = Arc::new(|_| {
        vec![(
            0..2,
            HighlightStyle {
                color: Some(gpui::rgb(0x0000ff).into()),
                ..Default::default()
            },
        )]
    });
    let dark: Arc<CodeBlockHighlighterFn> = Arc::new(|_| {
        vec![(
            0..2,
            HighlightStyle {
                color: Some(gpui::rgb(0xffff00).into()),
                ..Default::default()
            },
        )]
    });
    let block = CodeBlock::from_code("42", Some("json"));

    let light_styles = block.highlighted_styles(&light);
    let dark_styles = block.highlighted_styles(&dark);

    assert_eq!(light_styles[0].1.color, Some(gpui::rgb(0x0000ff).into()));
    assert_eq!(dark_styles[0].1.color, Some(gpui::rgb(0xffff00).into()));
    assert_eq!(block.code(), "42", "the document must survive the swap");
}

#[test]
fn reconstruct_markdown_emits_unmarked_text_verbatim() {
    // "a b c": plain, code, plain across three runs concatenated.
    let text = "a b c";
    let marks = vec![(2..3, TextMark::default().code())];
    assert_eq!(reconstruct_markdown(text, &marks, 0..5), "a `b` c");
    // Selecting only the plain tail.
    assert_eq!(reconstruct_markdown(text, &marks, 3..5), " c");
}

#[test]
fn document_selected_source_includes_enclosed_image() {
    use crate::text::document::ParsedDocument;

    // A standalone image between two selected paragraphs is covered by the
    // selection, so it is copied whole even though it holds no selection of
    // its own — straight out of the source the parser located it in.
    let source = "before\n\n![alt](https://example.com/i.png)\n\nafter";
    let image_markdown = "![alt](https://example.com/i.png)";
    let start = source.find(image_markdown).unwrap();
    let mut image = image_paragraph("alt", "https://example.com/i.png");
    image.span = Some(Span {
        start,
        end: start + image_markdown.len(),
    });

    let document = ParsedDocument {
        source: source.into(),
        blocks: vec![
            BlockNode::Paragraph(selected_paragraph("before")),
            BlockNode::Paragraph(image),
            BlockNode::Paragraph(selected_paragraph("after")),
        ]
        .into(),
    };
    assert_eq!(
        document.selected_text(SelectionFormat::Source, None),
        "before\n\n![alt](https://example.com/i.png)\n\nafter"
    );
}

#[test]
fn document_selected_source_drops_unenclosed_image() {
    use crate::text::document::ParsedDocument;

    // An image after the only selected block, with nothing selected after
    // it, is not enclosed and is dropped.
    let document = ParsedDocument {
        source: String::new().into(),
        blocks: vec![
            BlockNode::Paragraph(selected_paragraph("before")),
            BlockNode::Paragraph(image_paragraph("alt", "u")),
        ]
        .into(),
    };
    assert_eq!(
        document.selected_text(SelectionFormat::Source, None),
        "before"
    );
}

#[test]
fn code_block_selected_source_wraps_in_fence_with_lang() {
    let block = selected_code_block("let x = 1;\n", Some("rust"));
    let code = block.selected_text(SelectionFormat::Plain);
    let code_trimmed = code.trim_end_matches('\n');
    // The source wraps the (trailing-newline-trimmed) selected code in a
    // fenced block carrying the language; the block arm adds one trailing
    // newline.
    assert_eq!(
        block.selected_text(SelectionFormat::Source),
        format!("```rust\n{}\n```\n", code_trimmed)
    );
    assert!(
        block
            .selected_text(SelectionFormat::Source)
            .starts_with("```rust\n")
    );
    assert!(
        block
            .selected_text(SelectionFormat::Source)
            .trim_end()
            .ends_with("\n```")
    );
}

#[test]
fn code_block_selected_source_without_lang() {
    let block = selected_code_block("plain\n", None);
    let code_trimmed = block.selected_text(SelectionFormat::Plain);
    let code_trimmed = code_trimmed.trim_end_matches('\n');
    assert_eq!(
        block.selected_text(SelectionFormat::Source),
        format!("```\n{}\n```\n", code_trimmed)
    );
}

#[test]
fn document_selected_source_joins_blocks_with_blank_line() {
    use crate::text::document::ParsedDocument;

    // A heading, a paragraph, and a two-item ordered list, each fully
    // selected. Top-level blocks must be separated by a blank line so the
    // copied Markdown re-renders with the same structure.
    let document = ParsedDocument {
        source: String::new().into(),
        blocks: vec![
            BlockNode::Heading {
                level: 1,
                children: selected_paragraph("Title"),
                span: None,
            },
            BlockNode::Paragraph(selected_paragraph("A paragraph.")),
            selected_code_block("let x = 1;\n", Some("rust")),
            BlockNode::List {
                ordered: true,
                start: Some(1),
                span: None,
                children: vec![
                    BlockNode::ListItem {
                        children: vec![BlockNode::Paragraph(selected_paragraph("one"))],
                        spread: false,
                        checked: None,
                        task_marker: None,
                        span: None,
                    },
                    BlockNode::ListItem {
                        children: vec![BlockNode::Paragraph(selected_paragraph("two"))],
                        spread: false,
                        checked: None,
                        task_marker: None,
                        span: None,
                    },
                ],
            },
        ]
        .into(),
    };

    assert_eq!(
        document.selected_text(SelectionFormat::Source, None),
        "# Title\n\nA paragraph.\n\n```rust\nlet x = 1;\n```\n\n1. one\n2. two"
    );
}
