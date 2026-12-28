use super::*;

#[test]
fn selected_source_range_uses_the_selected_identical_styled_occurrence() {
    let source = "**same** then **same**";
    assert_eq!(select_rendered_range(source, 10..14), 16..20);
}

#[test]
fn selected_source_range_maps_partial_styled_text() {
    let source = "**same** then **same**";
    assert_eq!(select_rendered_range(source, 11..13), 17..19);
}

#[test]
fn source_alignment_parses_long_text_and_code_without_selection() {
    let source = format!("{}end", "a ".repeat(4_096));
    let mut cx = NodeContext::default();
    let document = parse(&source, &mut cx).unwrap();
    let paragraph = first_paragraph(&document.blocks[0]).unwrap();
    assert_eq!(paragraph.text(), source);
    let segments = &paragraph.children[0].source_segments;
    assert_eq!(segments.len(), 1);
    assert!(segments.capacity() < 64);
    assert_eq!(segments[0].source, 0..source.len());
    assert_eq!(
        selected_rendered_range(&source, source.len() - 3..source.len()),
        Some(source.len() - 3..source.len())
    );

    let body = "x\n".repeat(4_096);
    let source = format!("```\n{body}```");
    let document = parse(&source, &mut cx).unwrap();
    assert!(first_code_block(&document.blocks[0]).is_some());
    assert_eq!(
        selected_code_range(&source, body.len() - 2..body.len() - 1),
        Some(body.len() + 2..body.len() + 3)
    );
}

#[test]
fn selected_source_range_crosses_style_boundaries() {
    let source = "left **bold** right";
    assert_eq!(select_rendered_range(source, 2..12), 2..16);
}

#[test]
fn selected_source_range_maps_inline_code_in_merged_styled_node() {
    let source = "**left `code` right**";
    assert_eq!(selected_rendered_range(source, 5..9), Some(8..12));
}

#[test]
fn selected_source_range_maps_inline_code_delimiters_and_boundaries() {
    let source = "`code` x";
    assert_eq!(selected_rendered_range(source, 0..4), Some(1..5));
    assert_eq!(selected_rendered_range(source, 5..6), Some(7..8));
    assert_eq!(selected_rendered_range(source, 3..6), Some(4..8));

    let padded = "`` code ` value ``";
    assert_eq!(selected_rendered_range(padded, 0..4), Some(3..7));
    assert_eq!(selected_rendered_range(padded, 5..6), Some(8..9));

    let literal_entity = "`&amp;`";
    assert_eq!(selected_rendered_range(literal_entity, 0..5), Some(1..6));
}

#[test]
fn selected_source_range_keeps_inline_code_escapes_literal() {
    assert_eq!(select_rendered_range("`a\\\\b`", 1..2), 2..3);
    assert_eq!(select_rendered_range("`a\\\\b`", 2..3), 3..4);
    assert_eq!(select_rendered_range(r"`a\*b`", 1..2), 2..3);
    assert_eq!(select_rendered_range(r"`a\*b`", 2..3), 3..4);
    // The same punctuation is still an escape outside code.
    assert_eq!(select_rendered_range(r"a\*b", 1..2), 1..3);
}

#[test]
fn selected_source_range_maps_footnote_reference_syntax() {
    let source = "before[^note] after\n\n[^note]: body";
    assert_eq!(selected_rendered_range(source, 0..6), Some(0..6));
    assert_eq!(selected_rendered_range(source, 6..12), Some(6..13));
    assert_eq!(selected_rendered_range(source, 13..18), Some(14..19));
    assert_eq!(selected_rendered_range(source, 4..15), Some(4..16));
}

#[test]
fn selected_source_range_maps_math_block_body() {
    let source = "$$\nx + y\n$$";
    assert_eq!(selected_code_range(source, 0..5), Some(3..8));
    assert_eq!(selected_code_range(source, 2..3), Some(5..6));
}

#[test]
fn selected_source_range_rejects_mapped_block_plus_unmappable_entity() {
    let source = "mapped\n\nA &amp; B";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let [BlockNode::Paragraph(mapped), BlockNode::Paragraph(entity)] = document.blocks.as_slice()
    else {
        panic!("expected two paragraphs");
    };
    mapped.state.lock().unwrap().selection = Some((0..6).into());

    entity.state.lock().unwrap().selection = Some((2..2).into());
    assert_eq!(document.selected_source_range(), Some(0..6));

    entity.state.lock().unwrap().selection = Some((2..3).into());
    assert_eq!(document.selected_source_range(), Some(0..15));
}

