use super::*;

#[gpui::test]
fn accessibility_actions_recheck_live_editability(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (state, cx) = cx.add_window_view(|window, cx| {
        crate::input::InputState::new(window, cx).default_value("initial")
    });
    let changes = Rc::new(Cell::new(0));
    let observed = changes.clone();
    let _subscription = cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &InputEvent, _| {
            if matches!(event, InputEvent::Change) {
                observed.set(observed.get() + 1);
            }
        })
    });
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.handle_accessibility_set_value(None, window, cx);
            state.handle_accessibility_focus(window, cx);
            assert!(state.focus_handle.is_focused(window));
        });
        window.draw(cx).clear(cx);
    });
    assert_eq!(state.read_with(cx, |state, _| state.value()), "initial");
    assert_eq!(changes.get(), 0);

    let action = gpui::accesskit::ActionData::Value("updated🦀".into());
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.handle_accessibility_set_value(Some(&action), window, cx)
        });
    });
    assert_eq!(state.read_with(cx, |state, _| state.value()), "updated🦀");
    assert_eq!(changes.get(), 1);
    for disabled in [false, true] {
        cx.update(|window, cx| {
            window.blur(cx);
            state.update(cx, |state, cx| {
                state.set_disabled(disabled, cx);
                state.set_readonly(!disabled, cx);
                state.handle_accessibility_focus(window, cx);
                assert_eq!(state.focus_handle.is_focused(window), !disabled);
                let rejected = gpui::accesskit::ActionData::Value("rejected".into());
                state.handle_accessibility_set_value(Some(&rejected), window, cx);
            });
        });
        assert_eq!(state.read_with(cx, |state, _| state.value()), "updated🦀");
        assert_eq!(changes.get(), 1);
    }
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_disabled(false, cx);
            state.set_readonly(false, cx);
            state.handle_accessibility_focus(window, cx);
        });
        window.draw(cx).clear(cx);
        window.dispatch_action(Box::new(Undo), cx);
    });
    assert_eq!(state.read_with(cx, |state, _| state.value()), "initial");
    cx.update(|window, cx| {
        state.update(cx, |state, cx| {
            state.set_masked(true, window, cx);
            state.handle_accessibility_set_value(Some(&action), window, cx);
        });
    });
    assert_eq!(state.read_with(cx, |state, _| state.value()), "updated🦀");
}

#[gpui::test]
fn test_inline_token_click_selects_it(cx: &mut TestAppContext) {
    use crate::input::InlineToken;
    cx.update(crate::init);
    let view = InputView::build(cx, |state| state.default_value("before @alice after"));
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state
                    .replace_range_with_token(7..13, InlineToken::new("a", "@alice"), window, cx)
                    .unwrap();
                state.set_selected_range(0..0, cx);
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = view
        .input
        .read_with(&visual, |state, _| state.range_to_bounds(&(7..13)).unwrap());
    visual.simulate_click(bounds.center(), gpui::Modifiers::default());
    visual.run_until_parked();
    view.input.read_with(&visual, |state, _| {
        assert_eq!(state.selected_range(), 7..13, "a click selects the token");
    });
}

#[gpui::test]
fn test_inline_token_hover_reports_presence_without_selecting(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenPresentation};
    use gpui::{Bounds, point, px, size};
    cx.update(crate::init);
    let view = InputView::build(cx, |state| state.default_value("before @alice after"));
    let bounds = Bounds::new(point(px(10.), px(20.)), size(px(100.), px(20.)));
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state
                    .replace_range_with_token(7..13, InlineToken::new("a", "@alice"), window, cx)
                    .unwrap();
                state.set_token_presentation(
                    InlineTokenPresentation::default().on_token_hover(|_, _, _| {}),
                );
                state.set_selected_range(0..0, cx);
            });
        })
        .unwrap();
    view.window_handle
        .update(cx, |_, _, cx| {
            view.input.update(cx, |state, _| {
                let (_, entered) = state
                    .token_hover(7, bounds, true, None)
                    .expect("hover enters an enabled token");
                assert!(entered.is_hovered());
                assert_eq!(entered.token().id().as_ref(), "a");
                assert_eq!(entered.range(), 7..13);
                assert_eq!(entered.bounds(), bounds);
                let (_, left) = state
                    .token_hover(7, bounds, false, None)
                    .expect("hover leaves the same token");
                assert!(!left.is_hovered());
                assert_eq!(state.selected_range(), 0..0, "hover never selects");
                assert!(state.token_hover(99, bounds, true, None).is_none());
            });
        })
        .unwrap();

    // Disabled tokens suppress hover, matching click; readonly allows it.
    view.window_handle
        .update(cx, |_, _, cx| {
            view.input.update(cx, |state, cx| {
                state.set_disabled(true, cx);
            });
        })
        .unwrap();
    view.window_handle
        .update(cx, |_, _, cx| {
            view.input.update(cx, |state, _| {
                assert!(state.token_hover(7, bounds, true, None).is_none())
            })
        })
        .unwrap();
    view.window_handle
        .update(cx, |_, _, cx| {
            view.input.update(cx, |state, cx| {
                state.set_disabled(false, cx);
                state.set_readonly(true, cx);
            });
        })
        .unwrap();
    view.window_handle
        .update(cx, |_, _, cx| {
            view.input.update(cx, |state, _| {
                assert!(state.token_hover(7, bounds, true, None).is_some())
            })
        })
        .unwrap();

    // Without a hover listener there is no hover activation.
    view.window_handle
        .update(cx, |_, _, cx| {
            view.input.update(cx, |state, _| {
                state.set_token_presentation(InlineTokenPresentation::default());
            });
        })
        .unwrap();
    view.window_handle
        .update(cx, |_, _, cx| {
            view.input.update(cx, |state, _| {
                assert!(state.token_hover(7, bounds, true, None).is_none())
            })
        })
        .unwrap();
}

