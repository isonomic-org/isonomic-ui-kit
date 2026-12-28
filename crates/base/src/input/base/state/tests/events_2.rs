use super::*;

#[gpui::test]
fn test_inline_token_hover_older_exit_keeps_newer_snapshot(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenPresentation};
    use gpui::{Bounds, point, px, size};
    cx.update(crate::init);
    let view = InputView::build(cx, |state| state.default_value("@a @b"));
    let bounds = Bounds::new(point(px(10.), px(20.)), size(px(100.), px(20.)));
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state
                    .replace_range_with_token(0..2, InlineToken::new("a", "@a"), window, cx)
                    .unwrap();
                state
                    .replace_range_with_token(3..5, InlineToken::new("b", "@b"), window, cx)
                    .unwrap();
                state.set_token_presentation(
                    InlineTokenPresentation::default().on_token_hover(|_, _, _| {}),
                );
                // The pointer moves A -> B; GPUI dispatches B's enter
                // before A's exit.
                state
                    .token_hover(0, bounds, true, None)
                    .expect("hover enters A");
                state
                    .token_hover(3, bounds, true, None)
                    .expect("hover enters B");
                let (_, exit_a) = state.token_hover(0, bounds, false, None).expect("A exits");
                assert!(!exit_a.is_hovered());
                // B's snapshot must survive A's late exit.
                assert_eq!(
                    state
                        .hovered_token
                        .as_ref()
                        .expect("B still hovered")
                        .span
                        .token()
                        .id()
                        .as_ref(),
                    "b"
                );
                // Removing B afterwards still produces B's reconciled exit.
                state.set_value("no tokens", window, cx);
                state.token_bounds.clear();
                let (listener, exit_b) = state.reconcile_token_hover().expect("B must exit");
                assert!(!exit_b.is_hovered());
                assert_eq!(exit_b.token().id().as_ref(), "b");
                drop(listener);
            });
        })
        .unwrap();
}

#[gpui::test]
fn test_inline_token_hover_late_exit_matches_replaced_token(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenPresentation};
    cx.update(crate::init);
    let view = InputView::build(cx, |state| state.default_value("@a"));
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                let a = InlineToken::new("a", "@a");
                let b = InlineToken::new("b", "@a");
                state
                    .replace_range_with_token(0..2, a.clone(), window, cx)
                    .unwrap();
                state.set_token_presentation(
                    InlineTokenPresentation::default().on_token_hover(|_, _, _| {}),
                );
                let bounds = gpui::Bounds::default();
                state.token_hover(0, bounds, true, Some(&a)).unwrap();
                state
                    .replace_range_with_token(0..2, b.clone(), window, cx)
                    .unwrap();
                state.token_hover(0, bounds, true, Some(&b)).unwrap();
                let (_, exit_a) = state.token_hover(0, bounds, false, Some(&a)).unwrap();
                assert_eq!(exit_a.token().id().as_ref(), "a");
                assert_eq!(state.hovered_token.as_ref().unwrap().span.token(), &b);
                let (_, exit_b) = state.token_hover(0, bounds, false, Some(&b)).unwrap();
                assert_eq!(exit_b.token().id().as_ref(), "b");
                assert!(state.pending_token_hover_exits.is_empty());
            });
        })
        .unwrap();
}

#[gpui::test]
fn test_inline_token_hover_exit_keeps_entry_utf16_after_edit(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenPresentation};
    use gpui::EntityInputHandler as _;
    cx.update(crate::init);
    let view = InputView::build(cx, |state| state.default_value("🙂 @a"));
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state
                    .replace_range_with_token(5..7, InlineToken::new("a", "@a"), window, cx)
                    .unwrap();
                state.set_token_presentation(
                    InlineTokenPresentation::default().on_token_hover(|_, _, _| {}),
                );
                let bounds = gpui::Bounds::default();
                let (_, enter) = state.token_hover(5, bounds, true, None).unwrap();
                assert_eq!(enter.range_utf16(), (3, 5));
                state.replace_text_in_range(Some(0..2), "abcd", window, cx);
                assert_eq!(state.token_spans()[0].range(), 5..7);
                let (_, exit) = state.token_hover(5, bounds, false, None).unwrap();
                assert_eq!(exit.range_utf16(), (3, 5));
            });
        })
        .unwrap();
}