#[test]
fn selected_source_range_maps_fenced_code_body_after_matching_info_string() {
    let source = "```rust\nrust\n```";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let BlockNode::CodeBlock(code) = &document.blocks[0] else {
        panic!("expected code block");
    };
    code.set_selection(0..4);

    assert_eq!(document.selected_source_range(), Some(8..12));
}

#[test]
fn selected_source_range_maps_each_literal_backslash_in_fenced_code() {
    let source = "```\na\\\\b\n```";
    assert_eq!(selected_code_range(source, 1..2), Some(5..6));
    assert_eq!(selected_code_range(source, 2..3), Some(6..7));
    assert_eq!(selected_code_range(source, 1..3), Some(5..7));
    let punctuation = "```\na\\*b\n```";
    assert_eq!(selected_code_range(punctuation, 1..2), Some(5..6));
    assert_eq!(selected_code_range(punctuation, 2..3), Some(6..7));
    assert_eq!(selected_code_range("```\na\\\\b\r\n```", 1..3), Some(5..7));
    let multiline = "```\na\\\\\nb\n```";
    assert_eq!(selected_code_range(multiline, 1..2), Some(5..6));
    assert_eq!(selected_code_range(multiline, 2..3), Some(6..7));
    assert_eq!(selected_code_range(multiline, 3..4), Some(7..8));
    assert_eq!(selected_code_range(multiline, 4..5), Some(8..9));
}

#[test]
fn selected_source_range_excludes_closing_fence_candidate() {
    let source = "````text\n```\n````";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let BlockNode::CodeBlock(code) = &document.blocks[0] else {
        panic!("expected code block");
    };
    code.set_selection(0..3);

    assert_eq!(document.selected_source_range(), Some(9..12));
}

#[test]
fn selected_source_range_maps_indented_code_content() {
    let source = "    rust";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let BlockNode::CodeBlock(code) = &document.blocks[0] else {
        panic!("expected code block");
    };
    code.set_selection(0..4);

    assert_eq!(document.selected_source_range(), Some(4..8));
}

#[test]
fn selected_source_range_maps_multiline_indented_code() {
    let source = "    one\n    two\n    three";
    assert_eq!(selected_code_range(source, 0..3), Some(4..7));
    assert_eq!(selected_code_range(source, 4..7), Some(12..15));
    assert_eq!(selected_code_range(source, 0..13), Some(4..25));
}

#[test]
fn selected_source_range_maps_literal_backslashes_in_indented_code() {
    let source = "    one\n    a\\\\b";
    assert_eq!(selected_code_range(source, 5..6), Some(13..14));
    assert_eq!(selected_code_range(source, 6..7), Some(14..15));
    assert_eq!(selected_code_range(source, 5..7), Some(13..15));
}

#[test]
fn selected_source_range_maps_fenced_code_nested_in_a_list() {
    let source = "- ```rust\n  one\n  two\n  ```";
    assert_eq!(selected_code_range(source, 0..3), Some(12..15));
    assert_eq!(selected_code_range(source, 4..7), Some(18..21));
    assert_eq!(selected_code_range(source, 0..7), Some(12..21));
}

#[test]
fn selected_source_range_maps_literal_backslashes_in_nested_fences() {
    for source in ["- ```\n  a\\\\b\n  ```", "> ```\n> a\\\\b\n> ```"] {
        assert_eq!(selected_code_range(source, 1..2), Some(9..10));
        assert_eq!(selected_code_range(source, 2..3), Some(10..11));
    }
}

#[test]
fn selected_source_range_maps_fenced_code_nested_in_a_blockquote() {
    let source = "> ```\n> one\n> two\n> ```";
    assert_eq!(selected_code_range(source, 0..3), Some(8..11));
    assert_eq!(selected_code_range(source, 4..7), Some(14..17));
    assert_eq!(selected_code_range(source, 0..7), Some(8..17));
}

#[test]
fn selected_source_range_maps_fenced_code_with_blank_lines_and_repeated_text() {
    let source = "```\nsame\n\nsame\n```";
    assert_eq!(selected_code_range(source, 0..4), Some(4..8));
    assert_eq!(selected_code_range(source, 6..10), Some(10..14));
    assert_eq!(selected_code_range(source, 0..10), Some(4..14));
}

