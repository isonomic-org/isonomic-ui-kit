use super::*;

#[gpui::test]
fn test_scroll_bounce_stretches_past_the_end_and_springs_back(cx: &mut TestAppContext) {
    use gpui::TouchPhase::{Ended, Moved, Started};

    let view = InputView::build_textarea(cx, |state| {
        state.scroll_bounce(true).default_value(long_text())
    });
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let drawn_at = |cx: &mut VisualTestContext| {
        view.input
            .read_with(cx, |state, _| state.last_bounds.unwrap().origin.y)
    };

    swipe(&view, &mut cx, -20., Started);
    swipe(&view, &mut cx, -100_000., Moved);
    let (end, stretch) = view.input.read_with(&cx, |state, _| {
        (state.scroll_handle.offset().y, state.overscroll.offset())
    });
    assert!(end < px(0.), "the text scrolled to its end");
    assert!(stretch < 0., "the rest stretched the edge: {stretch}");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let stretched_at = drawn_at(&mut cx);

    swipe(&view, &mut cx, 0., Ended);
    for _ in 0..120 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    view.input.read_with(&cx, |state, _| {
        assert_eq!(state.overscroll.offset(), 0., "the edge sprang back");
        assert_eq!(
            state.scroll_handle.offset().y,
            end,
            "scrolling stayed exact"
        );
    });
    let moved = (stretched_at - drawn_at(&mut cx)).as_f32();
    assert!(
        (moved - stretch).abs() < 0.001,
        "the stretch only moved where the text was drawn: {moved} vs {stretch}"
    );
}

#[gpui::test]
fn test_scroll_bounce_stays_put_under_reduced_motion(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let view = InputView::build_textarea(cx, |state| {
        state.scroll_bounce(true).default_value(long_text())
    });
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let (end, stretch) = swipe_past_the_end(&view, &mut cx);
    assert!(end < px(0.), "the text still scrolls");
    assert_eq!(stretch, 0., "the edge does not stretch");
}

#[gpui::test]
fn test_scroll_bounce_follows_the_platform_by_default(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| state.default_value(long_text()));
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let (end, stretch) = swipe_past_the_end(&view, &mut cx);
    assert!(end < px(0.), "the text scrolls");
    assert_eq!(
        stretch != 0.,
        crate::ScrollBounce::enabled_by_default(),
        "the edge stretches where the platform's scroll views do"
    );
}

#[gpui::test]
fn test_scroll_bounce_leaves_text_that_fits(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| {
        state.scroll_bounce(true).default_value("one line")
    });
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let (end, stretch) = swipe_past_the_end(&view, &mut cx);
    assert_eq!((end, stretch), (px(0.), 0.));
}

#[gpui::test]
fn test_scroll_bounce_resets_when_replacement_text_fits(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| {
        state.scroll_bounce(true).default_value(long_text())
    });
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let (_, stretch) = swipe_past_the_end(&view, &mut cx);
    assert!(stretch < 0.);
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.set_value("short", window, cx));
        window.draw(cx).clear(cx);
    });
    swipe(&view, &mut cx, 0., gpui::TouchPhase::Ended);
    view.input.read_with(&cx, |state, _| {
        assert_eq!(state.overscroll.offset(), 0.);
        assert_eq!(state.scroll_handle.offset().y, px(0.));
    });
}

#[gpui::test]
fn test_scroll_bounce_releases_when_the_end_packet_is_horizontal(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| {
        state.scroll_bounce(true).default_value(long_text())
    });
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let (_, stretch) = swipe_past_the_end(&view, &mut cx);
    assert!(stretch < 0.);
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.on_scroll_wheel(
                &ScrollEvent {
                    delta: gpui::ScrollDelta::Pixels(point(px(1.), px(0.))),
                    touch_phase: gpui::TouchPhase::Ended,
                    ..Default::default()
                },
                window,
                cx,
            );
        });
    });
    for _ in 0..120 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(
        view.input
            .read_with(&cx, |state, _| state.overscroll.offset()),
        0.
    );
}

