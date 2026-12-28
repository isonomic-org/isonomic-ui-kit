use super::*;

#[gpui::test]
fn multi_line_auto_grow_textarea_does_not_scroll_at_1_2(cx: &mut TestAppContext) {
    let (height, scroll, line) = textarea_layout(cx, 1.2, "a\nb\nc", 1, 8);
    assert!(
        height >= line * 3. - px(0.01) && height < line * 4.,
        "{height:?}"
    );
    assert!(scroll <= height, "scrollable {scroll:?} in {height:?}");
}

#[gpui::test]
fn auto_grow_textarea_at_its_cap_does_not_scroll(cx: &mut TestAppContext) {
    let (height, scroll, _) = textarea_layout(cx, 5. / 3., "1\n2\n3", 1, 3);
    assert!(scroll <= height, "scrollable {scroll:?} in {height:?}");
}

#[gpui::test]
fn auto_grow_textarea_past_its_cap_still_scrolls(cx: &mut TestAppContext) {
    let (height, scroll, line) = textarea_layout(cx, 5. / 3., "1\n2\n3\n4\n5", 1, 3);
    assert!(height < line * 4., "{height:?}");
    assert!(scroll > height, "scrollable {scroll:?} in {height:?}");
}

#[gpui::test]
fn scroll_bounce_keeps_the_scrollbar_viewport_fixed(cx: &mut TestAppContext) {
    let text = (0..60)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let (editor, window) = decoration_editor(cx, &text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let viewport = editor
            .read(cx)
            .editor_scrollbar_snapshot
            .get()
            .unwrap()
            .layout
            .bounds;
        let text_origin = editor.read(cx).last_bounds.unwrap().origin;
        editor.update(cx, |state, cx| {
            state.set_scroll_bounce(true, cx);
            state.on_scroll_wheel(
                &gpui::ScrollEvent {
                    delta: gpui::ScrollDelta::Pixels(point(px(0.), px(60.))),
                    touch_phase: gpui::TouchPhase::Started,
                    ..Default::default()
                },
                window,
                cx,
            );
        });
        window.draw(cx).clear(cx);
        let state = editor.read(cx);
        let stretch = state.overscroll.offset();
        assert!(stretch > 0.);
        assert_eq!(
            state.editor_scrollbar_snapshot.get().unwrap().layout.bounds,
            viewport
        );
        assert_eq!(
            state.last_bounds.unwrap().origin.y,
            text_origin.y + px(stretch)
        );
    });
}

#[gpui::test]
fn a_textarea_keeps_its_scroll_from_the_area_around_it(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let text = (1..=40)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let outer = gpui::ScrollHandle::new();
    let mut textarea = None;
    let window = cx.open_window(size(px(240.), px(400.)), |window, cx| {
        let state = cx.new(|cx| crate::input::TextareaState::new(window, cx).default_value(text));
        textarea = Some(state.clone());
        NestedTextarea(state, outer.clone())
    });
    let textarea = textarea.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let swipe = |cx: &mut VisualTestContext, y: f32| {
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(100.), px(y)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-40.))),
            touch_phase: gpui::TouchPhase::Moved,
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };
    swipe(&mut cx, 160.);
    let scrolled = cx.update(|_, cx| textarea.read(cx).scroll_handle.offset().y);
    assert!(scrolled < px(0.), "the textarea scrolls");
    assert_eq!(outer.offset().y, px(0.), "the area around it does not");
    swipe(&mut cx, 40.);
    assert_eq!(outer.offset().y, px(-40.), "outside the textarea it does");
}

#[gpui::test]
fn set_scroll_offset_past_the_end_is_clamped(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let text = (1..=40)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let mut textarea = None;
    let window = cx.open_window(size(px(240.), px(400.)), |window, cx| {
        let state = cx.new(|cx| crate::input::TextareaState::new(window, cx).default_value(text));
        textarea = Some(state.clone());
        TextareaHarness(state)
    });
    let textarea = textarea.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        textarea.update(cx, |state, cx| {
            state.set_scroll_offset(point(px(0.), px(-10_000.)), cx)
        });
        window.draw(cx).clear(cx);

        let state = textarea.read(cx);
        let painted = state
            .editor_scrollbar_snapshot
            .get()
            .unwrap()
            .cursor_scroll_offset;
        let furthest = (state.input_bounds.size.height - state.scroll_size.height).min(px(0.));
        assert!(furthest < px(0.));
        assert_eq!(painted.y, furthest);

        let layout = state.last_layout.as_ref().unwrap();
        let rows = viewport_visible_lines(state.input_bounds.size.height, layout.line_height);
        assert!(layout.visible_range.len() >= rows);
    });
}