#[test]
fn selected_source_range_maps_the_whole_markdown_escape() {
    assert_eq!(selected_rendered_range(r"\*", 0..1), Some(0..2));
}

#[test]
fn selected_source_range_maps_text_after_an_escape_character_for_character() {
    let source = r"\*abc";
    assert_eq!(select_rendered_range(source, 0..1), 0..2);
    assert_eq!(select_rendered_range(source, 2..3), 3..4);
    assert_eq!(select_rendered_range(source, 0..2), 0..3);
    // Only punctuation escapes, so a backslash before a letter is text.
    let source = r"\été";
    assert_eq!(select_rendered_range(source, 0..1), 0..1);
    assert_eq!(select_rendered_range(source, 1..3), 1..3);
}

#[test]
fn selected_source_range_maps_after_an_escaped_backslash() {
    let source = r"a\\b";
    assert_eq!(select_rendered_range(source, 1..2), 1..3);
    assert_eq!(select_rendered_range(source, 2..3), 3..4);
    assert_eq!(select_rendered_range(source, 1..3), 1..4);

    let repeated = r"\\\\b";
    assert_eq!(select_rendered_range(repeated, 2..3), 4..5);
}

#[test]
fn selected_source_range_does_not_borrow_an_escape_from_the_previous_node() {
    let source = r"a\\$x$";
    assert_eq!(select_rendered_range(source, 2..3), 3..4);
    assert_eq!(select_rendered_range(source, 1..3), 1..4);
}

#[test]
fn selected_source_range_does_not_shift_a_hard_break_after_an_escape() {
    let source = "a\\\\  \nb";
    assert_eq!(select_rendered_range(source, 2..3), 3..6);
    assert_eq!(select_rendered_range(source, 1..3), 1..6);
}

#[test]
fn selected_source_range_survives_a_folded_space_run() {
    let source = "two  spaces";
    // Rendered "two spaces" is ten bytes: the second source space folds
    // away, so the drawn space maps to the first source space, and the
    // run after it maps to the run after it.
    assert_eq!(select_rendered_range(source, 0..4), 0..4);
    assert_eq!(select_rendered_range(source, 3..4), 3..4);
    assert_eq!(select_rendered_range(source, 4..5), 5..6);
    assert_eq!(select_rendered_range(source, 4..10), 5..11);
}

#[test]
fn selected_source_range_survives_a_dropped_comment() {
    let source = "Text <!-- note --> after.";
    // Rendered "Text after.": the comment drops out and the space after
    // it folds, so "after." maps past the whole comment.
    assert_eq!(select_rendered_range(source, 0..4), 0..4);
    assert_eq!(select_rendered_range(source, 5..11), 19..25);
}

#[test]
fn selected_source_range_drops_the_space_after_a_break() {
    let source = "line one<br>\nline two";
    // Rendered "line one\nline two" is seventeen bytes: "line two"
    // starts at ten, flush against the break.
    assert_eq!(selected_rendered_range(source, 9..17), Some(13..21));
    assert_eq!(selected_rendered_range(source, 10..17), Some(14..21));
}

#[test]
fn selected_source_range_includes_a_trailing_inline_image() {
    let source = "before ![alt](image.png)";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("expected paragraph");
    };
    let image = paragraph
        .children
        .iter()
        .find(|child| child.image.is_some())
        .expect("expected image");
    let mut state = image.state.lock().unwrap();
    state.set_text("before ".into());
    state.selection = Some((0..7).into());
    drop(state);

    assert_eq!(document.selected_source_range(), Some(0..source.len()));
}

#[test]
fn selected_source_range_includes_a_leading_inline_image() {
    let source = "![alt](image.png) after";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("expected paragraph");
    };
    let mut state = paragraph.state.lock().unwrap();
    state.set_text(" after".into());
    state.selection = Some((0..6).into());
    drop(state);

    assert_eq!(document.selected_source_range(), Some(0..source.len()));
}

#[test]
fn selected_source_range_includes_an_enclosed_inline_image() {
    let source = "before ![alt](image.png) after";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("expected paragraph");
    };
    let image = paragraph
        .children
        .iter()
        .find(|child| child.image.is_some())
        .expect("expected image");
    let mut before = image.state.lock().unwrap();
    before.set_text("before ".into());
    before.selection = Some((0..7).into());
    drop(before);
    let mut after = paragraph.state.lock().unwrap();
    after.set_text(" after".into());
    after.selection = Some((0..6).into());
    drop(after);

    assert_eq!(document.selected_source_range(), Some(0..source.len()));
}

