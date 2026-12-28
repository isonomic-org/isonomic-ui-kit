use super::*;

#[cfg(target_os = "linux")]
#[test]
fn production_wrap_preserves_words_and_complete_graphemes() {
    let cx = shaping_test_context();
    cx.update(|cx| {
        let font = test_font();
        let font_size = px(14.);
        for (value, prefix) in [("hello world", "hello "), ("a👩‍💻b", "a👩‍💻")] {
            // Either complete row must fit even when the native font makes
            // the second word wider than the first word and its space.
            let width = shaped_width(prefix, &font, font_size, cx).max(shaped_width(
                &value[prefix.len()..],
                &font,
                font_size,
                cx,
            ));
            assert!(shaped_width(value, &font, font_size, cx) > width);
            let text = Rope::from(value);
            let mut wrapper = TextWrapper::new(font.clone(), font_size, Some(width));
            wrapper.update(&text, &(0..0), &text, cx);
            assert_eq!(
                wrapper.line(0).unwrap().wrapped_lines.as_slice(),
                [0..prefix.len(), prefix.len()..value.len()]
            );
            for range in &wrapper.line(0).unwrap().wrapped_lines {
                assert!(shaped_width(&value[range.clone()], &font, font_size, cx) <= width);
            }
        }
    });
}

#[test]
fn test_update() {
    let font = gpui::Font {
        family: "Arial".into(),
        weight: FontWeight::default(),
        style: FontStyle::Normal,
        features: FontFeatures::default(),
        fallbacks: None,
    };

    let mut wrapper = TextWrapper::new(font, px(14.), None);
    let mut text =
        Rope::from("Hello, 世界!\r\nThis is second line.\nThis is third line.\n这里是第 4 行。");

    fn fake_wrap_line(_line: &str, _wrap_width: Pixels, _: usize) -> Vec<Boundary> {
        vec![]
    }

    #[track_caller]
    fn assert_wrapper_lines(text: &Rope, wrapper: &TextWrapper, expected_lines: &[&[&str]]) {
        let mut actual_lines = vec![];
        let mut offset = 0;
        for line in wrapper.iter_lines() {
            actual_lines.push(
                line.wrapped_lines
                    .iter()
                    .map(|range| text.slice(offset + range.start..offset + range.end))
                    .collect::<Vec<_>>(),
            );
            // +1 \n
            offset += line.len() + 1;
        }
        assert_eq!(actual_lines, expected_lines);
    }

    wrapper._update(&text, &(0..text.len()), &text, &mut fake_wrap_line);
    assert_eq!(wrapper.lines_count(), 4);
    assert_wrapper_lines(
        &text,
        &wrapper,
        &[
            &["Hello, 世界!\r"],
            &["This is second line."],
            &["This is third line."],
            &["这里是第 4 行。"],
        ],
    );

    // Add a new text to end
    let range = text.len()..text.len();
    let new_text = "New text";
    text.replace(range.clone(), new_text);
    wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
    assert_eq!(
        text.to_string(),
        "Hello, 世界!\r\nThis is second line.\nThis is third line.\n这里是第 4 行。New text"
    );
    assert_eq!(wrapper.lines_count(), 4);
    assert_eq!(wrapper.lines_count(), 4);
    assert_wrapper_lines(
        &text,
        &wrapper,
        &[
            &["Hello, 世界!\r"],
            &["This is second line."],
            &["This is third line."],
            &["这里是第 4 行。New text"],
        ],
    );

    // Replace first line `Hello` to `AAA`
    let range = 0..5;
    let new_text = "AAA";
    text.replace(range.clone(), new_text);
    wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
    assert_eq!(
        text.to_string(),
        "AAA, 世界!\r\nThis is second line.\nThis is third line.\n这里是第 4 行。New text"
    );
    assert_eq!(wrapper.lines_count(), 4);
    assert_wrapper_lines(
        &text,
        &wrapper,
        &[
            &["AAA, 世界!\r"],
            &["This is second line."],
            &["This is third line."],
            &["这里是第 4 行。New text"],
        ],
    );

    // Remove the second line
    let start_offset = text.line_start_offset(1);
    let end_offset = text.line_end_offset(1);
    let range = start_offset..end_offset + 1;
    text.replace(range.clone(), "");
    wrapper._update(&text, &range, &Rope::from(""), &mut fake_wrap_line);
    assert_eq!(
        text.to_string(),
        "AAA, 世界!\r\nThis is third line.\n这里是第 4 行。New text"
    );
    assert_eq!(wrapper.lines_count(), 3);
    assert_wrapper_lines(
        &text,
        &wrapper,
        &[
            &["AAA, 世界!\r"],
            &["This is third line."],
            &["这里是第 4 行。New text"],
        ],
    );

    // Replace the first 2 lines to "This is a new line."
    let range = text.line_start_offset(0)..text.line_end_offset(1) + 1;
    let new_text = "This is a new line.\nThis is new line 2.\n";
    text.replace(range.clone(), new_text);
    wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
    assert_eq!(
        text.to_string(),
        "This is a new line.\nThis is new line 2.\n这里是第 4 行。New text"
    );
    assert_eq!(wrapper.lines_count(), 3);
    assert_wrapper_lines(
        &text,
        &wrapper,
        &[
            &["This is a new line."],
            &["This is new line 2."],
            &["这里是第 4 行。New text"],
        ],
    );

    // Add a new line at the end
    let range = text.len()..text.len();
    let new_text = "\nThis is a new line at the end.";
    text.replace(range.clone(), new_text);
    wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
    assert_eq!(
        text.to_string(),
        "This is a new line.\nThis is new line 2.\n这里是第 4 行。New text\nThis is a new line at the end."
    );
    assert_eq!(wrapper.lines_count(), 4);
    assert_wrapper_lines(
        &text,
        &wrapper,
        &[
            &["This is a new line."],
            &["This is new line 2."],
            &["这里是第 4 行。New text"],
            &["This is a new line at the end."],
        ],
    );

    // Add a new line at the beginning
    let range = 0..0;
    let new_text = "This is a new line at the beginning.\n";
    text.replace(range.clone(), new_text);
    wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
    assert_eq!(
        text.to_string(),
        "This is a new line at the beginning.\nThis is a new line.\nThis is new line 2.\n这里是第 4 行。New text\nThis is a new line at the end."
    );
    assert_eq!(wrapper.lines_count(), 5);
    assert_wrapper_lines(
        &text,
        &wrapper,
        &[
            &["This is a new line at the beginning."],
            &["This is a new line."],
            &["This is new line 2."],
            &["这里是第 4 行。New text"],
            &["This is a new line at the end."],
        ],
    );

    // Remove all to at least one line in `lines`.
    let range = 0..text.len();
    let new_text = "";
    text.replace(range.clone(), new_text);
    wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);
    assert_eq!(text.to_string(), "");
    assert_eq!(wrapper.lines_count(), 1);
    assert_eq!(wrapper.line(0).unwrap().wrapped_lines.as_slice(), [0..0]);

    // Test update_all
    let range = 0..text.len();
    let new_text = "This is a full text.\nThis is a second line.";
    text.replace(range.clone(), new_text);
    wrapper._update(&text, &range, &text, &mut fake_wrap_line);
    assert_eq!(
        text.to_string(),
        "This is a full text.\nThis is a second line."
    );
    assert_eq!(wrapper.lines_count(), 2);
}