#[gpui::test]
fn test_scroll_bounce_new_wheel_input_interrupts_the_return(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| {
        state.scroll_bounce(true).default_value(long_text())
    });
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let (end, stretch) = swipe_past_the_end(&view, &mut cx);
    assert!(stretch < 0.);
    swipe(&view, &mut cx, 0., gpui::TouchPhase::Ended);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(16));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        view.input.update(cx, |state, cx| {
            state.on_scroll_wheel(
                &ScrollEvent {
                    delta: gpui::ScrollDelta::Lines(point(0., 2.)),
                    touch_phase: gpui::TouchPhase::Moved,
                    ..Default::default()
                },
                window,
                cx,
            );
            assert!(state.scroll_handle.offset().y > end);
            assert_eq!(state.overscroll.offset(), 0.);
        });
    });
}

#[gpui::test]
fn test_turning_scroll_bounce_off_drops_the_stretch(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| {
        state.scroll_bounce(true).default_value(long_text())
    });
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let (_, stretch) = swipe_past_the_end(&view, &mut cx);
    assert!(stretch < 0., "the edge stretched: {stretch}");
    view.input
        .update(&mut cx, |state, cx| state.set_scroll_bounce(false, cx));
    assert_eq!(
        view.input
            .read_with(&cx, |state, _| state.overscroll.offset()),
        0.
    );
}

#[gpui::test]
fn test_noop_scroll_notifies_diagnostic_dismissal(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    cx.update(crate::init);
    let mut input = None;
    let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
        input = Some(cx.new(|cx| crate::input::EditorState::new(window, cx)));
        gpui::EmptyView
    });
    let input = input.unwrap();
    input.update(cx, |state, cx| {
        state.input_bounds = Bounds::new(Point::default(), size(px(100.), px(20.)));
        state.scroll_size = size(px(100.), px(20.));
        state.present_diagnostic(crate::input::DiagnosticEntry::default(), cx);
    });
    let notifications = Rc::new(Cell::new(0));
    let count = notifications.clone();
    let _subscription = cx.update(|cx| cx.observe(&input, move |_, _| count.set(count.get() + 1)));

    window
        .update(cx, |_, window, cx| {
            input.update(cx, |state, cx| {
                state.on_scroll_wheel(
                    &ScrollEvent {
                        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-40.))),
                        ..Default::default()
                    },
                    window,
                    cx,
                );
                assert_eq!(state.scroll_handle.offset(), Point::default());
                assert!(state.diagnostic_popover().is_none());
            });
        })
        .unwrap();
    assert_eq!(
        notifications.get(),
        1,
        "clearing a diagnostic must notify even when scrolling is clamped"
    );
    window
        .update(cx, |_, window, cx| {
            input.update(cx, |state, cx| {
                state.on_scroll_wheel(
                    &ScrollEvent {
                        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-40.))),
                        ..Default::default()
                    },
                    window,
                    cx,
                );
            });
        })
        .unwrap();
    assert_eq!(notifications.get(), 1, "an unchanged input must stay quiet");
}

