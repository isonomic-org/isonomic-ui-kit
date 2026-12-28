use super::*;

#[test]
fn an_unset_gutter_follows_the_editor() {
    let gutter = crate::input::GutterStyle::new();
    assert_eq!(gutter_gap(&gutter), LINE_NUMBER_RIGHT_MARGIN);
    let font = gpui::font("Editor Sans");
    assert_eq!(gutter_font(font.clone(), &gutter), font);

    let gutter = gutter.gap(px(-4.)).font_family("Editor Mono");
    assert_eq!(gutter_gap(&gutter), px(0.));
    assert_eq!(gutter_font(font, &gutter).family.as_ref(), "Editor Mono");
}

#[test]
fn ceil_to_device_pixel_never_shrinks() {
    assert_eq!(ceil_to_device_pixel(px(20.), 1.), px(20.));
    let h = ceil_to_device_pixel(px(20.), 5. / 3.);
    assert!(h >= px(20.), "{h:?}");
    assert_eq!((f32::from(h) * 5. / 3.).round(), 34.);
}

#[gpui::test]
fn editor_line_number_gutter_resizes_with_document_lines(cx: &mut TestAppContext) {
    let (editor, window) = decoration_editor(cx, &"x\n".repeat(8), false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let narrow = editor
            .read(cx)
            .last_layout
            .as_ref()
            .unwrap()
            .line_number_width;

        let longer_text = "x\n".repeat(99);
        editor.update(cx, |state, cx| {
            state.set_value(longer_text.as_str(), window, cx)
        });
        window.draw(cx).clear(cx);
        let middle = editor
            .read(cx)
            .last_layout
            .as_ref()
            .unwrap()
            .line_number_width;
        assert_eq!(middle, narrow, "one to three digits must share a width");

        let longest_text = "x\n".repeat(999);
        editor.update(cx, |state, cx| {
            state.set_value(longest_text.as_str(), window, cx)
        });
        window.draw(cx).clear(cx);
        let wide = editor
            .read(cx)
            .last_layout
            .as_ref()
            .unwrap()
            .line_number_width;

        assert!(
            wide > narrow,
            "more line-number digits must widen the gutter"
        );
    });
}

#[gpui::test]
fn geometric_decorations_use_shaped_wrap_boundaries_and_newline_cells(cx: &mut TestAppContext) {
    let text = "    héllo world héllo world héllo world héllo world\n\nlast";
    let (editor, window) = decoration_editor(cx, text, true);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let state = editor.read(cx);
        let layout = state.last_layout.as_ref().unwrap();
        let first = &layout.lines[0];
        assert!(first.wrapped_lines.len() > 1);
        assert!(first.wrap_indent > px(0.));
        let boundary = first.wrapped_lines[0].len;
        let first_row =
            TextElement::<EditorMode>::layout_range_corners(&(0..boundary), layout).unwrap();
        assert_eq!(
            first_row.len(),
            1,
            "a wrap end must not open the next visual row"
        );
        assert_eq!(first_row[0].top_right.x, first.wrapped_lines[0].width);
        let rest =
            TextElement::<EditorMode>::layout_range_corners(&(boundary..first.len()), layout)
                .unwrap();
        assert_eq!(rest.len(), first.wrapped_lines.len() - 1);
        assert_eq!(rest[0].top_left.y, layout.visible_top + layout.line_height);
        for (index, corners) in rest.iter().enumerate() {
            assert_eq!(
                corners.top_right.x,
                first.wrap_indent + first.wrapped_lines[index + 1].width
            );
            assert_eq!(
                corners.bottom_left.y - corners.top_left.y,
                layout.line_height
            );
        }
        let blank_offset = text.find("\n\n").unwrap() + 1;
        let blank = TextElement::<EditorMode>::layout_range_corners(
            &(blank_offset..blank_offset + 1),
            layout,
        )
        .unwrap();
        assert_eq!(blank.len(), 1);
        assert_eq!(
            blank[0].top_right.x - blank[0].top_left.x,
            layout.space_width
        );
        // A later-line decoration cannot paint the first row via saturating_sub.
        let last_offset = text.rfind("last").unwrap();
        let last =
            TextElement::<EditorMode>::layout_range_corners(&(last_offset..text.len()), layout)
                .unwrap();
        assert_eq!(last.len(), 1);
        assert!(last[0].top_left.y > rest.last().unwrap().top_left.y);
    });
}