#[gpui::test]
fn test_inline_token_hover_callback_edit_preserves_both_exits(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenPresentation};
    cx.update(crate::init);
    let view = InputView::build(cx, |state| state.default_value("@a @b"));
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state
                    .replace_range_with_token(0..2, InlineToken::new("a", "@a"), window, cx)
                    .unwrap();
                state
                    .replace_range_with_token(3..5, InlineToken::new("b", "@b"), window, cx)
                    .unwrap();
                state.set_token_presentation(
                    InlineTokenPresentation::default().on_token_hover(|_, _, _| {}),
                );
                let bounds = gpui::Bounds::default();
                state.token_hover(0, bounds, true, None).unwrap();
                state.token_hover(3, bounds, true, None).unwrap();
                // Model an edit in B's enter callback before A's queued exit.
                state.set_value("gone", window, cx);
                let (_, exit_a) = state.token_hover(0, bounds, false, None).unwrap();
                assert_eq!(exit_a.token().id().as_ref(), "a");
                let (_, exit_b) = state.reconcile_token_hover().unwrap();
                assert_eq!(exit_b.token().id().as_ref(), "b");
                assert!(state.token_hover(0, bounds, false, None).is_none());
                assert!(state.reconcile_token_hover().is_none());
            });
        })
        .unwrap();
}

#[gpui::test]
fn test_scroll_bounce_ordinary_mouse_wheel_does_not_stretch(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| {
        state.scroll_bounce(true).default_value(long_text())
    });
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        view.input.update(cx, |state, cx| {
            state.on_scroll_wheel(
                &ScrollEvent {
                    delta: gpui::ScrollDelta::Lines(point(0., -100_000.)),
                    touch_phase: gpui::TouchPhase::Moved,
                    ..Default::default()
                },
                window,
                cx,
            );
            assert!(state.scroll_handle.offset().y < px(0.));
            assert_eq!(state.overscroll.offset(), 0.);
        });
    });
}

/// Hover must reach the whole visible editor after scrolling, not only
/// the part that overlaps the unscrolled text bounds.
#[gpui::test]
fn test_hover_reaches_bottom_of_scrolled_editor(cx: &mut TestAppContext) {
    use crate::input::{Diagnostic, Position};
    struct Frame(Entity<crate::input::EditorState>);
    impl Render for Frame {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            crate::input::InputBase::new("frame")
                .h(px(100.))
                .child(crate::input::Editor::new(&self.0))
        }
    }

    cx.update(crate::init);
    let text = (0..100).map(|i| format!("line {i}\n")).collect::<String>();
    let mut input = None;
    let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
        let state = cx.new(|cx| crate::input::EditorState::new(window, cx).default_value(text));
        input = Some(state.clone());
        Frame(state)
    });
    let input = input.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    input.update(&mut cx, |state, _| {
        state.diagnostics_mut().unwrap().push(Diagnostic::new(
            Position::new(0, 0)..Position::new(100, 0),
            "everywhere",
        ));
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.on_scroll_wheel(
                &ScrollEvent {
                    delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-400.))),
                    ..Default::default()
                },
                window,
                cx,
            );
        })
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let bounds = input.read_with(&cx, |state, _| state.input_bounds);
    cx.simulate_mouse_move(
        point(bounds.center().x, bounds.bottom() - px(5.)),
        None,
        gpui::Modifiers::default(),
    );
    assert!(
        input.read_with(&cx, |state, _| state.diagnostic_popover().is_some()),
        "no hover at the bottom of a scrolled editor, bounds {bounds:?}"
    );
}

