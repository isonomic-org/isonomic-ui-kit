use super::*;

#[test]
fn parser_panic_falls_back_to_plain_text() {
    for source in [
        "- ```sh\n1. next",
        "- ```sh\n1. next\n",
        "Intro\n\n- ```sh\n1. next\n\nAfter\n",
    ] {
        let document = parse(source, &mut NodeContext::default())
            .unwrap_or_else(|err| panic!("{source:?} failed to parse: {err}"));
        assert_eq!(document.source.as_ref(), source);
        let texts: Vec<String> = document.blocks.iter().map(BlockNode::text).collect();
        assert!(
            texts.iter().any(|text| text.contains("next")),
            "{source:?} lost its text: {texts:?}"
        );
    }
}

#[test]
fn sparse_table_cell_count_tracks_source_cells() {
    for (columns, rows) in [(32, 64), (64, 128)] {
        let source = format!(
            "{}|\n{}|\n{}",
            "|h".repeat(columns),
            "|---".repeat(columns),
            "|x|\n".repeat(rows),
        );
        let mut cx = NodeContext::default();
        let document = parse(&source, &mut cx).unwrap();
        let BlockNode::Table(table) = &document.blocks[0] else {
            panic!("expected table");
        };
        assert_eq!(table.column_aligns.len(), columns);
        assert_eq!(table.children.len(), rows + 1);
        assert_eq!(table.children[0].children.len(), columns);
        assert!(
            table.children[1..]
                .iter()
                .all(|row| row.children.len() == 1)
        );
        assert_eq!(
            table
                .children
                .iter()
                .map(|row| row.children.len())
                .sum::<usize>(),
            columns + rows
        );
    }
}

#[test]
fn source_segments_compact_contiguous_one_to_one_mappings() {
    let source = "plain text";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let paragraph = first_paragraph(&document.blocks[0]).unwrap();
    assert_eq!(
        paragraph.children[0].source_segments,
        vec![SourceSegment {
            rendered: 0..source.len(),
            source: 0..source.len(),
            linear: true,
        }]
    );

    assert_eq!(select_rendered_range(source, 2..7), 2..7);
}

#[test]
fn source_alignment_keeps_soft_breaks_and_entities_atomic() {
    assert_eq!(
        aligned_source_segments("a \r\nb", "a b", 9, true, true),
        vec![
            SourceSegment {
                rendered: 0..1,
                source: 9..10,
                linear: true,
            },
            SourceSegment {
                rendered: 1..2,
                source: 11..13,
                linear: false,
            },
            SourceSegment {
                rendered: 2..3,
                source: 13..14,
                linear: true,
            },
        ]
    );
    let entity = "&NotEqualTilde;";
    let decoded = "\u{2242}\u{338}";
    assert_eq!(
        aligned_source_segments(entity, decoded, 3, true, true),
        vec![SourceSegment {
            rendered: 0..decoded.len(),
            source: 3..3 + entity.len(),
            linear: false,
        }]
    );
}

#[test]
fn source_alignment_resumes_after_unmapped_characters() {
    let raw = "abc".repeat(4_096);
    let mut positions = None;
    assert_eq!(source_char_offset(&raw, 0, 'b', &mut positions), Some(1));
    assert!(positions.is_none(), "successful scans need no index");
    assert_eq!(
        source_char_offset(&raw, 0, '\u{fffd}', &mut positions),
        None
    );
    assert!(positions.is_some(), "failed scans must not be repeated");
    assert_eq!(source_char_offset(&raw, 2, 'b', &mut positions), Some(4));
    assert_eq!(
        source_char_offset(&raw, raw.len(), 'a', &mut positions),
        None
    );

    let missing = "\u{fffd}".repeat(4_096);
    assert_eq!(
        aligned_source_segments(&raw, &format!("{missing}abc"), 5, true, true),
        vec![SourceSegment {
            rendered: missing.len()..missing.len() + 3,
            source: 5..8,
            linear: true,
        }]
    );
    assert_eq!(
        aligned_source_segments("&amp;z", &format!("{missing}&z"), 0, true, true),
        vec![
            SourceSegment {
                rendered: missing.len()..missing.len() + 1,
                source: 0..5,
                linear: false,
            },
            SourceSegment {
                rendered: missing.len() + 1..missing.len() + 2,
                source: 5..6,
                linear: true,
            },
        ]
    );
}