#[test]
fn selected_source_range_excludes_an_unreached_inline_image() {
    let source = "before ![alt](image.png) after";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("expected paragraph");
    };
    let image = paragraph
        .children
        .iter()
        .find(|child| child.image.is_some())
        .expect("expected image");
    let mut before = image.state.lock().unwrap();
    before.set_text("before ".into());
    before.selection = Some((0..3).into());
    drop(before);

    assert_eq!(document.selected_source_range(), Some(0..3));

    image.state.lock().unwrap().selection = None;
    let after_start = source.find("after").unwrap();
    let mut after = paragraph.state.lock().unwrap();
    after.set_text(" after".into());
    after.selection = Some((2..6).into());
    drop(after);

    assert_eq!(
        document.selected_source_range(),
        Some(after_start + 1..source.len())
    );
}

#[test]
fn selected_source_range_includes_consecutive_inline_images() {
    let source = "![first](one.png)![second](two.png) after";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("expected paragraph");
    };
    let mut state = paragraph.state.lock().unwrap();
    state.set_text(" after".into());
    state.selection = Some((0..6).into());
    drop(state);

    assert_eq!(document.selected_source_range(), Some(0..source.len()));
}

#[test]
fn selected_source_range_maps_decoded_entity_to_its_source_syntax() {
    let source = "A &amp; B";
    let mut cx = NodeContext::default();
    let document = parse(source, &mut cx).unwrap();
    let BlockNode::Paragraph(paragraph) = &document.blocks[0] else {
        panic!("expected paragraph");
    };
    assert_eq!(paragraph.text(), "A & B");

    assert_eq!(selected_rendered_range(source, 2..3), Some(2..7));
}

#[test]
fn selected_source_range_maps_around_named_and_numeric_entities() {
    let source = "Copyright &copy; &#x1F600; &#169; 2024";
    assert_eq!(selected_rendered_range(source, 0..9), Some(0..9));
    assert_eq!(selected_rendered_range(source, 10..12), Some(10..16));
    assert_eq!(selected_rendered_range(source, 13..17), Some(17..26));
    assert_eq!(selected_rendered_range(source, 18..20), Some(27..33));
    assert_eq!(selected_rendered_range(source, 21..25), Some(34..38));
    assert_eq!(selected_rendered_range(source, 8..22), Some(8..35));
}

#[test]
fn selected_source_range_maps_soft_breaks_with_source_prefixes() {
    assert_eq!(selected_rendered_range("a\n   b", 0..1), Some(0..1));
    assert_eq!(selected_rendered_range("a\n   b", 2..3), Some(5..6));
    assert_eq!(selected_rendered_range("a\n   b", 0..3), Some(0..6));

    assert_eq!(selected_rendered_range("> a\n> b", 0..1), Some(2..3));
    assert_eq!(selected_rendered_range("> a\n> b", 2..3), Some(6..7));
    assert_eq!(selected_rendered_range("> a\n> b", 0..3), Some(2..7));

    assert_eq!(selected_rendered_range("- a\n  b", 0..1), Some(2..3));
    assert_eq!(selected_rendered_range("- a\n  b", 2..3), Some(6..7));
    assert_eq!(selected_rendered_range("- a\n  b", 0..3), Some(2..7));
}

#[test]
fn selected_source_range_maps_soft_breaks_with_trailing_spaces_and_crlf() {
    assert_eq!(selected_rendered_range("a \nb", 0..1), Some(0..1));
    assert_eq!(selected_rendered_range("a \nb", 1..2), Some(2..3));
    assert_eq!(selected_rendered_range("a \nb", 2..3), Some(3..4));
    assert_eq!(selected_rendered_range("a \nb", 0..3), Some(0..4));

    assert_eq!(selected_rendered_range("a \r\nb", 1..2), Some(2..4));
    assert_eq!(selected_rendered_range("a \r\nb", 2..3), Some(4..5));

    assert_eq!(selected_rendered_range("a\r\nb", 0..1), Some(0..1));
    assert_eq!(selected_rendered_range("a\r\nb", 2..3), Some(3..4));
    assert_eq!(selected_rendered_range("a\r\nb", 0..3), Some(0..4));
}
