use std::{ops::Range, sync::Arc};

use gpui::{EntityId, hsla};

use super::{LeafRemap, RangeHighlight, RangeHighlightFrame, RenderedText, TextLeafKey};
use crate::text::{
    document::ParsedDocument,
    format,
    node::{BlockNode, CodeBlock, NodeContext, Paragraph},
};

fn parse(markdown: &str) -> ParsedDocument {
    format::markdown::parse(markdown, &mut NodeContext::default()).expect("parse Markdown")
}

fn rendered(document: ParsedDocument) -> RenderedText {
    RenderedText::new(EntityId::from(1), 0, document, Arc::default())
}

/// The range of `markdown` holding the `nth` (zero-based) occurrence of
/// `needle`.
fn nth(markdown: &str, needle: &str, nth: usize) -> Range<usize> {
    let (start, _) = markdown
        .match_indices(needle)
        .nth(nth)
        .unwrap_or_else(|| panic!("{needle:?} occurs {nth} times in {markdown:?}"));
    start..start + needle.len()
}

/// The text rendered from `source` of `markdown`.
fn converted(markdown: &str, source: Range<usize>) -> Option<String> {
    let text = rendered(parse(markdown));
    let range = text.range_for_source(source)?;
    Some(text.as_str()[range].to_string())
}

/// The text rendered from the first occurrence of `needle` in `markdown`.
fn converted_needle(markdown: &str, needle: &str) -> Option<String> {
    converted(markdown, nth(markdown, needle, 0))
}

/// A block whose text is a leaf, in the order of the rendered text.
enum LeafNode<'a> {
    Paragraph(&'a Paragraph),
    Code(&'a CodeBlock),
}

/// The blocks holding text, the way `IndexBuilder` walks them.
fn leaf_nodes<'a>(blocks: &'a [BlockNode], leaves: &mut Vec<LeafNode<'a>>) {
    for block in blocks {
        match block {
            BlockNode::Root { children, .. }
            | BlockNode::Blockquote { children, .. }
            | BlockNode::Surface { children, .. }
            | BlockNode::List { children, .. }
            | BlockNode::ListItem { children, .. } => leaf_nodes(children, leaves),
            BlockNode::Paragraph(paragraph) => leaves.push(LeafNode::Paragraph(paragraph)),
            BlockNode::Heading { children, .. } => leaves.push(LeafNode::Paragraph(children)),
            BlockNode::Table(table) => {
                for row in &table.children {
                    for cell in &row.children {
                        leaves.push(LeafNode::Paragraph(&cell.children));
                    }
                }
            }
            BlockNode::CodeBlock(code_block) => leaves.push(LeafNode::Code(code_block)),
            _ => {}
        }
    }
    leaves.retain(|leaf| !leaf.text().is_empty());
}

