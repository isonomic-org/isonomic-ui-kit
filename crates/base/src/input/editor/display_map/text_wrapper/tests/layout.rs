use super::*;

#[test]
fn a_mask_keeps_offsets_and_wraps_between_characters() {
    assert_eq!(mask_line("a中🎉\tb\r"), "**********\r");

    let breaks = |line: &str, width: f32| {
        wrap_mask(line, px(width), px(10.))
            .iter()
            .map(|boundary| boundary.ix)
            .collect::<Vec<_>>()
    };
    assert_eq!(breaks("", 40.), [0; 0]);
    assert_eq!(breaks("abcd", 40.), [0; 0]);
    assert_eq!(breaks("abcd\r", 40.), [0; 0]);
    assert_eq!(breaks("abcdefghi", 40.), [4, 8]);
    // No row is wider than the field when characters take several bytes.
    assert_eq!(breaks("🎉🎉🎉", 90.), [8]);
    assert_eq!(breaks("a中中", 40.), [4]);
    // A character wider than the field still gets a row of its own.
    assert_eq!(breaks("🎉🎉", 5.), [4]);
}

#[cfg(target_os = "linux")]
#[test]
fn production_wrap_keeps_shaped_cjk_latin_boundary_during_edits() {
    let cx = shaping_test_context();
    cx.update(|cx| {
        let font = test_font();
        let font_size = px(14.);
        let prefix = "abcd的";
        let width = shaped_width(prefix, &font, font_size, cx);
        assert!(shaped_width("abcd的s", &font, font_size, cx) > width);
        let mut wrapper = TextWrapper::new(font.clone(), font_size, Some(width));
        let mut previous = Rope::new();

        for value in ["abcd的", "abcd的s", "abcd的ss", "abcd的s", "abcd的"] {
            let text = Rope::from(value);
            let start = previous.len().min(text.len());
            let inserted = Rope::from(text.slice(start..).to_string());
            wrapper.update(&text, &(start..previous.len()), &inserted, cx);
            let expected = if value.ends_with('s') {
                vec![0..prefix.len(), prefix.len()..value.len()]
            } else {
                vec![0..prefix.len()]
            };
            assert_eq!(wrapper.line(0).unwrap().wrapped_lines.as_slice(), expected);
            for range in &wrapper.line(0).unwrap().wrapped_lines {
                assert!(shaped_width(&value[range.clone()], &font, font_size, cx) <= width);
            }
            assert_eq!(
                wrapper.offset_to_display_point(value.len()).row,
                usize::from(value.ends_with('s'))
            );
            previous = text;
        }
    });
}

#[test]
fn measured_wrap_keeps_cjk_latin_boundary_stable_during_edits() {
    let measure = |text: &str| {
        px(text
            .chars()
            .map(|c| if c.is_ascii() { 1. } else { 2. })
            .sum())
    };
    let mut wrapper = TextWrapper::new(gpui::font("Arial"), px(14.), Some(px(6.)));
    let mut previous = Rope::new();
    for value in ["abcd的", "abcd的s", "abcd的ss", "abcd的s", "abcd的"] {
        let text = Rope::from(value);
        let start = previous.len().min(text.len());
        let inserted = Rope::from(text.slice(start..).to_string());
        wrapper._update(
            &text,
            &(start..previous.len()),
            &inserted,
            &mut |line, width, _| {
                measured_wrap_boundaries(line, width, WrappingIndent::None, measure)
            },
        );
        let expected = if value.ends_with('s') {
            vec![0..7, 7..value.len()]
        } else {
            vec![0..7]
        };
        assert_eq!(wrapper.line(0).unwrap().wrapped_lines.as_slice(), expected);
        let cursor = wrapper.offset_to_display_point(value.len());
        assert_eq!(cursor.row, usize::from(value.ends_with('s')));
        previous = text;
    }
}

#[test]
fn measured_wrap_preserves_words_graphemes_and_indentation() {
    let wrap = |text: &str, width, indent| {
        measured_wrap_boundaries(text, px(width), indent, |s| {
            px(s.graphemes(true).count() as f32)
        })
        .into_iter()
        .map(|b| b.ix)
        .collect::<Vec<_>>()
    };
    assert_eq!(wrap("hello world", 8., WrappingIndent::None), vec![6]);
    assert_eq!(wrap("a👩‍💻b", 2., WrappingIndent::None), vec!["a👩‍💻".len()]);
    assert_eq!(wrap("  abcdefgh", 5., WrappingIndent::Same), vec![5, 8]);
    assert_eq!(wrap("  abcdefgh", 5., WrappingIndent::None), vec![2, 7]);
    assert!(wrap("", 0., WrappingIndent::None).is_empty());
    assert_eq!(wrap("abc", 0., WrappingIndent::None), vec![1, 2]);
    // Closing punctuation stays with the preceding Chinese character.
    assert_eq!(wrap("你好，世界", 2., WrappingIndent::None), vec![3, 9]);
}