#[gpui::test]
fn geometric_decorations_include_crlf_boundaries(cx: &mut TestAppContext) {
    let text = "one\r\ntwo\r\nthree";
    let (editor, window) = decoration_editor(cx, text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        editor.update(cx, |state, cx| {
            state.create_range_decorations_collection(
                vec![
                    RangeDecoration::new(0..8),
                    RangeDecoration::new(3..5),
                    RangeDecoration::new(4..5),
                    RangeDecoration::new(5..8),
                    RangeDecoration::new(9..10),
                ],
                cx,
            );
        });
        window.draw(cx).clear(cx);
        let state = editor.read(cx);
        let layout = state.last_layout.as_ref().unwrap();
        // Shaping retains '\r'; only '\n' needs an additional newline cell.
        assert_eq!(layout.lines[0].len(), "one\r".len());
        assert_eq!(layout.visible_line_byte_offsets, vec![0, 5, 10]);
        let spanning = TextElement::<EditorMode>::layout_range_corners(&(0..8), layout).unwrap();
        assert_eq!(spanning.len(), 2);
        for range in [3..5, 4..5, 9..10] {
            let corners = TextElement::<EditorMode>::layout_range_corners(&range, layout).unwrap();
            assert_eq!(corners.len(), 1);
            assert!(corners[0].top_right.x > corners[0].top_left.x);
        }
        let (fills, frames) = TextElement::new(editor.clone()).layout_range_decorations(
            layout,
            &state.input_bounds,
            window,
            state.input_bounds,
            cx,
        );
        assert!(fills.is_empty());
        assert_eq!(frames.len(), 5);
    });
}

#[gpui::test]
fn default_decoration_collections_address_no_editor(cx: &mut TestAppContext) {
    assert_eq!(GutterDecoration::default().range(), &(0..0));
    assert_eq!(
        OverviewRulerDecoration::default().lane(),
        OverviewRulerLane::Center
    );
    cx.update(|cx| {
        let gutter = GutterDecorationCollection::default();
        gutter.set(vec![GutterDecoration::new(0..1)], cx);
        gutter.append(vec![GutterDecoration::new(1..2)], cx);
        assert!(gutter.get_ranges(cx).is_empty());
        gutter.clear(cx);
        gutter.dispose(cx);

        let ruler = OverviewRulerDecorationCollection::default();
        ruler.set(vec![OverviewRulerDecoration::new(0..1)], cx);
        assert!(ruler.get_ranges(cx).is_empty());
        ruler.dispose(cx);
    });
}

#[gpui::test]
fn overview_ruler_marks_follow_edits_folds_and_new_decorations(cx: &mut TestAppContext) {
    let text = "x\n".repeat(99) + "x";
    let (editor, window) = decoration_editor(cx, &text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        let line = |n: usize| n * 2;
        let ruler = editor.update(cx, |state, cx| {
            state.create_overview_ruler_decorations_collection(
                vec![OverviewRulerDecoration::new(line(50)..line(51))],
                cx,
            )
        });
        let top = |window: &mut Window, cx: &mut App| {
            window.draw(cx).clear(cx);
            let state = editor.read(cx);
            let snapshot = state.editor_scrollbar_snapshot.get().unwrap();
            let marks = layout_overview_ruler(state, &snapshot, Scrollbar::width());
            assert_eq!(marks.len(), 1);
            marks[0].bounds.top()
        };
        let start = top(window, cx);
        assert_eq!(top(window, cx), start, "nothing changed, nothing moves");

        editor.update(cx, |state, cx| {
            state.replace_text_in_range(Some(0..0), &"y\n".repeat(10), window, cx)
        });
        let edited = top(window, cx);
        assert!(
            edited > start,
            "ten lines inserted above move the mark down"
        );

        editor.update(cx, |state, cx| {
            state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 30)], cx);
            state.display_map.set_folded(0, true);
            cx.notify();
        });
        let folded = top(window, cx);
        assert!(folded < edited, "folding rows above moves the mark up");

        ruler.set(vec![OverviewRulerDecoration::new(line(90)..line(91))], cx);
        assert!(
            top(window, cx) > folded,
            "new decorations replace the old marks"
        );
    });
}

