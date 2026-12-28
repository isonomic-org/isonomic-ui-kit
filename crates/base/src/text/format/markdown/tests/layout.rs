use super::*;

#[test]
fn table_rows_keep_missing_cells_implicit() {
    let mut cx = NodeContext::default();
    let document = parse(
        "| A | B | C |\n| --- | --- | --- |\n| one |\n| two | three | four | ignored |\n| five | | six |\n",
        &mut cx,
    )
    .unwrap();
    let BlockNode::Table(table) = &document.blocks[0] else {
        panic!("expected table");
    };
    assert_eq!(table.column_aligns.len(), 3);
    assert_eq!(
        table
            .children
            .iter()
            .map(|row| row.children.len())
            .collect::<Vec<_>>(),
        [3, 1, 3, 3]
    );
    assert_eq!(table.children[1].children[0].children.text(), "one");
    assert_eq!(table.children[2].children[2].children.text(), "four");
    assert!(table.children[3].children[1].children.text().is_empty());
    assert_eq!(table.children[3].children[2].children.text(), "six");
}

#[test]
fn source_alignment_compacts_long_whitespace_runs() {
    for raw in [
        "a ".repeat(16_384),
        format!("a{}b", " ".repeat(32_768)),
        format!("a{}b\n", " \t".repeat(16_384)),
    ] {
        let segments = aligned_source_segments(&raw, &raw, 7, true, true);
        assert_eq!(
            segments,
            vec![SourceSegment {
                rendered: 0..raw.len(),
                source: 7..7 + raw.len(),
                linear: true,
            }]
        );
        assert!(
            segments.capacity() < 64,
            "compaction must not retain a per-character allocation"
        );
    }
}

#[test]
fn source_segments_keep_non_linear_mappings_atomic() {
    let source = r"a\* &amp; b";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let paragraph = first_paragraph(&document.blocks[0]).unwrap();
    let segments = &paragraph.children[0].source_segments;

    assert!(
        segments.len() < paragraph.children[0].text.chars().count(),
        "ordinary characters should be compacted into runs"
    );
    assert!(segments.contains(&SourceSegment {
        rendered: 1..2,
        source: 1..3,
        linear: false,
    }));
    assert!(segments.contains(&SourceSegment {
        rendered: 3..4,
        source: 4..9,
        linear: false,
    }));

    assert_eq!(select_rendered_range(source, 1..2), 1..3);
    assert_eq!(select_rendered_range(source, 3..4), 4..9);
}

/// Three shapes of white space, drawn the way a browser draws
/// CommonMark's HTML: a run of spaces folds to one, a dropped comment
/// leaves one, and nothing follows a `<br>` indented by the space its
/// line ending became.
#[test]
fn white_space_folds_like_html() {
    let mut cx = NodeContext::default();
    let document = parse(
        "two  spaces\n\nText <!-- note --> after.\n\nline one<br>\nline two",
        &mut cx,
    )
    .unwrap();
    let paragraphs: Vec<String> = document
        .blocks
        .iter()
        .filter_map(|block| match block {
            BlockNode::Paragraph(paragraph) => Some(
                paragraph
                    .children
                    .iter()
                    .map(|node| node.text.as_ref())
                    .collect(),
            ),
            _ => None,
        })
        .collect();
    assert_eq!(
        paragraphs,
        ["two spaces", "Text after.", "line one\nline two"]
    );
}

/// A code span keeps its white space, so a fold that starts when the run
/// before the span ends with a space must not reach into the span
/// either.
#[test]
fn white_space_folds_do_not_reach_into_a_code_span() {
    for (source, expected) in [
        ("x `  y`", "x   y"),
        ("`  y` x", "  y x"),
        ("x *`  y`*", "x   y"),
    ] {
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();
        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };
        let text: String = paragraph
            .children
            .iter()
            .map(|node| node.text.as_ref())
            .collect();
        assert_eq!(text, expected, "source {source:?}");
    }
}

#[test]
fn test_inline_html_image_stays_in_markdown_paragraph() {
    let mut cx = NodeContext::default();
    let document = parse(
        r#"Before <img src="https://example.com/avatar.png" alt="Avatar" width="32" height="32" /> after."#,
        &mut cx,
    )
    .unwrap();

    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("expected paragraph");
    };

    assert_eq!(paragraph.children.len(), 3);
    assert_eq!(paragraph.children[0].text.as_ref(), "Before ");
    assert_eq!(paragraph.children[2].text.as_ref(), " after.");

    let image = paragraph.children[1]
        .image
        .as_ref()
        .expect("expected inline html image");
    assert_eq!(image.url.as_ref(), "https://example.com/avatar.png");
    assert_eq!(image.width, Some(gpui::px(32.).into()));
    assert_eq!(image.height, Some(gpui::px(32.).into()));
}