#[gpui::test]
fn test_inline_token_hover_exit_delivered_when_token_removed(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenPresentation};
    use std::cell::RefCell;
    use std::rc::Rc;
    cx.update(crate::init);
    let view = InputView::build(cx, |state| state.default_value("before @alice after"));
    let events: Rc<RefCell<Vec<(SharedString, bool)>>> = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state
                    .replace_range_with_token(7..13, InlineToken::new("a", "@alice"), window, cx)
                    .unwrap();
                state.set_token_presentation(
                    InlineTokenPresentation::default()
                        .token(|_, _, _| div().w(px(100.)).h(px(20.)))
                        .on_token_hover(move |event, _, _| {
                            sink.borrow_mut()
                                .push((event.token().id().clone(), event.is_hovered()));
                        }),
                );
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    let known_bounds = view.input.read_with(&visual, |state, _| {
        state
            .token_bounds
            .get(&7)
            .copied()
            .expect("placed token bounds")
    });
    visual.simulate_mouse_move(known_bounds.center(), None, gpui::Modifiers::default());
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(events.borrow().as_slice(), &[("a".into(), true)]);

    // Remove the token while the pointer is still over its stale row: the
    // exit must fire even though the token element that owns the hover
    // mask is gone.
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input
                .update(cx, |state, cx| state.set_value("no tokens", window, cx));
        })
        .unwrap();
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        events.borrow().as_slice(),
        &[("a".into(), true), ("a".into(), false)]
    );
}

#[gpui::test]
fn test_inline_token_hover_bounds_stay_single_row_at_wrap_boundary(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenPresentation};
    cx.update(crate::init);
    let view = InputView::build_textarea(cx, |state| {
        state
            .rows(4)
            .default_value("aaaa bbbb cccc dddd @alice eeee ffff")
    });
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state
                    .replace_range_with_token(20..26, InlineToken::new("a", "@alice"), window, cx)
                    .unwrap();
                state.set_token_presentation(
                    InlineTokenPresentation::default().token(|_, _, _| div().w(px(60.)).h(px(20.))),
                );
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    let (placed, ranged, line_height) = view.input.read_with(&visual, |state, _| {
        (
            state
                .token_bounds
                .get(&20)
                .copied()
                .expect("placed token bounds"),
            state.range_to_bounds(&(20..26)),
            state.last_layout.as_ref().unwrap().line_height,
        )
    });
    // The laid-out element always occupies exactly one row of height, even
    // when the range-extent path resolves the same end boundary onto the
    // next visual row at a soft-wrap edge.
    assert!(placed.size.height <= line_height + px(1.), "{placed:?}");
    assert!(
        placed.size.width <= px(61.) && placed.size.width > px(0.),
        "{placed:?}"
    );
    if let Some(ranged) = ranged {
        assert!(
            ranged.size.height >= placed.size.height - px(1.),
            "{ranged:?} vs {placed:?}"
        );
    }
}

#[gpui::test]
fn test_inline_token_hover_same_offset_replacement_exits_predecessor(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenPresentation};
    use std::{cell::RefCell, rc::Rc};
    cx.update(crate::init);
    let view = InputView::build(cx, |state| state.default_value("@alice!"));
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state
                    .replace_range_with_token(0..6, InlineToken::new("a", "@alice"), window, cx)
                    .unwrap();
                state.set_token_presentation(
                    InlineTokenPresentation::default()
                        .token(|_, _, _| div().w(px(100.)).h(px(20.)))
                        .on_token_hover(move |event, _, _| {
                            sink.borrow_mut()
                                .push((event.token().id().clone(), event.is_hovered()));
                        }),
                );
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(view.window_handle.into(), cx);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    let bounds = view
        .input
        .read_with(&visual, |state, _| state.token_bounds[&0]);
    visual.simulate_mouse_move(bounds.center(), None, gpui::Modifiers::default());
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(events.borrow().as_slice(), &[("a".into(), true)]);

    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state
                    .replace_range_with_token(0..6, InlineToken::new("b", "@alice"), window, cx)
                    .unwrap();
            });
        })
        .unwrap();
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.simulate_mouse_move(
        bounds.center() + gpui::point(px(1.), px(0.)),
        None,
        gpui::Modifiers::default(),
    );
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        events.borrow().as_slice(),
        &[("a".into(), true), ("a".into(), false), ("b".into(), true)]
    );
    // Disabling keeps the token mounted; re-enabling must reset GPUI's
    // retained hover state even with a stationary pointer.
    view.input
        .update(&mut visual, |state, cx| state.set_disabled(true, cx));
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.run_until_parked();
    assert_eq!(events.borrow().last(), Some(&("b".into(), false)));
    view.input
        .update(&mut visual, |state, cx| state.set_disabled(false, cx));
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.run_until_parked();
    visual.simulate_mouse_move(bounds.center(), None, gpui::Modifiers::default());
    visual.run_until_parked();
    assert_eq!(
        events.borrow().as_slice(),
        &[
            ("a".into(), true),
            ("a".into(), false),
            ("b".into(), true),
            ("b".into(), false),
            ("b".into(), true)
        ]
    );
    visual.simulate_mouse_move(
        bounds.bottom_right() + gpui::point(px(10.), px(10.)),
        None,
        gpui::Modifiers::default(),
    );
    visual.run_until_parked();
    assert_eq!(
        events.borrow().as_slice(),
        &[
            ("a".into(), true),
            ("a".into(), false),
            ("b".into(), true),
            ("b".into(), false),
            ("b".into(), true),
            ("b".into(), false)
        ]
    );
}