#[gpui::test]
fn geometric_decorations_track_edits_history_replacement_and_owner_lifetime(
    cx: &mut TestAppContext,
) {
    let (editor, window) = decoration_editor(cx, "abc def", false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        let (first, second) = editor.update(cx, |state, cx| {
            (
                state.create_range_decorations_collection(vec![RangeDecoration::new(4..7)], cx),
                state.create_range_decorations_collection(vec![RangeDecoration::new(0..3)], cx),
            )
        });
        editor.update(cx, |state, cx| {
            state.set_selected_range(0..0, cx);
            state.replace_text_in_range(None, "\n", window, cx);
        });
        assert_eq!(first.get_ranges(cx), vec![5..8]);
        editor.update(cx, |state, cx| state.undo(&Undo, window, cx));
        assert_eq!(first.get_ranges(cx), vec![4..7]);
        editor.update(cx, |state, cx| state.redo(&Redo, window, cx));
        assert_eq!(first.get_ranges(cx), vec![5..8]);
        first.clear(cx);
        assert_eq!(second.get_ranges(cx), vec![1..4]);
        first.append(vec![RangeDecoration::new(5..8)], cx);
        editor.update(cx, |state, cx| state.replace_all("formatted", window, cx));
        assert_eq!(first.get_ranges(cx), vec![0..9]);
        editor.update(cx, |state, cx| state.undo(&Undo, window, cx));
        // Annotations are transformed, not snapshotted in undo history.
        assert_eq!(first.get_ranges(cx), vec![0..8]);
        editor.update(cx, |state, cx| state.set_value("new", window, cx));
        assert_eq!(first.get_ranges(cx), vec![0..3]);
        let clone = first.clone();
        first.dispose(cx);
        clone.append(vec![RangeDecoration::new(0..1)], cx);
        assert!(clone.get_ranges(cx).is_empty());
        assert_eq!(second.get_ranges(cx), vec![0..3]);
        editor.update(cx, |state, cx| state.set_value("", window, cx));
        assert!(second.get_ranges(cx).is_empty());
        window.draw(cx).clear(cx);
    });
}

#[test]
fn test_plain_text_decorations_include_unstyled_gaps() {
    let decoration = HighlightStyle {
        background_color: Some(gpui::red()),
        ..Default::default()
    };
    let styles = compose_decorations(Vec::new(), [(2..5, decoration)], 0..10).unwrap();

    assert_eq!(
        styles
            .iter()
            .map(|(range, _)| range.clone())
            .collect::<Vec<_>>(),
        vec![0..2, 2..5, 5..10]
    );
    assert_eq!(styles[0].1, HighlightStyle::default());
    assert_eq!(styles[1].1.background_color, Some(gpui::red()));
    assert_eq!(styles[2].1, HighlightStyle::default());
}

#[test]
fn test_first_decoration_collection_has_precedence() {
    let first = [TextDecoration::new(
        0..4,
        HighlightStyle {
            background_color: Some(gpui::red()),
            ..Default::default()
        },
    )];
    let second = [TextDecoration::new(
        0..4,
        HighlightStyle {
            background_color: Some(gpui::blue()),
            ..Default::default()
        },
    )];

    let styles =
        compose_decoration_collections(Vec::new(), [&first[..], &second[..]], 0..4).unwrap();

    assert_eq!(styles.len(), 1);
    assert_eq!(styles[0].1.background_color, Some(gpui::red()));
}