/// The longest-row summary stays exact when the previously-longest line is shrunk.
#[test]
fn test_longest_row_after_shrink() {
    let mut wrapper = TextWrapper::new(test_font(), px(14.), None);
    let mut text = Rope::from("aa\nthis is the longest line\nbb");
    wrapper._update(&text, &(0..text.len()), &text, &mut |_, _, _| vec![]);
    assert_eq!(wrapper.longest_row(), 1);

    // Shrink line 1 so line 2-equivalent isn't longest.
    // Make line 0 the longest now.
    let start = text.line_start_offset(0);
    let end = text.line_end_offset(0);
    let range = start..end;
    let new_text = "a very very long first line now";
    text.replace(range.clone(), new_text);
    wrapper._update(&text, &range, &Rope::from(new_text), &mut |_, _, _| vec![]);
    assert_eq!(wrapper.longest_row(), 0);
}

/// Editing the last line and deleting everything must keep the tree consistent.
#[test]
fn test_edit_last_line_and_full_delete() {
    let mut wrapper = TextWrapper::new(test_font(), px(14.), None);
    let mut text = Rope::from("one\ntwo\nthree");
    wrapper._update(&text, &(0..text.len()), &text, &mut |_, _, _| vec![]);
    assert_eq!(wrapper.lines_count(), 3);

    // Replace the last line only.
    let start = text.line_start_offset(2);
    let range = start..text.len();
    let new_text = "THREE EDITED";
    text.replace(range.clone(), new_text);
    wrapper._update(&text, &range, &Rope::from(new_text), &mut |_, _, _| vec![]);
    assert_eq!(wrapper.lines_count(), 3);
    assert_eq!(wrapper.line(2).unwrap().len(), "THREE EDITED".len());

    // Delete everything.
    let range = 0..text.len();
    text.replace(range.clone(), "");
    wrapper._update(&text, &range, &Rope::from(""), &mut |_, _, _| vec![]);
    assert_eq!(wrapper.lines_count(), 1);
    assert_eq!(wrapper.len(), 1);
    assert_eq!(wrapper.line(0).unwrap().wrapped_lines.as_slice(), [0..0]);
}

#[test]
fn test_wrap_row_buffer_line_boundaries() {
    let mut wrapper = TextWrapper::new(test_font(), px(14.), None);
    wrapper.text = Rope::from("aa\nbbbb\nc");
    wrapper.lines = SumTree::from_iter(
        vec![
            LineItem {
                len: 2,
                indent: 0,
                wrapped_lines: smallvec::smallvec![0..2],
                valid_widths: WidthRange::empty(),
            },
            LineItem {
                len: 4,
                indent: 0,
                wrapped_lines: smallvec::smallvec![0..2, 2..4],
                valid_widths: WidthRange::empty(),
            },
            LineItem {
                len: 1,
                indent: 0,
                wrapped_lines: smallvec::smallvec![0..1],
                valid_widths: WidthRange::empty(),
            },
        ],
        &(),
    );

    assert_eq!(wrapper.lines_count(), 3);
    assert_eq!(wrapper.len(), 4);

    assert_eq!(wrapper.buffer_line_to_first_wrap_row(0), 0);
    assert_eq!(wrapper.buffer_line_to_first_wrap_row(1), 1);
    assert_eq!(wrapper.buffer_line_to_first_wrap_row(2), 3);
    assert_eq!(wrapper.buffer_line_to_first_wrap_row(3), 4);

    assert_eq!(wrapper.buffer_line_to_wrap_row_range(0), 0..1);
    assert_eq!(wrapper.buffer_line_to_wrap_row_range(1), 1..3);
    assert_eq!(wrapper.buffer_line_to_wrap_row_range(2), 3..4);
    assert_eq!(wrapper.buffer_line_to_wrap_row_range(3), 4..4);

    assert_eq!(wrapper.wrap_row_to_buffer_line(0), 0);
    assert_eq!(wrapper.wrap_row_to_buffer_line(1), 1);
    assert_eq!(wrapper.wrap_row_to_buffer_line(2), 1);
    assert_eq!(wrapper.wrap_row_to_buffer_line(3), 2);
    assert_eq!(wrapper.wrap_row_to_buffer_line(4), 2);
}