#[test]
fn test_inline_html_image_without_size_stays_in_markdown_paragraph() {
    let mut cx = NodeContext::default();
    let document = parse(
        r#"Before <img src="https://github.com/identicons/aster.png"> after."#,
        &mut cx,
    )
    .unwrap();

    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("expected paragraph");
    };

    assert_eq!(paragraph.children.len(), 3);
    assert_eq!(paragraph.children[0].text.as_ref(), "Before ");
    assert_eq!(paragraph.children[2].text.as_ref(), " after.");

    let image = paragraph.children[1]
        .image
        .as_ref()
        .expect("expected inline html image");
    assert_eq!(
        image.url.as_ref(),
        "https://github.com/identicons/aster.png"
    );
    assert_eq!(image.width, None);
    assert_eq!(image.height, None);
}

#[test]
fn inline_math_is_enabled_by_default_and_respects_code_and_escapes() {
    let extensions = MarkdownExtensions::default().plugin(
        crate::text::markdown_ext::TestInlinePlugin::new("formula").parse_with(|node, _| {
            let Node::InlineMath(math) = node else {
                return None;
            };
            assert_eq!(math.value, "x");
            Some(MarkdownNode::new("formula", ()).text("formula"))
        }),
    );
    let mut cx = NodeContext {
        markdown_extensions: extensions.into(),
        ..Default::default()
    };
    let document = parse(r"$x$ `$code$` \$escaped\$", &mut cx).unwrap();
    assert_eq!(document.text(), "formula $code$ $escaped$\n");
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!()
    };
    assert_eq!(
        paragraph
            .children
            .iter()
            .filter(|node| node.custom.is_some())
            .count(),
        1
    );
}

#[test]
fn inline_extensions_preserve_nodes_inside_marks_and_global_source_ranges() {
    let source = "中文 **before $x^2$ after** and `$ignored$`";
    let extensions = MarkdownExtensions::default().plugin(
        crate::text::markdown_ext::TestInlinePlugin::new("test").parse_with(|node, cx| {
            let Node::InlineMath(math) = node else {
                return None;
            };
            assert_eq!(cx.node_source(node), Some("$x^2$"));
            Some(MarkdownNode::new("formula", math.value.clone()).text("x²"))
        }),
    );
    let mut cx = NodeContext {
        offset: 50,
        markdown_extensions: extensions.into(),
        ..Default::default()
    };
    let document = parse(source, &mut cx).unwrap();
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!()
    };
    let objects: Vec<_> = paragraph
        .children
        .iter()
        .filter_map(|node| node.custom.as_ref())
        .collect();
    assert_eq!(objects.len(), 1);
    let object = objects[0];
    let start = source.find("$x^2$").unwrap() + 50;
    assert_eq!(object.source_range(), Some(start..start + 5));
    assert_eq!(object.as_text(), "x²");
    assert_eq!(object.as_markdown(), "$x^2$");
    assert_eq!(object.accessibility_name(), "x²");
    assert_eq!(document.text(), "中文 before x² after and $ignored$\n");
    assert!(document.to_markdown().contains("**before $x^2$ after**"));
}

#[test]
fn unclaimed_inline_math_parses_its_span_as_prose() {
    // Two dollar amounts pair up into an unclaimed math span. What lies
    // between them is ordinary prose: inline HTML there must still pair
    // with the tags outside the span, and emphasis inside it must render.
    let source = "EPS of <strong>$1.56</strong> beat the <strong>$1.50</strong> consensus, *up $2*";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    assert_eq!(
        document.text(),
        "EPS of $1.56 beat the $1.50 consensus, up $2\n"
    );
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!()
    };
    assert_eq!(bold_runs(paragraph), ["$1.56", "$1.50"]);
    assert!(paragraph.children.iter().any(|node| {
        node.marks
            .iter()
            .any(|(range, mark)| mark.italic && node.text[range.clone()] == *"up $2")
    }));
    assert!(document.to_markdown().contains("$1.56"));
}