#[gpui::test]
fn test_set_value_on_unfocused_input_stays_quiet(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};

    cx.update(crate::init);
    let mut input = None;
    let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
        input = Some(cx.new(|cx| crate::input::InputState::new(window, cx)));
        gpui::EmptyView
    });
    let input = input.unwrap();
    cx.run_until_parked();

    let notifications = Rc::new(Cell::new(0));
    let count = notifications.clone();
    let _subscription = cx.update(|cx| cx.observe(&input, move |_, _| count.set(count.get() + 1)));
    cx.run_until_parked();

    // Seeding a form is a write, so it notifies once. The input is not
    // focused and draws no caret, so nothing may notify after that.
    window
        .update(cx, |_, window, cx| {
            input.update(cx, |state, cx| state.set_value("seeded", window, cx));
        })
        .unwrap();
    cx.run_until_parked();
    let settled = notifications.get();

    cx.executor()
        .advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();

    assert_eq!(
        notifications.get(),
        settled,
        "an unfocused input is blinking, and every blink repaints the view it is in"
    );
}

#[gpui::test]
fn test_number_input_clamp_on_blur(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| {
        state
            .mask_pattern(MaskPattern::Number {
                separator: None,
                fraction: None,
            })
            .min(10.)
            .max(100.)
    });
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    // Out-of-range values are allowed while typing, and clamped on blur.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "1000", window, cx);
            assert_eq!(state.value(), "1000");
            state.clamp_number_value(window, cx);
            assert_eq!(state.value(), "100");

            let range = state.range_to_utf16(&(0..state.text.len()));
            state.replace_text_in_range(Some(range), "1", window, cx);
            assert_eq!(state.value(), "1");
            state.clamp_number_value(window, cx);
            assert_eq!(state.value(), "10");
        });
    });
}

#[gpui::test]
fn test_undo_manager_coalesces_adjacent_typing_transactions(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "a", window, cx);
            state.replace_text_in_range(None, "b", window, cx);
            assert_eq!(state.value(), "ab");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_undo_manager_blur_commits_the_typing_session(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "before blur", window, cx);
            state.on_blur(window, cx);
            state.on_focus(window, cx);
            state.replace_text_in_range(None, " after focus", window, cx);
            assert_eq!(state.value(), "before blur after focus");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "before blur");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_undo_manager_keeps_rapid_lines_in_distinct_transactions(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            let enter = Enter {
                secondary: false,
                shift: false,
            };
            state.replace_text_in_range(None, "a", window, cx);
            state.enter(&enter, window, cx);
            state.replace_text_in_range(None, "b", window, cx);
            state.enter(&enter, window, cx);
            state.replace_text_in_range(None, "c", window, cx);
            assert_eq!(state.value(), "a\nb\nc");

            for expected in ["a\nb\n", "a\nb", "a\n", "a", ""] {
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), expected);
            }
        });
    });
}

#[gpui::test]
fn test_undo_manager_cut_and_repeated_pastes_are_distinct_transactions(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "alpha beta gamma", window, cx);
            state.set_selected_range(6..10, cx);
            state.cut(&Cut, window, cx);
            assert_eq!(state.value(), "alpha  gamma");

            state.paste(&Paste, window, cx);
            state.paste(&Paste, window, cx);
            assert_eq!(state.value(), "alpha betabeta gamma");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "alpha beta gamma");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "alpha  gamma");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "alpha beta gamma");
        });
    });
}

#[gpui::test]
fn test_undo_manager_multiline_replacement_is_one_atomic_transaction(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "before", window, cx);
            state.set_selected_range(0..6, cx);
            state.replace_text_in_range(None, "line one\nline two\n第三行", window, cx);
            assert_eq!(state.value(), "line one\nline two\n第三行");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "before");
            assert_eq!(state.selected_range(), 0..6);
            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "line one\nline two\n第三行");
        });
    });
}
