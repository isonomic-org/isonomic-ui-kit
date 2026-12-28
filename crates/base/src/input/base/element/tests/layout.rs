use super::*;

#[test]
fn smaller_line_numbers_drop_onto_the_text_baseline() {
    // Same metrics: nothing moves.
    assert_eq!(baseline_offset(px(10.), px(3.), px(10.), px(3.)), px(0.));
    // Numbers at 80%: centred, their baseline sits 0.7px too high.
    let shift = baseline_offset(px(10.), px(3.), px(8.), px(2.4));
    assert!((shift - px(0.7)).abs() < px(0.001), "{shift:?}");
}

#[test]
fn line_number_column_stays_at_three_digits_then_grows_up_to_seven() {
    assert_eq!(line_number_len(1), 3);
    assert_eq!(line_number_len(9), 3);
    assert_eq!(line_number_len(10), 3);
    assert_eq!(line_number_len(999), 3);
    assert_eq!(line_number_len(1_000), 4);
    assert_eq!(line_number_len(999_999), 6);
    assert_eq!(line_number_len(9_999_999), 7);
    assert_eq!(line_number_len(10_000_000), 7);
}

#[test]
fn displayed_line_number_stays_within_seven_digits() {
    assert_eq!(displayed_line_number(42), 42);
    assert_eq!(displayed_line_number(9_999_999), 9_999_999);
    assert_eq!(displayed_line_number(10_000_000), 9_999_999);
}

#[test]
fn fit_content_height_ignores_sub_device_pixel_excess() {
    // 5/3: a 20px row in a box taffy snapped to 33 device px (19.8px).
    assert_eq!(fit_content_height(px(20.), px(19.8), 5. / 3.), px(19.8));
    // 1.2: f32 layout gives 59.999996px for three 20px rows.
    assert_eq!(
        fit_content_height(px(60.), px(59.999996), 1.2),
        px(59.999996)
    );
    // A full device pixel more is real overflow.
    assert_eq!(fit_content_height(px(21.), px(19.8), 5. / 3.), px(21.));
    assert_eq!(fit_content_height(px(80.), px(60.), 1.2), px(80.));
    // Short content still fills the viewport.
    assert_eq!(fit_content_height(px(10.), px(60.), 1.), px(60.));
}

#[gpui::test]
fn gutter_decorations_reserve_a_strip_and_mark_lines_and_boundaries(cx: &mut TestAppContext) {
    let text = "one\ntwo\nthree\nfour";
    let (editor, window) = decoration_editor(cx, text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        let gutter_width = |cx: &App| {
            editor
                .read(cx)
                .last_layout
                .as_ref()
                .unwrap()
                .line_number_width
        };
        window.draw(cx).clear(cx);
        let without = gutter_width(cx);
        let collection = editor.update(cx, |state, cx| {
            state.create_gutter_decorations_collection(Vec::new(), cx)
        });
        window.draw(cx).clear(cx);
        assert_eq!(
            gutter_width(cx),
            without + px(3.) + GUTTER_DECORATION_GAP,
            "an empty collection still reserves the strip"
        );

        let two = text.find("two").unwrap();
        let four = text.find("four").unwrap();
        collection.set(
            vec![
                GutterDecoration::new(two..four).with_color(gpui::red()),
                GutterDecoration::new(four..four),
                GutterDecoration::new(text.len()..text.len()),
            ],
            cx,
        );
        window.draw(cx).clear(cx);
        {
            let state = editor.read(cx);
            let rows: Vec<_> = state
                .extras
                .gutter_decorations(0..usize::MAX)
                .into_iter()
                .map(|decoration| {
                    decoration_rows(&state.text, &state.display_map, decoration.range())
                })
                .collect();
            // A range ending at a line's start leaves that line alone, and the
            // end of a document without a final newline is below its last line.
            assert_eq!(
                rows,
                vec![
                    DecorationRows::Lines {
                        rows: 1..3,
                        folded_start: false
                    },
                    DecorationRows::Boundary(3),
                    DecorationRows::Boundary(4),
                ]
            );
            let layout = state.last_layout.as_ref().unwrap();
            let line_height = layout.line_height;
            let bounds = state.input_bounds;
            let marks = TextElement::new(editor.clone()).layout_gutter_decorations(
                bounds.origin.x,
                &bounds,
                &bounds,
                layout,
                None,
                cx,
            );
            assert_eq!(
                marks[0].bounds,
                Bounds::new(
                    point(bounds.origin.x, bounds.origin.y + line_height),
                    size(px(3.), line_height * 2.)
                )
            );
            assert_eq!(marks[0].background, gpui::red().into());
            assert_eq!(
                marks[1].bounds.center().y,
                bounds.origin.y + line_height * 3.
            );
            assert_eq!(
                marks[2].bounds.center().y,
                bounds.origin.y + line_height * 4.
            );
        }

        collection.dispose(cx);
        window.draw(cx).clear(cx);
        assert_eq!(gutter_width(cx), without, "no collection, no strip");
    });
}

