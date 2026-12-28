use super::*;

/// A cheap gate before re-parsing: every inline construct starts with one of
/// these bytes (tags, emphasis, code, links, images, escapes, entities,
/// strikethrough) or is a GFM autolink literal.
pub(super) fn may_hold_inline_markup(literal: &str) -> bool {
    literal.bytes().any(|byte| {
        matches!(
            byte,
            b'<' | b'*' | b'_' | b'[' | b'`' | b'~' | b'\\' | b'!' | b'&'
        )
    }) || literal.contains("://")
        || literal.contains("www.")
}

pub(super) fn shift_positions(node: &mut Node, origin: &Point) {
    if let Some(position) = node.position_mut() {
        for point in [&mut position.start, &mut position.end] {
            let first_line = point.line == 1;
            point.offset += origin.offset;
            point.line += origin.line - 1;
            if first_line {
                point.column += origin.column - 1;
            }
        }
    }
    if let Some(children) = node.children_mut() {
        for child in children {
            shift_positions(child, origin);
        }
    }
}

/// CommonMark hands each raw inline tag over as its own `Html` node, so
/// `<strong>x</strong>` arrives as three siblings and the tags alone carry no
/// text. Pair the formatting tags this renderer knows with their closing tag
/// among the siblings and treat what lies between as a marked run, the same
/// way `**x**` is handled.
pub(super) fn inline_groups(children: &[Node]) -> Vec<InlineGroup<'_>> {
    let mut groups = Vec::with_capacity(children.len());
    let mut ix = 0;
    while ix < children.len() {
        if let Some((false, name, attrs)) = inline_html_tag(&children[ix])
            && let Some(mark) = inline_html_mark(&name, attrs)
            && let Some(close) = matching_close_tag(children, ix, &name)
        {
            groups.push(InlineGroup::Marked(mark, &children[ix + 1..close]));
            ix = close + 1;
            continue;
        }
        groups.push(InlineGroup::Node(&children[ix]));
        ix += 1;
    }
    groups
}

pub(super) fn inline_html_tag(node: &Node) -> Option<(bool, String, &str)> {
    let Node::Html(html) = node else {
        return None;
    };
    let inner = html.value.trim().strip_prefix('<')?.strip_suffix('>')?;
    if inner.ends_with('/') {
        return None;
    }
    let (closing, rest) = match inner.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, inner),
    };
    let name_len = rest.chars().take_while(char::is_ascii_alphanumeric).count();
    let name = rest[..name_len].to_ascii_lowercase();
    let attrs = rest[name_len..].trim();
    (!name.is_empty()).then_some((closing, name, attrs))
}

pub(super) fn inline_html_attr<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = attrs;
    while !rest.is_empty() {
        rest = rest.trim_start();
        let key_len = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '=' | '/' | '>'))
            .unwrap_or(rest.len());
        if key_len == 0 {
            break;
        }
        let key = &rest[..key_len];
        rest = rest[key_len..].trim_start();
        let value = if let Some(after_eq) = rest.strip_prefix('=') {
            rest = after_eq.trim_start();
            if let Some(quote) = rest
                .as_bytes()
                .first()
                .copied()
                .filter(|b| *b == b'"' || *b == b'\'')
            {
                rest = &rest[1..];
                let end = rest.find(quote as char)?;
                let value = &rest[..end];
                rest = &rest[end + 1..];
                value
            } else {
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                let value = &rest[..end];
                rest = &rest[end..];
                value
            }
        } else {
            ""
        };
        if key.eq_ignore_ascii_case(name) {
            return Some(value);
        }
    }
    None
}

pub(super) fn inline_html_mark(name: &str, attrs: &str) -> Option<TextMark> {
    Some(match name {
        "strong" | "b" => TextMark::default().bold(),
        "em" | "i" => TextMark::default().italic(),
        "u" => TextMark::default().underline(),
        "s" | "del" | "strike" => TextMark::default().strikethrough(),
        "mark" => {
            let color = super::super::html::mark_color_from_values(
                inline_html_attr(attrs, "color"),
                inline_html_attr(attrs, "style"),
            )
            .unwrap_or_else(super::super::html::default_mark_color);
            TextMark::default().highlight(color)
        }
        _ => return None,
    })
}