#[test]
fn clicking_past_a_wrapped_row_keeps_the_caret_on_that_row() {
    // One buffer line wrapped into two visual rows, splitting at byte 10.
    let mut line_layout = LineLayout::new();
    line_layout.set_wrapped_lines(smallvec::smallvec![
        ShapedLine::default().with_len(10),
        ShapedLine::default().with_len(5),
    ]);
    let last_layout = test_last_layout(px(20.));

    // Clicking past the last glyph of the first row resolves to the wrap boundary, which is
    // also the first offset of the second row -- hence the affinity.
    let (ix, line_end_affinity) = line_layout
        .closest_index_for_position(point(px(999.), px(5.)), &last_layout)
        .unwrap();
    assert_eq!(ix, 10);
    assert!(line_end_affinity);

    // Carrying that affinity is what keeps the caret on the row that was clicked; dropping it
    // is the bug -- the caret shows up one row below the pointer.
    assert_eq!(
        line_layout
            .position_for_index(ix, &last_layout, line_end_affinity)
            .map(|pos| pos.y),
        Some(px(0.))
    );
    assert_eq!(
        line_layout
            .position_for_index(ix, &last_layout, false)
            .map(|pos| pos.y),
        Some(px(20.))
    );

    // The final row owns the end of the line outright, so there is nothing to disambiguate.
    let (ix, line_end_affinity) = line_layout
        .closest_index_for_position(point(px(999.), px(25.)), &last_layout)
        .unwrap();
    assert_eq!(ix, 15);
    assert!(!line_end_affinity);
}

#[test]
fn a_wrap_boundary_offset_resolves_to_the_row_the_caret_is_drawn_on() {
    let mut wrapper = TextWrapper::new(test_font(), px(14.), None);
    wrapper.text = Rope::from("first line\nthis one wraps");
    wrapper.lines = SumTree::from_iter(
        vec![
            LineItem {
                len: Rope::from("first line").len(),
                indent: 0,
                wrapped_lines: smallvec::smallvec![0..10],
                valid_widths: WidthRange::empty(),
            },
            LineItem {
                len: Rope::from("this one wraps").len(),
                indent: 0,
                wrapped_lines: smallvec::smallvec![0..9, 9..14],
                valid_widths: WidthRange::empty(),
            },
        ],
        &(),
    );

    // Offset 20 is the wrap boundary of the second buffer line: 11 (line start) + 9.
    // It is the last offset of wrap row 1 and the first of wrap row 2 at the same time, so
    // only the affinity can say which row a vertical move should step away from.
    assert_eq!(
        wrapper.offset_to_display_point_with_affinity(20, true),
        WrapDisplayPoint::new(1, 0, 9)
    );
    assert_eq!(
        wrapper.offset_to_display_point_with_affinity(20, false),
        WrapDisplayPoint::new(2, 1, 0)
    );
    assert_eq!(
        wrapper.offset_to_display_point(20),
        wrapper.offset_to_display_point_with_affinity(20, false)
    );

    // An offset that is not on a boundary is unaffected either way.
    for line_end_affinity in [false, true] {
        assert_eq!(
            wrapper.offset_to_display_point_with_affinity(23, line_end_affinity),
            WrapDisplayPoint::new(2, 1, 3)
        );
    }
}