#[test]
fn test_editor_gutter_covers_the_complete_fixed_column() {
    let input_bounds = Bounds::new(point(px(10.), px(20.)), size(px(300.), px(80.)));

    assert_eq!(
        editor_gutter_bounds(
            input_bounds,
            px(48.),
            px(16.),
            Edges {
                top: px(2.),
                right: px(3.),
                bottom: px(5.),
                left: px(7.),
            },
        ),
        Bounds::new(point(px(3.), px(18.)), size(px(55.), px(103.)))
    );
}

#[test]
fn test_align_runs_to_char_boundaries() {
    let run = TextRun {
        len: 0,
        font: gpui::font(".SystemUIFont"),
        color: gpui::blue(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let runs = |lens: &[usize]| {
        lens.iter()
            .map(|&len| TextRun { len, ..run.clone() })
            .collect::<Vec<_>>()
    };
    let lens = |runs: &[TextRun]| runs.iter().map(|run| run.len).collect::<Vec<_>>();

    // "你好，世界" is 15 bytes; boundaries at 0, 3, 6, 9, 12, 15.
    let text = "你好，世界";

    // Aligned runs pass through untouched.
    assert_eq!(align_runs_to_char_boundaries(text, &runs(&[3, 12])), None);

    // A mid-char boundary (4) snaps up to the next boundary (6).
    let aligned = align_runs_to_char_boundaries(text, &runs(&[4, 11])).unwrap();
    assert_eq!(lens(&aligned), vec![6, 9]);

    // Several boundaries inside the same char collapse into one run.
    let aligned = align_runs_to_char_boundaries(text, &runs(&[1, 1, 13])).unwrap();
    assert_eq!(lens(&aligned), vec![3, 12]);

    // Overshooting runs are capped at the text length.
    let aligned = align_runs_to_char_boundaries(text, &runs(&[3, 20])).unwrap();
    assert_eq!(lens(&aligned), vec![3, 12]);

    // Undershooting runs keep the shortfall (the tail is left unshaped,
    // matching `runs_for_range` clipping).
    assert_eq!(align_runs_to_char_boundaries(text, &runs(&[3, 3])), None);
}

#[test]
fn test_split_runs_by_bg_segments() {
    let run = TextRun {
        len: 0,
        font: gpui::font(".SystemUIFont"),
        color: gpui::blue(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };

    let runs = vec![
        TextRun {
            len: 5,
            ..run.clone()
        },
        TextRun {
            len: 7,
            ..run.clone()
        },
        TextRun { len: 24, ..run },
    ];

    let bg_segments = vec![(8..12, gpui::red()), (12..18, gpui::blue())];
    let result = split_runs_by_bg_segments(5, &runs, &bg_segments);
    assert_eq!(
        result.iter().map(|run| run.len).collect::<Vec<_>>(),
        vec![3, 2, 2, 5, 1, 23]
    );
    assert_eq!(result[0].color, gpui::blue());
    assert_eq!(result[1].color, gpui::black());
    assert_eq!(result[2].color, gpui::black());
    assert_eq!(result[3].color, gpui::black());
    assert_eq!(result[4].color, gpui::black());
    assert_eq!(result[5].color, gpui::blue());
}

#[test]
fn test_empty_bottom_height_outside_code_editor() {
    // Single-line / plain-text / auto-grow modes never reserve empty
    // bottom space, regardless of any override.
    for override_rows in [None, Some(0), Some(3), Some(99)] {
        assert_eq!(
            empty_bottom_height(false, override_rows, px(800.), px(20.)),
            px(0.),
        );
    }
}

#[test]
fn test_empty_bottom_height_code_editor_default() {
    // `None`: roughly half the viewport, floored at
    // `BOTTOM_MARGIN_ROWS * line_height` so the empty area never
    // collapses to "less than a few lines" on tiny viewports.
    let line_height = px(20.);

    // Viewport much taller than the floor → half-viewport wins.
    assert_eq!(
        empty_bottom_height(true, None, px(800.), line_height),
        px(400.),
    );

    // Viewport shorter than 2 × floor → floor wins.
    let floor = BOTTOM_MARGIN_ROWS * line_height;
    assert_eq!(empty_bottom_height(true, None, px(40.), line_height), floor);
}