#[gpui::test]
fn gutter_decorations_starting_in_a_fold_mark_its_row_and_the_rest(cx: &mut TestAppContext) {
    let text = "top\nhidden one\nhidden two\nend\nlast";
    let (editor, window) = decoration_editor(cx, text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        let hidden = 4..text.find("end").unwrap();
        let into_end = 4..text.find("last").unwrap();
        let boundary = text.find("hidden two").unwrap();
        editor.update(cx, |state, cx| {
            state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 3)], cx);
            state.display_map.set_folded(0, true);
            state.create_gutter_decorations_collection(
                vec![
                    GutterDecoration::new(hidden)
                        .with_color(gpui::red())
                        .with_folded_color(gpui::blue()),
                    GutterDecoration::new(into_end)
                        .with_color(gpui::red())
                        .with_folded_color(gpui::blue()),
                    GutterDecoration::new(boundary..boundary),
                    GutterDecoration::new(0..text.len()),
                ],
                cx,
            );
        });
        window.draw(cx).clear(cx);
        let state = editor.read(cx);
        let rows: Vec<_> = state
            .extras
            .gutter_decorations(0..usize::MAX)
            .into_iter()
            .map(|decoration| decoration_rows(&state.text, &state.display_map, decoration.range()))
            .collect();
        // Rows 0, 1 and 2 show "top" (the fold), "end" and "last".
        let lines = |rows: Range<usize>, folded_start| DecorationRows::Lines { rows, folded_start };
        assert_eq!(
            rows,
            vec![
                lines(0..1, true),
                lines(0..2, true),
                lines(0..1, true),
                lines(0..3, false),
            ]
        );
        let layout = state.last_layout.as_ref().unwrap();
        let line_height = layout.line_height;
        let bounds = state.input_bounds;
        let marks = TextElement::new(editor.clone()).layout_gutter_decorations(
            bounds.origin.x,
            &bounds,
            &bounds,
            layout,
            None,
            cx,
        );
        let colors: Vec<_> = marks.iter().map(|mark| mark.background).collect();
        assert_eq!(
            colors[..3],
            [gpui::blue().into(), gpui::blue().into(), gpui::red().into()],
            "the fold's row takes the folded color and the rest of the range its own"
        );
        assert_eq!(marks[0].bounds.size.height, line_height);
        assert_eq!(marks[2].bounds.top(), bounds.origin.y + line_height);
        assert_eq!(marks[2].bounds.size.height, line_height);
    });
}

#[gpui::test]
fn gutter_decorations_only_lay_out_the_visible_rows(cx: &mut TestAppContext) {
    let text = "x\n".repeat(100);
    let (editor, window) = decoration_editor(cx, &text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        let line = |n: usize| n * 2;
        editor.update(cx, |state, cx| {
            let mut decorations: Vec<_> = (0..100)
                .map(|n| GutterDecoration::new(line(n)..line(n + 1)))
                .collect();
            decorations.push(GutterDecoration::new(line(40)..line(40)));
            state.create_gutter_decorations_collection(decorations, cx);
        });
        window.draw(cx).clear(cx);
        editor.update(cx, |state, cx| {
            let height = state.last_layout.as_ref().unwrap().line_height;
            state.set_scroll_offset(point(px(0.), -height * 40.), cx);
        });
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
        let state = editor.read(cx);
        let layout = state.last_layout.as_ref().unwrap();
        assert_eq!(layout.visible_range.start, 40);
        let span = visible_buffer_span(&state.text, &state.display_map, &layout.visible_range);
        let found = state.extras.gutter_decorations(span.start..span.end + 1);
        assert!(found.len() < 20, "queried {} of 101 marks", found.len());
        assert!(
            found
                .iter()
                .any(|decoration| decoration.range() == &(line(40)..line(40))),
            "a boundary at the first visible line's start is found"
        );
        assert!(
            found
                .iter()
                .all(|decoration| decoration.range().start >= line(39))
        );

        // Prepaint hands over the text bounds moved by the scroll offset.
        let mut scrolled = state.input_bounds;
        scrolled.origin.y -= layout.line_height * 40.;
        let marks = TextElement::new(editor.clone()).layout_gutter_decorations(
            state.input_bounds.origin.x,
            &scrolled,
            &state.input_bounds,
            layout,
            None,
            cx,
        );
        assert!(!marks.is_empty() && marks.len() <= found.len());
        assert!(marks.iter().all(|mark| {
            mark.bounds.bottom() >= state.input_bounds.top()
                && mark.bounds.top() <= state.input_bounds.bottom()
        }));
    });
}