#[gpui::test]
fn set_scroll_offset_past_the_end_is_clamped_in_a_code_editor(cx: &mut TestAppContext) {
    let text = (1..=40)
        .map(|line| format!("line {line}"))
        .collect::<Vec<_>>()
        .join("\n");
    let (editor, window) = decoration_editor(cx, &text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        editor.update(cx, |state, cx| {
            state.set_scroll_offset(point(px(0.), px(-10_000.)), cx)
        });
        window.draw(cx).clear(cx);

        let state = editor.read(cx);
        let painted = state
            .editor_scrollbar_snapshot
            .get()
            .unwrap()
            .cursor_scroll_offset;
        // The furthest offset includes the room below the last line.
        let furthest = state.input_bounds.size.height - state.scroll_size.height;
        assert!(-furthest > state.input_bounds.size.height);
        assert_eq!(painted.y, furthest);
    });
}

#[gpui::test]
fn horizontal_scroll_is_clamped_before_text_and_caret_layout(cx: &mut TestAppContext) {
    let (editor, window) = decoration_editor(cx, "short text", false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let state = editor.read(cx);
        let layout = state.last_layout.clone().unwrap();
        let input_bounds = state.input_bounds;
        let scroll_size = input_bounds.size;
        let element = TextElement::new(editor.clone());
        let mut bounds = input_bounds;
        let (baseline, _, _, _) =
            element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);

        // Both a stale offset after deletion and a deferred scroll target must
        // be limited before either text or carets are positioned this frame.
        for deferred in [None, Some(point(px(-80.), px(0.)))] {
            editor.update(cx, |state, _| {
                state.scroll_handle.set_offset(point(px(-40.), px(0.)));
                state.deferred_scroll_offset = deferred;
            });
            let mut bounds = input_bounds;
            let (carets, offset, _, _) =
                element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);
            assert_eq!(offset.x, px(0.));
            assert_eq!(bounds.origin.x, input_bounds.origin.x);
            assert_eq!(carets.len(), baseline.len());
            for (caret, original) in carets.iter().zip(&baseline) {
                assert_eq!(caret.bounds.origin.x, original.bounds.origin.x);
            }
            editor.update(cx, |state, cx| {
                state.scroll_size = scroll_size;
                state.update_scroll_offset(Some(offset), cx);
                assert_eq!(state.scroll_handle.offset().x, offset.x);
            });
        }
    });
}

#[gpui::test]
fn horizontal_scroll_extent_excludes_placeholder(cx: &mut TestAppContext) {
    let (editor, window) = decoration_editor(cx, "", false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let empty_width = editor.read(cx).scroll_size.width;

        for placeholder in ["W".repeat(300), "Short hint".to_string()] {
            editor.update(cx, |state, cx| {
                state.set_placeholder(placeholder, window, cx);
            });
            window.draw(cx).clear(cx);
            assert_eq!(
                editor.read(cx).scroll_size.width,
                empty_width,
                "placeholder must not create horizontal scrollable content"
            );
        }
    });
}

#[gpui::test]
fn horizontal_scroll_extent_covers_the_widest_laid_out_line(cx: &mut TestAppContext) {
    // The first line is longest by bytes, but the second renders wider.
    let narrow = format!("e{}", "\u{301}".repeat(200));
    let wide = "W".repeat(300);
    let text = format!("{narrow}\n{wide}");
    let (editor, window) = decoration_editor(cx, &text, false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert_horizontal_scroll_reaches_line_end(&editor, text.len(), window, cx);

        // Editing the wider line invalidates the cached measurement.
        let wider = "W".repeat(400);
        let edited = format!("{narrow}\n{wider}");
        editor.update(cx, |state, cx| state.set_value(edited.as_str(), window, cx));
        window.draw(cx).clear(cx);
        assert_horizontal_scroll_reaches_line_end(&editor, edited.len(), window, cx);

        // A larger font must widen the extent instead of reusing the old
        // measurement.
        let before = editor.read(cx).scroll_size.width;
        window.set_rem_size(px(24.));
        window.draw(cx).clear(cx);
        let after = editor.read(cx).scroll_size.width;
        assert!(
            after > before,
            "growing the font should widen the scroll extent: {after} > {before}"
        );
        assert_horizontal_scroll_reaches_line_end(&editor, edited.len(), window, cx);
    });
}

