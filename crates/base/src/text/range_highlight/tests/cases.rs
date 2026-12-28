use super::*;

#[test]
fn table_row_index_keeps_empty_cells_in_their_row() {
    let source = "| a | b |\n|---|---|\n| é |   |\n|   |   |\n| c | d |\n";
    let document = parse(source);
    let remap = LeafRemap::new(&document, &document, false);
    assert_eq!(remap.table_rows.len(), 4);
    let ends = [Some("b"), Some("é"), None, Some("d")];
    for (row, text) in ends.into_iter().enumerate() {
        let expected = text.map(|text| source.find(text).unwrap() + text.len());
        for column in 0..2 {
            let key = TextLeafKey::table_cell(0, row * 2 + column);
            assert_eq!(remap.row_source_end(key), expected, "{key:?}");
        }
    }
    assert_eq!(remap.row_source_end(TextLeafKey::table_cell(0, 8)), None);
}

#[test]
fn table_row_index_finds_nested_tables_without_crossing_between_them() {
    let source = concat!(
        "| a |\n|---|\n| b |\n\n",
        "> | c |\n> |---|\n> | d |\n\n",
        "- | e |\n  |---|\n  | f |\n",
    );
    let document = parse(source);
    let remap = LeafRemap::new(&document, &document, false);
    assert_eq!(remap.table_rows.len(), 6);
    for (header, body) in [("a", "b"), ("c", "d"), ("e", "f")] {
        let start = source.find(&format!("| {header} |")).unwrap();
        for (cell, text) in [header, body].into_iter().enumerate() {
            let key = TextLeafKey::table_cell(start, cell);
            assert_eq!(
                remap.row_source_end(key),
                Some(source.find(text).unwrap() + text.len()),
            );
        }
        assert_eq!(
            remap.row_source_end(TextLeafKey::table_cell(start, 2)),
            None
        );
        assert_eq!(
            remap.row_source_end(TextLeafKey::table_cell(start + 1, 0)),
            None
        );
    }
}

#[test]
fn long_and_wide_tables_remap_highlights_by_whole_rows() {
    for (rows, columns) in [(4096, 1), (2, 1024), (64, 16)] {
        let row = format!("|{}\n", " x |".repeat(columns));
        let separator = format!("|{}\n", "---|".repeat(columns));
        let source = format!("{row}{separator}{}", row.repeat(rows));
        let old = parse(&source);
        let mut changed = source;
        // Even unchanged cells earlier in the edited row must lose their
        // highlights, as must the unchanged rows that follow it.
        let edit = row.len() + separator.len() + row.rfind('x').unwrap();
        changed.replace_range(edit..edit + 1, "y");
        let new = parse(&changed);
        let remap = LeafRemap::new(&old, &new, false);
        assert_eq!(remap.table_rows.len(), rows + 1);
        let frame = RangeHighlightFrame {
            leaves: remap
                .old_leaves
                .iter()
                .map(|(key, _)| (*key, vec![(0..1, hsla(0.15, 1., 0.5, 0.4))]))
                .collect(),
        };
        assert_eq!(frame.leaves.len(), (rows + 1) * columns);
        let kept = frame.remap(&remap).unwrap();
        assert_eq!(kept.leaves.len(), columns);
        for column in 0..columns {
            assert_eq!(
                kept.backgrounds(TextLeafKey::table_cell(0, column)),
                &[(0..1, hsla(0.15, 1., 0.5, 0.4))],
            );
        }
    }
}

#[test]
fn append_remapping_does_not_build_a_table_row_index() {
    let source = "| a |\n|---|\n| b |\n\n| c |\n|---|\n| d |\n";
    let old = parse(source);
    let new = parse(&format!("{source}| e |\n"));
    let remap = LeafRemap::new(&old, &new, true);
    assert!(remap.table_rows.is_empty());
    let first = TextLeafKey::table_cell(0, 0);
    assert_eq!(remap.leaf(first), Some((first, usize::MAX)));
    let last_start = source.find("| c |").unwrap();
    for cell in 0..2 {
        let key = TextLeafKey::table_cell(last_start, cell);
        assert_eq!(remap.leaf(key), Some((key, 1)));
    }
}