pub(super) fn matching_close_tag(children: &[Node], open: usize, name: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (ix, child) in children.iter().enumerate().skip(open + 1) {
        match inline_html_tag(child) {
            Some((false, tag, _)) if tag == name => depth += 1,
            Some((true, tag, _)) if tag == name => {
                if depth == 0 {
                    return Some(ix);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

pub(super) fn parse_inline_children(
    source: &str,
    paragraph: &mut Paragraph,
    children: &[Node],
    cx: &mut NodeContext,
) -> String {
    for group in inline_groups(children) {
        match group {
            InlineGroup::Node(child) => {
                parse_paragraph(source, paragraph, child, cx);
            }
            InlineGroup::Marked(mark, nodes) => {
                merge_children_with_mark(source, paragraph, nodes, mark, cx);
            }
        }
    }
    normalize_inline_boundaries(paragraph)
}

/// Drops a text node's leading white space when the previous rendered
/// character is white space or a line break, so a run folded inside its node
/// stays one space across a dropped HTML comment, and nothing follows a
/// `<br>` or a hard break indented by the space the line ending became
///. Returns the paragraph's rendered text.
///
/// The source mapping shifts with the trim: the removed white space's
/// segments and marks drop or shrink with it, so selection and copy still
/// land on the source the surviving characters were drawn from.
pub(super) fn normalize_inline_boundaries(paragraph: &mut Paragraph) -> String {
    let mut at_line_start = true;
    let mut previous_white_space = false;
    let mut text = String::new();

    for node in &mut paragraph.children {
        if node.custom.is_some() || node.image.is_some() {
            // Unknown rendered width: keep the white space around it.
            at_line_start = false;
            previous_white_space = false;
            continue;
        }
        if node.text == "\n" && node.marks.is_empty() {
            // A rendered line break, from `<br>` or a hard break. White
            // space held before it is trailing and goes with the line.
            at_line_start = true;
            previous_white_space = false;
            text.push('\n');
            continue;
        }
        let leading = node.text.len() - node.text.trim_start_matches([' ', '\t']).len();
        // Inline code keeps its white space, so the fold stops where a code
        // mark begins: `` x `  y` `` keeps the span's leading spaces even
        // though the run before it ends with one.
        let code_start = node
            .marks
            .iter()
            .filter(|(range, mark)| mark.code && range.end > 0)
            .map(|(range, _)| range.start)
            .min();
        let leading = leading.min(code_start.unwrap_or(leading));
        if leading > 0 && (at_line_start || previous_white_space) {
            trim_leading_white_space(node, leading);
        }
        if node.text.is_empty() {
            continue;
        }
        at_line_start = false;
        previous_white_space = node.text.ends_with([' ', '\t']);
        text.push_str(&node.text);
    }

    paragraph
        .children
        .retain(|node| node.custom.is_some() || node.image.is_some() || !node.text.is_empty());
    text
}

/// Removes the first `count` bytes of white space from the node's text,
/// shifting its marks and source segments over the removed range.
pub(super) fn trim_leading_white_space(node: &mut InlineNode, count: usize) {
    let old_text = std::mem::take(&mut node.text);
    node.text = old_text[count..].into();

    for (range, _) in &mut node.marks {
        let start = range.start.saturating_sub(count).min(node.text.len());
        let end = range.end.saturating_sub(count).min(node.text.len());
        *range = start..end.max(start);
    }
    node.marks.retain(|(range, _)| range.start < range.end);

    for segment in &mut node.source_segments {
        if segment.rendered.end <= count {
            // Wholly inside the dropped white space.
            segment.rendered = 0..0;
            continue;
        }
        let rendered_end = segment.rendered.end - count;
        if segment.rendered.start >= count {
            // Wholly after it: the source stays, the bytes shift.
            segment.rendered = (segment.rendered.start - count)..rendered_end;
        } else if segment.linear {
            // Straddling the cut. Linear segments map byte for byte, so the
            // dropped bytes also drop from the source; a merged run keeps
            // drawing the survivors from the bytes they came from.
            segment.source.start += count;
            segment.rendered = 0..rendered_end;
        } else {
            // A non-linear segment straddling the cut has no exact mapping
            // for its survivors; drop it rather than guess.
            segment.rendered = 0..0;
        }
    }
    node.source_segments.retain(|segment| {
        segment.rendered.start < segment.rendered.end && segment.source.start < segment.source.end
    });
}

/// Folds each run of spaces and tabs in drawn text to a single space, the
/// way `white-space: normal` renders it. Line endings have already
/// become spaces here; white space inside inline code never reaches this
/// path, and runs at a line break are dropped by
/// `normalize_inline_boundaries`.
pub(super) fn collapse_white_space(text: &str) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut in_white_space = false;
    for ch in text.chars() {
        if matches!(ch, ' ' | '\t') {
            if !in_white_space {
                collapsed.push(' ');
                in_white_space = true;
            }
        } else {
            collapsed.push(ch);
            in_white_space = false;
        }
    }
    collapsed
}

pub(super) fn parse_table_row(
    source: &str,
    table: &mut Table,
    node: &mdast::TableRow,
    cx: &mut NodeContext,
) {
    let mut row = TableRow::default();
    node.children.iter().for_each(|c| {
        match c {
            Node::TableCell(cell) => {
                parse_table_cell(source, &mut row, cell, cx);
            }
            _ => {}
        };
    });
    // GFM fixes the column count with the header/delimiter. Leave missing
    // cells implicit; the renderer places them on the shared column grid.
    row.children.truncate(table.column_aligns.len());
    table.children.push(row);
}

pub(super) fn source_char_offset(
    raw: &str,
    raw_cursor: usize,
    character: char,
    positions: &mut Option<BTreeMap<char, Vec<usize>>>,
) -> Option<usize> {
    if let Some(positions) = positions.as_ref() {
        let offsets = positions.get(&character)?;
        return offsets
            .get(offsets.partition_point(|&offset| offset < raw_cursor))
            .copied();
    }
    if let Some(offset) = raw[raw_cursor..].find(character) {
        return Some(raw_cursor + offset);
    }

    // Successful searches advance raw_cursor, so their scans do not overlap.
    // A missing character does not advance it. Index the remaining source only
    // after the first miss so later gaps cannot repeatedly scan that suffix.
    let mut indexed = BTreeMap::<char, Vec<usize>>::new();
    for (offset, character) in raw[raw_cursor..].char_indices() {
        indexed
            .entry(character)
            .or_default()
            .push(raw_cursor + offset);
    }
    *positions = Some(indexed);
    None
}

pub(super) fn mapped_inline(
    source: &str,
    text: impl Into<SharedString>,
    node: &mdast::Node,
    cx: &NodeContext,
) -> InlineNode {
    let text = text.into();
    let span = node.position().map(|position| Span {
        start: cx.offset + position.start.offset,
        end: cx.offset + position.end.offset,
    });
    let segments = source_segments(
        source,
        &text,
        span,
        cx.offset,
        matches!(node, Node::Text(_)),
    );
    InlineNode::new(text).source_segments(segments)
}

pub(super) fn append_inline_html_blocks(
    paragraph: &mut Paragraph,
    blocks: Vec<BlockNode>,
) -> Option<String> {
    let mut text = String::new();

    for block in blocks {
        match block {
            BlockNode::Root { children, .. } => {
                text.push_str(&append_inline_html_blocks(paragraph, children)?);
            }
            BlockNode::Paragraph(html_paragraph) => {
                text.push_str(&html_paragraph.text());
                for child in html_paragraph.children {
                    paragraph.push(child);
                }
            }
            BlockNode::Break { .. } => {
                text.push('\n');
                paragraph.push(InlineNode::new("\n"));
            }
            _ => return None,
        }
    }

    Some(text)
}