#[gpui::test]
fn aligned_horizontal_scroll_clamps_deferred_targets(cx: &mut TestAppContext) {
    let (editor, window) = decoration_editor(cx, &"wide text ".repeat(80), false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let mut layout = editor.read(cx).last_layout.clone().unwrap();
        let input_bounds = editor.read(cx).input_bounds;
        let element = TextElement::new(editor.clone());

        for alignment in [TextAlign::Left, TextAlign::Right, TextAlign::Center] {
            layout.text_align = alignment;
            for overflow in [px(0.), px(120.)] {
                let scroll_size =
                    size(input_bounds.size.width + overflow, input_bounds.size.height);
                let minimum = if alignment == TextAlign::Left {
                    -overflow
                } else {
                    -overflow - CURSOR_WIDTH
                };
                editor.update(cx, |state, _| {
                    state.text_align = alignment;
                    state.last_selected_range = Some(*state.active_selection());
                    state.deferred_scroll_offset = Some(point(minimum, px(0.)));
                });
                let mut bounds = input_bounds;
                let (expected, _, _, _) =
                    element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);

                for target in [minimum - px(100.), px(100.)] {
                    editor.update(cx, |state, _| {
                        state.deferred_scroll_offset = Some(point(target, px(0.)));
                    });
                    let mut bounds = input_bounds;
                    let (carets, offset, _, _) =
                        element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);
                    let expected_offset = if target < minimum { minimum } else { px(0.) };
                    assert_eq!(offset.x, expected_offset);
                    assert_eq!(bounds.left(), input_bounds.left() + expected_offset);
                    if target < minimum {
                        assert_eq!(carets[0].bounds, expected[0].bounds);
                    }
                    if alignment == TextAlign::Right {
                        assert!(carets[0].bounds.right() <= input_bounds.right());
                    }
                    editor.update(cx, |state, cx| {
                        state.scroll_size = scroll_size;
                        state.update_scroll_offset(Some(offset), cx);
                        assert_eq!(state.scroll_handle.offset().x, expected_offset);
                    });
                }
            }
        }
    });
}

#[gpui::test]
fn deferred_horizontal_scroll_moves_every_caret(cx: &mut TestAppContext) {
    use super::super::super::{cursor::CursorSelection, selection::CursorId};

    let (editor, window) = decoration_editor(cx, &"wide text ".repeat(80), false);
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let layout = editor.read(cx).last_layout.clone().unwrap();
        let input_bounds = editor.read(cx).input_bounds;
        let scroll_size = size(input_bounds.size.width + px(120.), input_bounds.size.height);
        let element = TextElement::new(editor.clone());

        for offsets in [[0, 2, 4], [0, 4, 2], [4, 0, 2]] {
            editor.update(cx, |state, _| {
                state.selections.replace_all(
                    offsets
                        .into_iter()
                        .enumerate()
                        .map(|(id, offset)| CursorSelection::new(CursorId::new(id), offset, offset))
                        .collect(),
                );
                state.last_selected_range = Some(*state.active_selection());
                state.scroll_handle.set_offset(point(px(0.), px(0.)));
                state.deferred_scroll_offset = None;
            });
            let mut bounds = input_bounds;
            let (baseline, _, _, _) =
                element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);
            editor.update(cx, |state, _| {
                state.deferred_scroll_offset = Some(point(px(-60.), px(0.)));
            });
            let mut bounds = input_bounds;
            let (carets, offset, _, _) =
                element.layout_cursors(&layout, &mut bounds, scroll_size, window, cx);
            assert_eq!(offset.x, px(-60.));
            assert_eq!(carets.len(), 3);
            for (caret, original) in carets.iter().zip(baseline) {
                assert_eq!(caret.bounds.left(), original.bounds.left() - px(60.));
            }
        }
    });
}