#[test]
fn claimed_inline_math_survives_prose_flattening() {
    let extensions = MarkdownExtensions::default().plugin(
        crate::text::markdown_ext::TestInlinePlugin::new("formula").parse_with(|node, _| {
            let Node::InlineMath(math) = node else {
                return None;
            };
            Some(MarkdownNode::new("formula", ()).text(format!("[{}]", math.value)))
        }),
    );
    let mut cx = NodeContext {
        markdown_extensions: extensions.into(),
        ..Default::default()
    };
    let document = parse("area $x^2$ costs $5 and $10", &mut cx).unwrap();
    assert_eq!(document.text(), "area [x^2] costs [5 and ]10\n");
}

#[test]
fn inline_html_formatting_tags_pair_across_siblings() {
    let source = "a <strong>b *c* <em>d</em></strong> e <b>f</b> <i>g</i> <del>h</del> <br> <strong>unclosed";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    // The space between the break and the next run is at a line start, so
    // it folds away.
    assert_eq!(document.text(), "a b c d e f g h \nunclosed\n");
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!()
    };
    assert_eq!(bold_runs(paragraph), ["b c d", "f"]);
    let marked = |predicate: fn(&TextMark) -> bool| -> Vec<String> {
        paragraph
            .children
            .iter()
            .flat_map(|node| {
                node.marks
                    .iter()
                    .filter(|(_, mark)| predicate(mark))
                    .map(|(range, _)| node.text[range.clone()].to_string())
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    assert_eq!(marked(|mark| mark.italic), ["c", "d", "g"]);
    assert_eq!(marked(|mark| mark.strikethrough), ["h"]);
}

#[test]
fn unclaimed_inline_math_keeps_its_literal_source() {
    // Math parsing is on by default, so prose that merely contains dollar
    // signs parses as a math node. With no plugin to render it, the text
    // must survive display and a Markdown round trip untouched.
    let source = "spent $5 and $10 today";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    assert_eq!(document.text(), "spent $5 and $10 today\n");
    assert!(document.to_markdown().contains("spent $5 and $10 today"));
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!()
    };
    assert!(paragraph.children.iter().all(|node| node.custom.is_none()));
}

#[test]
fn inline_object_markdown_roundtrip_preserves_nested_emphasis() {
    for source in [
        "*before $x$ after*",
        "*before **$x$** after*",
        "**before *$x$* after**",
    ] {
        let mut cx = NodeContext {
            markdown_extensions: MarkdownExtensions::default()
                .plugin(
                    crate::text::markdown_ext::TestInlinePlugin::new("test").parse_with(
                        |node, _| match node {
                            Node::InlineMath(math) => {
                                Some(MarkdownNode::new("math", ()).text(math.value.clone()))
                            }
                            _ => None,
                        },
                    ),
                )
                .into(),
            ..Default::default()
        };
        let original = parse(source, &mut cx).unwrap();
        let markdown = original.to_markdown();
        let reparsed = parse(&markdown, &mut cx).unwrap();
        let BlockNode::Paragraph(before) = &original.blocks[0] else {
            panic!()
        };
        let BlockNode::Paragraph(after) = &reparsed.blocks[0] else {
            panic!()
        };
        let before_object = before
            .children
            .iter()
            .find(|node| node.custom.is_some())
            .unwrap();
        let after_object = after
            .children
            .iter()
            .find(|node| node.custom.is_some())
            .unwrap();
        assert_eq!(before.text(), after.text(), "{source} -> {markdown}");
        assert_eq!(
            before_object.marks, after_object.marks,
            "{source} -> {markdown}"
        );
    }
}

#[test]
fn inline_parser_without_metadata_falls_back_to_original_source() {
    let mut cx = NodeContext {
        markdown_extensions: MarkdownExtensions::default()
            .plugin(
                crate::text::markdown_ext::TestInlinePlugin::new("test").parse_with(|node, _| {
                    matches!(node, Node::InlineCode(_)).then(|| MarkdownNode::new("opaque", ()))
                }),
            )
            .into(),
        ..Default::default()
    };
    let document = parse("`原子`", &mut cx).unwrap();
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!()
    };
    let node = paragraph.children[0].custom.as_ref().unwrap();
    assert_eq!(node.as_text(), "`原子`");
    assert_eq!(node.as_markdown(), "`原子`");
    assert_eq!(node.accessibility_name(), "`原子`");
}