#[test]
fn a_position_in_an_inline_object_moves_onto_text() {
    use super::super::{LeafSpan, TextLeafKey};
    // "ab" then two objects of 2 bytes each, then "cd".
    let leaf = |len: usize| LeafSpan {
        range: 10..10 + len,
        key: TextLeafKey::block(0),
        objects: vec![2..4, 4..6],
    };
    assert_eq!(leaf(8).text_offset_near(1), Some(1));
    // Onto the text after the objects.
    assert_eq!(leaf(8).text_offset_near(3), Some(6));
    assert_eq!(leaf(8).text_offset_near(5), Some(6));
    // At the end of the leaf, onto the text before them.
    assert_eq!(leaf(6).text_offset_near(5), Some(1));
}

#[test]
fn range_highlight_requires_a_background() {
    let color = hsla(0.15, 1., 0.5, 0.4);
    let highlight = RangeHighlight::new(2..5, color);
    assert_eq!(highlight.range(), 2..5);
    assert_eq!(highlight.background(), color);
}

#[test]
fn source_rendering_nothing_converts_to_none() {
    for (markdown, needle) in [
        ("# Title", "# "),
        ("hello **world**", "**"),
        ("a ~~b~~ c", "~~"),
        ("- item", "- "),
        ("1. item", "1. "),
        ("- [x] done", "[x] "),
        ("> quote", "> "),
        ("```rust\nlet x\n```", "```rust\n"),
        ("```rust\nlet x\n```", "\n```"),
        ("| a | b |\n|---|---|\n| c | d |", "|---|---|"),
        ("| a | b |\n|---|---|\n| c | d |", " | "),
        (
            "see [docs](https://example.com) now",
            "(https://example.com)",
        ),
        ("a ![alt](image.png) b", "![alt](image.png)"),
        ("a\n\n---\n\nb", "---"),
        (
            "para\n\n[ref]: https://example.com",
            "[ref]: https://example.com",
        ),
    ] {
        assert_eq!(
            converted_needle(markdown, needle),
            None,
            "{needle:?} of {markdown:?}"
        );
    }
}

#[test]
fn delimiters_in_a_range_add_nothing() {
    let markdown = "hello **world** and `code`";
    assert_eq!(
        converted(markdown, 0..markdown.len()).as_deref(),
        Some("hello world and code")
    );
    assert_eq!(
        converted_needle(markdown, "**world**").as_deref(),
        Some("world")
    );
    assert_eq!(
        converted_needle(markdown, "o **wor").as_deref(),
        Some("o wor")
    );
    assert_eq!(
        converted_needle(markdown, "`code`").as_deref(),
        Some("code")
    );
    assert_eq!(
        converted_needle("# **Title**", "# **Title**").as_deref(),
        Some("Title")
    );
    assert_eq!(
        converted_needle("see [the docs](https://x.y) now", "[the docs](https://x.y)").as_deref(),
        Some("the docs")
    );
}

#[test]
fn repeated_text_converts_to_the_occurrence_addressed() {
    let markdown = "foo **foo** foo";
    let text = rendered(parse(markdown));
    assert_eq!(text.as_str(), "foo foo foo\n");
    assert_eq!(text.range_for_source(nth(markdown, "foo", 0)), Some(0..3));
    assert_eq!(text.range_for_source(nth(markdown, "foo", 1)), Some(4..7));
    assert_eq!(text.range_for_source(nth(markdown, "foo", 2)), Some(8..11));
}

#[test]
fn fenced_code_backslashes_convert_individually() {
    let markdown = "```\na\\\\b\n```";
    let text = rendered(parse(markdown));
    assert_eq!(text.range_for_source(5..6), Some(1..2));
    assert_eq!(text.range_for_source(6..7), Some(2..3));
    assert_eq!(text.range_for_source(5..7), Some(1..3));
}