#[gpui::test]
fn test_input_scroll_offset_notifies_only_on_change(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    cx.update(crate::init);
    let mut input = None;
    let _window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
        input = Some(cx.new(|cx| crate::input::InputState::new(window, cx)));
        gpui::EmptyView
    });
    let input = input.unwrap();
    let notifications = Rc::new(Cell::new(0));
    let count = notifications.clone();
    let _subscription = cx.update(|cx| cx.observe(&input, move |_, _| count.set(count.get() + 1)));

    input.update(cx, |state, _| {
        state.input_bounds = Bounds::new(Point::default(), size(px(100.), px(20.)));
        state.scroll_size = size(px(300.), px(20.));
    });
    for target in [
        None,
        Some(point(px(0.), px(0.))),
        Some(point(px(20.), px(50.))),
    ] {
        input.update(cx, |state, cx| state.update_scroll_offset(target, cx));
        assert_eq!(
            notifications.get(),
            0,
            "an unchanged clamped offset must stay quiet"
        );
    }
    input.update(cx, |state, cx| {
        state.update_scroll_offset(Some(point(px(-40.), px(0.))), cx);
        assert_eq!(state.scroll_handle.offset(), point(px(-40.), px(0.)));
    });
    assert_eq!(notifications.get(), 1, "a scroll must notify");
    input.update(cx, |state, cx| {
        state.update_scroll_offset(Some(point(px(-400.), px(50.))), cx);
        assert_eq!(state.scroll_handle.offset(), point(px(-200.), px(0.)));
    });
    assert_eq!(notifications.get(), 2);
    input.update(cx, |state, cx| {
        state.update_scroll_offset(Some(point(px(-500.), px(0.))), cx);
    });
    assert_eq!(
        notifications.get(),
        2,
        "clamping to the current offset must stay quiet"
    );
    input.update(cx, |state, cx| {
        state.scroll_size.width = px(110.);
        state.update_scroll_offset(None, cx);
        assert_eq!(state.scroll_handle.offset(), point(px(-10.), px(0.)));
    });
    assert_eq!(
        notifications.get(),
        3,
        "a smaller scroll range must clamp and notify"
    );
}

/// Regression test: `scroll_to` at end-of-buffer must produce a deferred
/// scroll target within the safe scroll range, so the painted frame
/// matches what `update_scroll_offset` persists (no jitter). A small
/// `cursor_surrounding_lines` override used to mismatch the hardcoded
/// 3-line edge clearance in `scroll_to`, overshooting `safe_y_min`.
#[gpui::test]
fn test_scroll_to_eob_does_not_overshoot_safe_range(cx: &mut TestAppContext) {
    let input_view = InputView::new(cx);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    // JetBrains-style: 1 trailing empty row + 1-line cursor surrounding.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_scroll_beyond_last_line(Some(1), window, cx);
            state.set_cursor_surrounding_lines(Some(1), window, cx);
            let text: String = (1..=50)
                .map(|i| format!("line {i}"))
                .collect::<Vec<_>>()
                .join("\n");
            state.set_value(text, window, cx);
        });
    });
    cx.run_until_parked();

    // Sanity: paint populated `scroll_size` and `input_bounds` — without
    // these, `safe_y_min` below collapses to 0 and the assertion is vacuous.
    cx.update(|_, cx| {
        input.read_with(cx, |state, _| {
            assert!(
                state.scroll_size.height > px(0.),
                "scroll_size not populated by initial paint"
            );
            assert!(
                state.input_bounds.size.height > px(0.),
                "input_bounds not populated by initial paint"
            );
        });
    });

    // Move cursor to end with downward direction — same code path as a
    // `Down` keystroke at EOB. `scroll_to` runs synchronously inside
    // `move_to`; inspect `deferred_scroll_offset` in the same closure
    // before the next paint consumes and clears it.
    cx.update(|_, cx| {
        input.update(cx, |state, cx| {
            let end = state.text.len();
            state.move_to(end, Some(MoveDirection::Down), cx);

            let deferred = state
                .deferred_scroll_offset
                .expect("scroll_to should populate deferred_scroll_offset");
            let safe_y_min =
                (-state.scroll_size.height + state.input_bounds.size.height).min(px(0.));

            assert!(
                deferred.y >= safe_y_min,
                "deferred_scroll_offset.y = {:?} below safe_y_min = {:?} \
                     — paint would jitter (Bug C regression)",
                deferred.y,
                safe_y_min,
            );
        });
    });
}

#[gpui::test]
fn test_next_search_match_reveals_with_padding_after_manual_scroll(cx: &mut TestAppContext) {
    assert_search_reveals_with_padding_after_manual_scroll(false, cx);
}

#[gpui::test]
fn test_previous_search_match_reveals_with_padding_after_manual_scroll(cx: &mut TestAppContext) {
    assert_search_reveals_with_padding_after_manual_scroll(true, cx);
}