#[test]
fn source_segments_keep_an_entity_as_long_as_its_characters_atomic() {
    // `&acE;` decodes to `∾̳`: five bytes each, but not one for one.
    let source = "a &acE; b";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let paragraph = first_paragraph(&document.blocks[0]).unwrap();
    assert_eq!(paragraph.children[0].text.as_ref(), "a ∾̳ b");
    assert_eq!(
        paragraph.children[0].source_segments,
        vec![
            SourceSegment {
                rendered: 0..2,
                source: 0..2,
                linear: true,
            },
            SourceSegment {
                rendered: 2..7,
                source: 2..7,
                linear: false,
            },
            SourceSegment {
                rendered: 7..9,
                source: 7..9,
                linear: true,
            },
        ]
    );
    // Selecting the combining mark alone reports the whole entity.
    assert_eq!(select_rendered_range(source, 5..7), 2..7);
}

#[test]
fn task_marker_is_the_bracketed_check_wherever_the_item_text_starts() {
    for (source, marker) in [
        // The item text opens with a `[` of its own.
        ("- [ ] [link](https://example.com)", "[ ]"),
        ("> - [x] quoted", "[x]"),
        ("- [X]\n  on the next line", "[X]"),
        (
            "- [a]: https://example.com\n  [ ] after a definition",
            "[ ]",
        ),
    ] {
        let document = parse(source, &mut NodeContext::default()).unwrap();
        let mut markers = Vec::new();
        for block in document.blocks.iter() {
            task_markers(block, &mut markers);
        }
        let start = source.rfind(marker).unwrap();
        assert_eq!(markers, vec![start..start + marker.len()], "{source:?}");
    }
}

#[test]
fn test_nested_emphasis_merges_text_marks() {
    let mut cx = NodeContext::default();
    let document = parse("This has **_bold and italic_** text.", &mut cx).unwrap();

    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("expected paragraph");
    };

    let bold_italic = paragraph
        .children
        .iter()
        .find(|child| child.text.as_ref() == "bold and italic")
        .expect("expected emphasized text");

    assert!(
        bold_italic
            .marks
            .iter()
            .any(|(_, mark)| mark.bold && mark.italic),
        "nested emphasis should produce a bold and italic mark"
    );
}

#[test]
fn test_reference_images() {
    for (reference, alt) in [
        ("![Alt &amp; text][PiCtUrE]", "Alt & text"),
        ("![picture][]", "picture"),
        ("![picture]", "picture"),
    ] {
        for destination in [
            "https://example.com/image.png",
            "./image.png",
            "file:///image.png",
            "data:image/png;base64,iVBORw0KGgo=",
        ] {
            let source =
                format!("Before {reference} after.\n\n[picture]: {destination} \"Title\"\n");
            let mut cx = NodeContext {
                offset: 17,
                ..Default::default()
            };
            let document = parse(&source, &mut cx).unwrap();
            let paragraph = document.blocks.iter().find_map(first_paragraph).unwrap();
            assert_eq!(paragraph.children.len(), 3, "{source}");
            assert_eq!(paragraph.children[0].text.as_ref(), "Before ");
            assert_eq!(paragraph.children[2].text.as_ref(), " after.");
            let image = paragraph.children[1].as_image().expect("reference image");
            assert_eq!(image.url.as_ref(), destination);
            assert_eq!(image.alt.as_deref(), Some(alt));
            assert_eq!(image.title.as_deref(), Some("Title"));
            assert_eq!(
                image.span,
                Some(Span {
                    start: 24,
                    end: 24 + reference.len()
                })
            );
            assert_eq!(image.width, None);
            assert_eq!(image.height, None);
            match image.source() {
                gpui::ImageSource::Image(_) => assert!(destination.starts_with("data:")),
                gpui::ImageSource::Resource(gpui::Resource::Uri(uri)) => {
                    assert!(!destination.starts_with("data:"));
                    assert_eq!(uri.as_ref(), destination);
                }
                _ => panic!("unexpected image source"),
            }
        }
    }
}

#[test]
fn test_reference_image_definition_lookup() {
    let source = "![alt][Some   LABEL]\n\n> [some label]: first.png\n\n[some label]: second.png \"Ignored\"\n";
    let document = parse(source, &mut NodeContext::default()).unwrap();
    let paragraph = document.blocks.iter().find_map(first_paragraph).unwrap();
    let image = paragraph.children[0].as_image().expect("reference image");
    assert_eq!(image.url.as_ref(), "first.png");
    assert_eq!(image.title, None);
    assert_eq!(image.alt.as_deref(), Some("alt"));

    let source = "[picture]: image.png\n\n[![alt][picture]](https://example.com)";
    let document = parse(source, &mut NodeContext::default()).unwrap();
    let paragraph = document.blocks.iter().find_map(first_paragraph).unwrap();
    let image = paragraph.children[0]
        .as_image()
        .expect("linked reference image");
    assert_eq!(image.url.as_ref(), "image.png");
    assert_eq!(
        image.link.as_ref().unwrap().url.as_ref(),
        "https://example.com"
    );

    let source = "![missing][unknown] ![collapsed][] ![shortcut]";
    let document = parse(source, &mut NodeContext::default()).unwrap();
    let paragraph = document.blocks.iter().find_map(first_paragraph).unwrap();
    assert_eq!(paragraph.text(), source);
    assert!(
        paragraph
            .children
            .iter()
            .all(|child| child.as_image().is_none())
    );
}