#[test]
fn test_wrap_row_queries_after_incremental_splice() {
    let mut wrapper = TextWrapper::new(test_font(), px(14.), Some(px(10.)));
    let mut text = Rope::from("aa\nbbbb\nc");
    let mut fake_wrap_line = |line: &str, _wrap_width: Pixels, _: usize| {
        if line.len() > 2 {
            vec![Boundary {
                ix: 2,
                next_indent: 0,
            }]
        } else {
            vec![]
        }
    };

    wrapper._update(&text, &(0..text.len()), &text, &mut fake_wrap_line);
    assert_eq!(wrapper.buffer_line_to_wrap_row_range(0), 0..1);
    assert_eq!(wrapper.buffer_line_to_wrap_row_range(1), 1..3);
    assert_eq!(wrapper.buffer_line_to_wrap_row_range(2), 3..4);

    let range = text.line_start_offset(1)..text.line_end_offset(1);
    let new_text = "dd\neeee";
    text.replace(range.clone(), new_text);
    wrapper._update(&text, &range, &Rope::from(new_text), &mut fake_wrap_line);

    assert_eq!(wrapper.lines_count(), 4);
    assert_eq!(wrapper.len(), 5);
    assert_eq!(wrapper.buffer_line_to_wrap_row_range(0), 0..1);
    assert_eq!(wrapper.buffer_line_to_wrap_row_range(1), 1..2);
    assert_eq!(wrapper.buffer_line_to_wrap_row_range(2), 2..4);
    assert_eq!(wrapper.buffer_line_to_wrap_row_range(3), 4..5);
    assert_eq!(wrapper.wrap_row_to_buffer_line(0), 0);
    assert_eq!(wrapper.wrap_row_to_buffer_line(1), 1);
    assert_eq!(wrapper.wrap_row_to_buffer_line(2), 2);
    assert_eq!(wrapper.wrap_row_to_buffer_line(3), 2);
    assert_eq!(wrapper.wrap_row_to_buffer_line(4), 3);
}

#[test]
fn test_line_layout() {
    let mut line_layout = LineLayout::new();

    let line1 = ShapedLine::default().with_len(100);
    let line2 = ShapedLine::default().with_len(50);
    let wrapped_lines = smallvec::smallvec![line1, line2];
    line_layout.set_wrapped_lines(wrapped_lines);
    assert_eq!(line_layout.len(), 150);
    assert_eq!(line_layout.wrapped_lines.len(), 2);
}

#[test]
fn test_position_for_index_prefers_first_leading_empty_visual_line() {
    let mut line_layout = LineLayout::new();
    line_layout.set_wrapped_lines(smallvec::smallvec![
        ShapedLine::default(),
        ShapedLine::default(),
        ShapedLine::default().with_len(3),
    ]);

    assert_eq!(
        line_layout.position_for_index(0, &test_last_layout(px(20.)), false),
        Some(point(px(0.), px(0.)))
    );
}

#[test]
fn test_offset_to_display_point() {
    let font = gpui::Font {
        family: "Arial".into(),
        weight: FontWeight::default(),
        style: FontStyle::Normal,
        features: FontFeatures::default(),
        fallbacks: None,
    };

    let mut wrapper = TextWrapper::new(font, px(14.), None);
    wrapper.text =
        Rope::from("Hello, 世界!\r\nThis is second line.\nThis is third line.\n这里是第 4 行。");
    wrapper.lines = SumTree::from_iter(
        vec![
            // range: 0..15
            LineItem {
                len: Rope::from("Hello, 世界!\r").len(),
                indent: 0,
                wrapped_lines: smallvec::smallvec![0..15],
                valid_widths: WidthRange::empty(),
            },
            // range: 16..36
            LineItem {
                len: Rope::from("This is second line.\n").len(),
                indent: 0,
                wrapped_lines: smallvec::smallvec![0..10, 10..20],
                valid_widths: WidthRange::empty(),
            },
            // range: 37..56
            LineItem {
                len: Rope::from("This is third line.\n").len(),
                indent: 0,
                wrapped_lines: smallvec::smallvec![0..9, 9..15, 15..20],
                valid_widths: WidthRange::empty(),
            },
            // range: 57..79
            LineItem {
                len: Rope::from("这里是第 4 行。").len(),
                indent: 0,
                wrapped_lines: smallvec::smallvec![0..22],
                valid_widths: WidthRange::empty(),
            },
        ],
        &(),
    );

    assert_eq!(
        wrapper.offset_to_display_point(12),
        WrapDisplayPoint::new(0, 0, 12)
    );
    assert_eq!(
        wrapper.offset_to_display_point(15),
        WrapDisplayPoint::new(0, 0, 15)
    );

    assert_eq!(
        wrapper.offset_to_display_point(16),
        WrapDisplayPoint::new(1, 0, 0)
    );
    assert_eq!(
        wrapper.offset_to_display_point(21),
        WrapDisplayPoint::new(1, 0, 5)
    );
    assert_eq!(
        wrapper.offset_to_display_point(27),
        WrapDisplayPoint::new(2, 1, 1)
    );
    assert_eq!(
        wrapper.offset_to_display_point(37),
        WrapDisplayPoint::new(3, 0, 0)
    );
    assert_eq!(
        wrapper.offset_to_display_point(54),
        WrapDisplayPoint::new(5, 2, 2)
    );
    assert_eq!(
        wrapper.offset_to_display_point(59),
        WrapDisplayPoint::new(6, 0, 2)
    );

    assert_eq!(
        wrapper.display_point_to_offset(WrapDisplayPoint::new(6, 0, 2)),
        59
    );
    assert_eq!(
        wrapper.display_point_to_offset(WrapDisplayPoint::new(5, 2, 2)),
        54
    );
    assert_eq!(
        wrapper.display_point_to_offset(WrapDisplayPoint::new(3, 0, 0)),
        37
    );
    assert_eq!(
        wrapper.display_point_to_offset(WrapDisplayPoint::new(2, 1, 1)),
        27
    );
    assert_eq!(
        wrapper.display_point_to_offset(WrapDisplayPoint::new(1, 0, 5)),
        21
    );
    assert_eq!(
        wrapper.display_point_to_offset(WrapDisplayPoint::new(1, 0, 0)),
        16
    );
    assert_eq!(
        wrapper.display_point_to_offset(WrapDisplayPoint::new(0, 0, 15)),
        15
    );
}