#[gpui::test]
fn overview_ruler_marks_follow_the_content_height_and_merge(cx: &mut TestAppContext) {
    let text = "x\n".repeat(99) + "x";
    let (editor, window) = decoration_editor(cx, &text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        let line = |n: usize| n * 2;
        let (green, red, blue) = (gpui::green(), gpui::red(), gpui::blue());
        editor.update(cx, |state, cx| {
            state.create_overview_ruler_decorations_collection(
                vec![
                    OverviewRulerDecoration::new(line(0)..line(50))
                        .with_lane(OverviewRulerLane::Left)
                        .with_color(green),
                    OverviewRulerDecoration::new(line(80)..line(80))
                        .with_lane(OverviewRulerLane::Left)
                        .with_color(red),
                    OverviewRulerDecoration::new(line(50)..line(60))
                        .with_lane(OverviewRulerLane::Left)
                        .with_color(green),
                    OverviewRulerDecoration::new(line(10)..line(11)).with_color(blue),
                ],
                cx,
            );
        });
        window.draw(cx).clear(cx);
        let state = editor.read(cx);
        let snapshot = state.editor_scrollbar_snapshot.get().unwrap();
        let layout = &snapshot.layout;
        let content_height = layout.scroll_size.height + layout.bounds.size.height
            - layout.scroll_viewport_size.height;
        assert!(content_height > layout.bounds.size.height);
        let y = |row: usize| {
            layout.bounds.top()
                + (snapshot.padding_top + snapshot.line_height * row as f32)
                    * (layout.bounds.size.height / content_height)
        };
        let track_left = layout.bounds.right() - Scrollbar::width();
        let third = Scrollbar::width() / 3.;

        let marks = layout_overview_ruler(state, &snapshot, Scrollbar::width());
        assert_eq!(marks.len(), 3, "touching marks of one color merge");
        // Left lane, in document order: the merged run, then the boundary.
        assert_eq!(
            marks[0].bounds,
            Bounds::new(point(track_left, y(0)), size(third, y(60) - y(0)))
        );
        assert_eq!(marks[0].background, green.into());
        assert_eq!(marks[1].bounds.size.height, MIN_OVERVIEW_RULER_MARK_HEIGHT);
        assert!((marks[1].bounds.center().y - y(80)).abs() < px(0.01));
        assert_eq!(marks[1].background, red.into());
        // The center lane is the default.
        assert_eq!(marks[2].bounds.left(), track_left + third);
        assert_eq!(marks[2].bounds.size.height, MIN_OVERVIEW_RULER_MARK_HEIGHT);

        // A wider themed track moves and widens the lanes with it.
        let wide = layout_overview_ruler(state, &snapshot, px(21.));
        assert_eq!(wide[0].bounds.left(), layout.bounds.right() - px(21.));
        assert_eq!(wide[0].bounds.size.width, px(7.));
    });
}

#[gpui::test]
fn geometric_decorations_project_folds_without_changing_tracked_ranges(cx: &mut TestAppContext) {
    let text = "top\nhidden one\nhidden two\nend\nlast";
    let (editor, window) = decoration_editor(cx, text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        let hidden = 4..text.find("end").unwrap();
        let collection = editor.update(cx, |state, cx| {
            state.apply_highlighter_fold_candidates(vec![FoldRange::new(0, 3)], cx);
            state.display_map.set_folded(0, true);
            state
                .create_range_decorations_collection(vec![RangeDecoration::new(hidden.clone())], cx)
        });
        window.draw(cx).clear(cx);
        {
            let state = editor.read(cx);
            let layout = state.last_layout.as_ref().unwrap();
            assert_eq!(layout.visible_buffer_lines, vec![0, 3, 4]);
            assert!(TextElement::<EditorMode>::layout_range_corners(&hidden, layout).is_none());
            let (_, frames) = TextElement::new(editor.clone()).layout_range_decorations(
                layout,
                &state.input_bounds,
                window,
                state.input_bounds,
                cx,
            );
            assert!(frames.is_empty());
            let spanning =
                TextElement::<EditorMode>::layout_range_corners(&(0..text.len()), layout).unwrap();
            assert_eq!(spanning.len(), 3);
            assert_eq!(spanning[1].top_left.y, spanning[0].bottom_left.y);
        }
        assert_eq!(collection.get_ranges(cx), vec![hidden.clone()]);
        editor.update(cx, |state, cx| {
            state.display_map.set_folded(0, false);
            cx.notify();
        });
        window.draw(cx).clear(cx);
        let state = editor.read(cx);
        let layout = state.last_layout.as_ref().unwrap();
        let revealed = TextElement::<EditorMode>::layout_range_corners(&hidden, layout).unwrap();
        assert_eq!(revealed.len(), 2);
        assert_eq!(collection.get_ranges(cx), vec![hidden]);
    });
}

#[test]
fn frame_outline_is_continuous_across_different_line_widths() {
    let corners = [
        Corners {
            top_left: point(px(2.), px(0.)),
            top_right: point(px(20.), px(0.)),
            bottom_left: point(px(2.), px(10.)),
            bottom_right: point(px(20.), px(10.)),
        },
        Corners {
            top_left: point(px(0.), px(10.)),
            top_right: point(px(12.), px(10.)),
            bottom_left: point(px(0.), px(20.)),
            bottom_right: point(px(12.), px(20.)),
        },
    ];

    assert_eq!(
        frame_outline_points(&corners),
        vec![
            point(px(2.), px(0.)),
            point(px(20.), px(0.)),
            point(px(20.), px(10.)),
            point(px(12.), px(10.)),
            point(px(12.), px(20.)),
            point(px(0.), px(20.)),
            point(px(0.), px(10.)),
            point(px(2.), px(10.)),
            point(px(2.), px(0.)),
        ]
    );
}