/// A CommonMark soft break — a bare line ending inside a paragraph —
/// reflows to a space, so prose hard-wrapped in the source fills the
/// available width instead of keeping the source's line structure.
///
/// Every line ending CommonMark recognises has to collapse, not just LF:
/// mdast passes the source's bytes through, so a CRLF document would
/// otherwise strand its carriage return in the middle of the line.
#[test]
fn test_soft_break_reflows_to_space() {
    for source in [
        "this sentence\ncontinues as a soft wrap",
        "this sentence\r\ncontinues as a soft wrap",
        "this sentence\rcontinues as a soft wrap",
    ] {
        let mut cx = NodeContext::default();
        let document = parse(source, &mut cx).unwrap();

        let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
            panic!("expected paragraph");
        };

        assert_eq!(paragraph.children.len(), 1, "source: {source:?}");
        assert_eq!(
            paragraph.children[0].text.as_ref(),
            "this sentence continues as a soft wrap",
            "source: {source:?}"
        );
    }
}

/// The two breaks stay distinguishable in one paragraph: the soft one
/// reflows into the run, the hard one keeps its own newline node.
///
/// This is the invariant the soft-break collapse rests on — a hard break
/// arrives as `Node::Break` and never as a newline inside `Node::Text`.
#[test]
fn test_soft_break_reflows_while_hard_break_survives() {
    let mut cx = NodeContext::default();
    let document = parse("a\nb  \nc", &mut cx).unwrap();

    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("expected paragraph");
    };

    let texts: Vec<_> = paragraph
        .children
        .iter()
        .map(|child| child.text.as_ref())
        .collect();
    assert_eq!(texts, ["a b", "\n", "c"]);
}

#[test]
fn yaml_frontmatter_is_disabled_by_default() {
    let source = "---\nSome text\n---";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();

    assert!(matches!(
        document.blocks[0],
        BlockNode::HorizontalRule { .. }
    ));
    let BlockNode::Heading {
        level, children, ..
    } = &document.blocks[1]
    else {
        panic!("expected setext heading");
    };
    assert_eq!(*level, 2);
    assert_eq!(children.text(), "Some text");
}

#[test]
fn non_mapping_yaml_frontmatter_falls_back_to_code_block() {
    let extensions = MarkdownExtensions::default().frontmatter();
    let mut cx = NodeContext {
        markdown_extensions: extensions.into(),
        ..NodeContext::default()
    };
    let document = parse("---\n- name: example\n---", &mut cx).unwrap();

    let BlockNode::CodeBlock(code_block) = &document.blocks[0] else {
        panic!("expected YAML code block fallback");
    };
    assert_eq!(code_block.lang().as_deref(), Some("yml"));
    assert_eq!(code_block.code().as_ref(), "- name: example");
}

#[test]
fn fenced_yaml_remains_a_code_block() {
    let mut cx = NodeContext::default();
    let document = parse("```yaml\nname: example\n```", &mut cx).unwrap();

    let BlockNode::CodeBlock(code_block) = &document.blocks[0] else {
        panic!("expected fenced YAML code block");
    };
    assert_eq!(code_block.lang().as_deref(), Some("yaml"));
    assert_eq!(code_block.code().as_ref(), "name: example");
}

#[test]
fn block_math_parses_as_a_block_and_falls_back_to_a_code_block() {
    // `$$` is a block fence. With only the inline construct enabled it was
    // swallowed as one long inline formula, so a block plugin matching
    // `Node::Math` never fired.
    let source = "$$\n\\sum_{i=1}^{n} i\n$$";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let BlockNode::CodeBlock(code) = &document.blocks[0] else {
        panic!("expected a code block fallback")
    };
    assert_eq!(code.code(), "\\sum_{i=1}^{n} i");
    assert!(document.to_markdown().contains("\\sum_{i=1}^{n} i"));
}