/// Checks that selecting any range of `markdown`'s rendered text that
/// starts and ends inside text, and converting the source range the
/// selection reports, gives the selected range back.
///
/// The selection's source range comes from `selected_source_range`, which
/// maps the other way with code of its own, so the two check each other.
fn assert_selections_round_trip(markdown: &str) {
    let document = parse(markdown);
    let text = rendered(document.clone());
    // Only a character maps as a whole, or the characters one entity
    // decodes to: a longer piece would widen every range inside it.
    for segment in text
        .index()
        .source_map
        .iter()
        .filter(|segment| !segment.linear)
    {
        let rendered = &text.as_str()[segment.rendered.clone()];
        let source = &markdown[segment.source.clone()];
        assert!(
            rendered.chars().count() == 1 || (source.starts_with('&') && source.ends_with(';')),
            "{markdown:?}: {rendered:?} maps from {source:?} only as a whole"
        );
    }
    let mut leaves = Vec::new();
    leaf_nodes(&document.blocks, &mut leaves);
    let spans = &text.index().leaves;
    assert_eq!(leaves.len(), spans.len(), "leaves of {markdown:?}");
    let leaves = leaves
        .into_iter()
        .zip(spans.iter().map(|span| span.range.clone()))
        .collect::<Vec<_>>();
    for (_, range) in &leaves {
        assert!(text.as_str().is_char_boundary(range.start));
    }

    // Every character boundary inside a leaf, as (leaf, offset in text).
    let boundaries = leaves
        .iter()
        .enumerate()
        .flat_map(|(ix, (_, range))| {
            let leaf_text = &text.as_str()[range.clone()];
            leaf_text
                .char_indices()
                .map(|(offset, _)| offset)
                .chain([leaf_text.len()])
                .map(move |offset| (ix, range.start + offset))
        })
        .collect::<Vec<_>>();

    for (start_ix, &(first, start)) in boundaries.iter().enumerate() {
        if start == leaves[first].1.end {
            continue;
        }
        for &(last, end) in &boundaries[start_ix + 1..] {
            if end == leaves[last].1.start || end <= start {
                continue;
            }
            for (ix, (leaf, range)) in leaves.iter().enumerate() {
                let selected = (first..=last).contains(&ix).then(|| {
                    start.max(range.start) - range.start..end.min(range.end) - range.start
                });
                leaf.select(selected);
            }
            let source = document.selected_source_range().unwrap_or_else(|| {
                panic!("{markdown:?}: selecting {start}..{end} maps to no source")
            });
            // Characters that share their source, like the two an entity
            // can decode to, are only selected together.
            let expected = text
                .index()
                .source_map
                .iter()
                .filter(|segment| {
                    !segment.linear && segment.rendered.start < end && segment.rendered.end > start
                })
                .fold(start..end, |range, segment| {
                    range.start.min(segment.rendered.start)..range.end.max(segment.rendered.end)
                });
            assert_eq!(
                text.range_for_source(source.clone()),
                Some(expected),
                "{markdown:?}: selecting {:?} ({start}..{end}) reports source {:?} ({source:?})",
                &text.as_str()[start..end],
                &markdown[source.clone()],
            );
        }
    }
    for (leaf, _) in &leaves {
        leaf.select(None);
    }
}

const ROUND_TRIP_CORPUS: &[&str] = &[
    "plain text",
    "hello **world** and *em* and ~~del~~ and `code`",
    "nested **bold *and italic* text** and ***both***",
    "`` code with ` backtick `` then text",
    "# Heading with **bold**",
    "Setext heading\n===",
    "> quoted **text**\n> continued\n>\n> second paragraph",
    "- item one\n- item **two**\n  - nested *item*\n\n  continued item",
    "3. third\n4. fourth",
    "- [x] done\n- [ ] todo",
    "| a | **b** |\n|---|:---:|\n| c `d` | e |\n| | f |",
    "```rust\nlet x = 1;\n\nlet y = 2;\n```",
    "    indented code\n    more",
    "~~~\ntilde fence\n~~~",
    "a [link](https://example.com \"title\") b",
    "a [reference] b\n\n[reference]: https://example.com",
    "<https://auto.example> and https://gfm.example",
    "soft\nbreak\nlines",
    "hard  \nbreak\\\nagain",
    "trailing spaces   \nnext line",
    "escapes \\* \\_ \\` \\\\ and \\[not a link\\]",
    "\\*starts escaped and **\\*bold** and *\\_em*",
    "entity &acE; as long as its characters",
    "entities &amp; &lt; &#65; &#x42; &copy; end",
    "中文 **粗体** 和 `代码` 🎉 é and e\u{301}",
    "crlf\r\nlines\r\n\r\nnext paragraph",
    "image ![alt](image.png) between",
    "one\n\ntwo\n\n---\n\nthree",
    "# Title\n\nIntro with **bold**.\n\n- first\n- second\n\n| a | b |\n|---|---|\n| c | d |\n\n```\ncode\n```\n\n> quote",
];

mod cases;
mod state;