#[test]
fn test_wrapping_indent_same_keeps_indent_reserved() {
    let mut wrapper = TextWrapper::new(test_font(), px(14.0), Some(px(10.)));
    wrapper.wrapping_indent = WrappingIndent::Same;
    let text = Rope::from("  abcdefghijklmnopqrstuv");
    let mut fake_wrap_line = |line: &str, _wrap_width: Pixels, _: usize| {
        if line.starts_with(' ') {
            vec![Boundary {
                ix: 5,
                next_indent: 2,
            }]
        } else {
            let mut boundaries = vec![];
            let mut i = 8;
            while i < line.len() {
                boundaries.push(Boundary {
                    ix: i,
                    next_indent: 0,
                });
                i += 8;
            }
            boundaries
        }
    };

    wrapper._update(&text, &(0..text.len()), &text, &mut fake_wrap_line);

    let line = wrapper.line(0).unwrap();
    assert_eq!(line.indent, 2);
    assert_eq!(line.wrapped_lines.as_slice(), [0..5, 5..24]);
}

#[test]
fn test_wrapping_indent_none_continuation_lines_wrapped_at_full_width() {
    let mut wrapper = TextWrapper::new(test_font(), px(14.0), Some(px(10.)));
    wrapper.wrapping_indent = WrappingIndent::None;
    let text = Rope::from("  abcdefghijklmnopqrstuv");
    let mut fake_wrap_line = |line: &str, _wrap_width: Pixels, _: usize| {
        if line.starts_with(' ') {
            vec![Boundary {
                ix: 5,
                next_indent: 2,
            }]
        } else {
            let mut boundaries = vec![];
            let mut i = 8;
            while i < line.len() {
                boundaries.push(Boundary {
                    ix: i,
                    next_indent: 0,
                });
                i += 8;
            }
            boundaries
        }
    };

    wrapper._update(&text, &(0..text.len()), &text, &mut fake_wrap_line);

    let line = wrapper.line(0).unwrap();
    assert_eq!(line.indent, 0);
    assert_eq!(line.wrapped_lines.as_slice(), [0..5, 5..13, 13..21, 21..24]);
}

#[test]
fn test_wrap_indent_offsets_continuation_lines() {
    let mut line_layout = LineLayout::new();
    line_layout.set_wrapped_lines(smallvec::smallvec![
        ShapedLine::default().with_len(5),
        ShapedLine::default().with_len(10),
    ]);

    line_layout = line_layout.wrap_indent(px(20.0));

    let last_layout = LastLayout {
        visible_range: 0..1,
        visible_buffer_lines: vec![0],
        visible_line_byte_offsets: vec![0],
        visible_top: px(0.),
        visible_range_offset: 0..0,
        lines: Rc::new(vec![]),
        line_height: px(20.0),
        wrap_width: Some(px(10.)),
        wrapping_indent: WrappingIndent::Same,
        line_number_width: px(0.),
        line_number_gap: px(0.),
        space_width: px(0.),
        cursor_bounds: None,
        text_align: TextAlign::Left,
        content_width: px(0.),
    };

    assert_eq!(
        line_layout.position_for_index(0, &last_layout, false),
        Some(point(px(0.), px(0.))),
    );

    assert_eq!(
        line_layout.position_for_index(6, &last_layout, false),
        Some(point(px(20.), px(20.))),
    )
}