#[test]
fn literal_code_escapes_convert_individually() {
    for (markdown, first, second, rendered_start) in [
        ("`a\\\\b`", 2, 3, 1),
        (r"`a\*b`", 2, 3, 1),
        ("    one\n    a\\\\b", 13, 14, 5),
        ("- ```\n  a\\\\b\n  ```", 9, 10, 1),
        ("> ```\n> a\\\\b\n> ```", 9, 10, 1),
        ("```\na\\*b\n```", 5, 6, 1),
        ("```\na\\\\b\r\n```", 5, 6, 1),
        ("```\na\\\\\nb\n```", 5, 6, 1),
    ] {
        let text = rendered(parse(markdown));
        assert_eq!(
            text.range_for_source(first..first + 1),
            Some(rendered_start..rendered_start + 1),
            "{markdown:?}"
        );
        assert_eq!(
            text.range_for_source(second..second + 1),
            Some(rendered_start + 1..rendered_start + 2),
            "{markdown:?}"
        );
    }
    let text = rendered(parse(r"a\*b"));
    assert_eq!(text.range_for_source(1..2), Some(1..2));
    assert_eq!(text.range_for_source(2..3), Some(1..2));
    let text = rendered(parse("```\na\\\\\nb\n```"));
    assert_eq!(text.range_for_source(7..8), Some(3..4));
    assert_eq!(text.range_for_source(8..9), Some(4..5));
}

#[test]
fn a_character_converts_when_any_of_its_source_is_in_the_range() {
    // `&amp;` renders `&`: its name alone still renders that `&`.
    assert_eq!(converted_needle("a &amp; b", "amp").as_deref(), Some("&"));
    assert_eq!(converted_needle("a &amp; b", "&amp;").as_deref(), Some("&"));
    assert_eq!(
        converted_needle("&#65;&#x42;", "&#x42;").as_deref(),
        Some("B")
    );
    // `\*` renders `*`, from either of its characters.
    assert_eq!(converted_needle(r"a \* b", r"\").as_deref(), Some("*"));
    assert_eq!(converted_needle(r"a \* b", "*").as_deref(), Some("*"));
    // Text after an escape that starts a text node still converts
    // character for character.
    assert_eq!(converted_needle(r"\*abc", "b").as_deref(), Some("b"));
    assert_eq!(converted_needle(r"**\*abc**", "*a").as_deref(), Some("*a"));
    // A soft line break renders a space from the newline.
    assert_eq!(converted_needle("soft\nbreak", "\n").as_deref(), Some(" "));
    assert_eq!(
        converted_needle("soft\r\nbreak", "\r\n").as_deref(),
        Some(" ")
    );
    assert_eq!(
        converted_needle("soft\r\nbreak", "\n").as_deref(),
        Some(" ")
    );
}

#[test]
fn a_decoded_entity_converts_only_as_a_whole() {
    // `&acE;` decodes to `∾̳`, whose two characters take as many bytes
    // as the entity's source, but not character for character.
    let markdown = "a &acE; b";
    let text = rendered(parse(markdown));
    assert_eq!(text.as_str(), "a ∾̳ b\n");
    assert_eq!(converted_needle(markdown, "a").as_deref(), Some("a"));
    assert_eq!(converted_needle(markdown, "b").as_deref(), Some("b"));
    assert_eq!(converted_needle(markdown, "cE").as_deref(), Some("∾̳"));
    assert_eq!(converted_needle(markdown, "&acE;").as_deref(), Some("∾̳"));
    assert_eq!(converted_needle(markdown, "a &a").as_deref(), Some("a ∾̳"));
}

#[test]
fn multibyte_text_converts_on_character_boundaries() {
    let markdown = "中文 **粗体** 🎉 é";
    assert_eq!(converted_needle(markdown, "粗").as_deref(), Some("粗"));
    assert_eq!(
        converted_needle(markdown, "文 **粗").as_deref(),
        Some("文 粗")
    );
    assert_eq!(converted_needle(markdown, "🎉").as_deref(), Some("🎉"));
    assert_eq!(converted_needle(markdown, "é").as_deref(), Some("é"));
    // A range splitting a character is not a range of the source.
    let split = nth(markdown, "粗", 0);
    assert_eq!(converted(markdown, split.start..split.start + 1), None);
    assert_eq!(converted(markdown, split.start + 1..split.end), None);
}

#[test]
fn ranges_that_are_not_ranges_of_the_source_convert_to_none() {
    let text = rendered(parse("hello world"));
    assert_eq!(text.range_for_source(3..3), None);
    assert_eq!(text.range_for_source(Range { start: 5, end: 3 }), None);
    assert_eq!(text.range_for_source(0..12), None);
    assert_eq!(text.range_for_source(20..30), None);
    assert_eq!(text.range_for_source(0..11), Some(0..11));

    let empty = rendered(parse(""));
    assert_eq!(empty.source(), "");
    assert_eq!(empty.range_for_source(0..0), None);
}

#[test]
fn a_range_across_blocks_holds_the_separators_between_them() {
    let markdown = "ab\n\ncd\n\n# ef";
    // "ab\ncd\nef\n"
    assert_eq!(
        converted_needle(markdown, "b\n\ncd\n\n# e").as_deref(),
        Some("b\ncd\ne")
    );

    let table = "| a | b |\n|---|---|\n| c | d |";
    assert_eq!(
        converted_needle(table, "b |\n|---|---|\n| c").as_deref(),
        Some("b\nc")
    );
    assert_eq!(converted_needle(table, "c | d").as_deref(), Some("c d"));

    let list = "- one\n- two\n  - three";
    assert_eq!(
        converted_needle(list, "ne\n- two\n  - th").as_deref(),
        Some("ne\ntwo\nth")
    );
}

#[test]
fn code_blocks_convert_their_body() {
    let fenced = "```rust\nlet x = 1;\nlet y = 2;\n```";
    assert_eq!(
        converted_needle(fenced, "x = 1;\nlet y").as_deref(),
        Some("x = 1;\nlet y")
    );
    assert_eq!(
        converted(fenced, 0..fenced.len()).as_deref(),
        Some("let x = 1;\nlet y = 2;")
    );
    let indented = "    let x = 1;\n    let y = 2;";
    assert_eq!(
        converted_needle(indented, "x = 1").as_deref(),
        Some("x = 1")
    );
    let tilde = "~~~\nwavy\n~~~";
    assert_eq!(converted(tilde, 0..tilde.len()).as_deref(), Some("wavy"));
}

#[test]
fn an_image_between_texts_keeps_the_range_contiguous() {
    let markdown = "a ![alt](image.png) b";
    let text = rendered(parse(markdown));
    let range = text.range_for_source(0..markdown.len()).unwrap();
    assert_eq!(&text.as_str()[range], "a  b");
}

#[test]
fn html_text_converts_nothing() {
    let html = "<p>one <b>two</b></p>";
    let document = format::html::parse(html, &mut NodeContext::default()).expect("parse HTML");
    let text = rendered(document);
    assert_eq!(text.source(), html);
    assert!(!text.is_empty());
    for start in 0..html.len() {
        for end in start + 1..=html.len() {
            assert_eq!(text.range_for_source(start..end), None, "{start}..{end}");
        }
    }
}

#[test]
fn custom_blocks_convert_whole() {
    let extensions = crate::text::MarkdownExtensions::default().block_parser(|node, cx| {
        let markdown::mdast::Node::Paragraph(paragraph) = node else {
            return None;
        };
        let [markdown::mdast::Node::Text(text)] = paragraph.children.as_slice() else {
            return None;
        };
        text.value.starts_with('$').then(|| {
            crate::text::MarkdownNode::new("ticker", ())
                .text(text.value.clone())
                .markdown(cx.node_source(node).unwrap_or_default())
        })
    });
    let markdown = "before\n\n$TSLA.US\n\nafter";
    let mut cx = NodeContext {
        markdown_extensions: extensions.into(),
        ..NodeContext::default()
    };
    let text = rendered(format::markdown::parse(markdown, &mut cx).unwrap());

    assert_eq!(text.as_str(), "before\n$TSLA.US\nafter\n");
    let ticker = nth(markdown, "$TSLA.US", 0);
    assert_eq!(text.range_for_source(ticker.clone()), Some(7..15));
    // Part of the block's source converts the whole block.
    assert_eq!(
        text.range_for_source(ticker.start + 1..ticker.start + 3),
        Some(7..15)
    );
    assert_eq!(
        text.range_for_source(nth(markdown, "re\n\n$T", 0)),
        Some(4..15)
    );
}

#[test]
fn selections_round_trip_through_source_ranges() {
    for markdown in ROUND_TRIP_CORPUS {
        assert_selections_round_trip(markdown);
    }
}
