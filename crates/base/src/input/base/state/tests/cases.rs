use super::*;

#[gpui::test]
fn revealing_a_password_keeps_text_assistance_disabled(cx: &mut TestAppContext) {
    cx.update(crate::init);
    cx.open_window(size(px(400.), px(100.)), |window, cx| {
        let state = cx.new(|cx| crate::input::InputState::new(window, cx).masked(true));
        let hidden = state.read(cx).text_input_configuration();
        assert!(!hidden.autocorrect && !hidden.suggestions);
        assert_eq!(hidden.autocapitalize, Autocapitalize::None);

        // The component's reveal button uses this same state transition.
        state.update(cx, |state, cx| state.toggle_masked(window, cx));
        assert_eq!(state.read(cx).text_input_configuration(), hidden);
        state.update(cx, |state, cx| state.toggle_masked(window, cx));
        assert_eq!(state.read(cx).text_input_configuration(), hidden);
        gpui::EmptyView
    });
}

#[gpui::test]
fn context_menu_handler_is_deferred_and_respects_disabled(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};
    cx.update(crate::init);
    let input_view = InputView::new(cx);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;
    let calls = Rc::new(Cell::new(0usize));
    let items = Rc::new(Cell::new(0usize));
    let menu_focus = cx.update(|_, cx| cx.focus_handle());

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            let calls2 = calls.clone();
            let items2 = items.clone();
            let menu_focus = menu_focus.clone();
            state.on_context_menu(Rc::new(move |menu, _, _, window, cx| {
                calls2.set(calls2.get() + 1);
                items2.set(menu.items.len());
                menu_focus.focus(window, cx);
            }));
            state.handle_right_click_menu(point(px(0.), px(0.)), 0, window, cx);
        })
    });
    assert_eq!(calls.get(), 1);
    assert_eq!(items.get(), 0);
    input.read_with(&cx, |state, _| {
        assert_eq!(
            state
                .selection_focus
                .as_ref()
                .and_then(WeakFocusHandle::upgrade)
                .as_ref(),
            Some(&menu_focus),
            "the menu callback must retain selection without reborrowing its input"
        );
    });

    // A custom handler may keep using the same, already-focused menu.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.handle_right_click_menu(point(px(0.), px(0.)), 0, window, cx);
        });
    });
    assert_eq!(calls.get(), 2);
    cx.update(|window, cx| {
        assert!(input.read(cx).has_selection_focus(window, cx));
    });

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.disabled = true;
            state.handle_right_click_menu(point(px(0.), px(0.)), 0, window, cx);
        })
    });
    assert_eq!(calls.get(), 2);
}

#[gpui::test]
fn test_number_step(cx: &mut TestAppContext) {
    let input = InputView::build(cx, |state| state).input;

    cx.update(|cx| {
        input.update(cx, |_state, cx| {
            assert_eq!(
                NumberStep::from(5.).value(123., StepAction::Increment, cx),
                5.
            );

            // The step can differ by direction at a boundary: at 1.0 it
            // is 0.1 going down and 0.5 going up.
            let step = NumberStep::by_value(|value, action, _cx| {
                let below = match action {
                    StepAction::Increment => value < 1.0,
                    StepAction::Decrement => value <= 1.0,
                };
                if below { 0.1 } else { 0.5 }
            });
            assert_eq!(step.value(0.5, StepAction::Increment, cx), 0.1);
            assert_eq!(step.value(1.0, StepAction::Increment, cx), 0.5);
            assert_eq!(step.value(1.0, StepAction::Decrement, cx), 0.1);
            assert_eq!(step.value(2.0, StepAction::Decrement, cx), 0.5);
        });
    });
}

#[gpui::test]
fn test_mask_pattern_accepts_non_ascii_text(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state.mask_pattern("9999年99月"));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "2024年12月", window, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        input.read_with(cx, |state, _| {
            assert_eq!(state.value(), "2024年12月");
        });
    });
}

/// Unfolding at a position opens exactly the folds hiding it.
///
/// A fold keeps its own first and last line visible, so a position on
/// either of them opens nothing. Nested folds all open at once, sibling
/// folds stay closed, and the opened ranges stay fold candidates.
#[gpui::test]
fn test_unfold_at(cx: &mut TestAppContext) {
    use crate::input::{FoldRange, Position};

    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    // An outer fold over lines 0..=5, a fold nested inside it, and a
    // sibling fold that must never be touched.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl", window, cx);
            state.apply_highlighter_fold_candidates(
                vec![
                    FoldRange::new(0, 5),
                    FoldRange::new(2, 4),
                    FoldRange::new(7, 10),
                ],
                cx,
            );
            state.display_map.set_folded(0, true);
            state.display_map.set_folded(2, true);
            state.display_map.set_folded(7, true);
        });
    });

    // The outer fold's own first and last line stay visible, so neither
    // position opens anything.
    for line in [0, 5] {
        cx.update(|_, cx| {
            input.update(cx, |state, cx| {
                assert!(!state.display_map.is_buffer_line_hidden(line));
                assert!(!state.unfold_at(Position::new(line as u32, 0), cx));
            });
            input.read_with(cx, |state, _| {
                assert!(state.display_map.is_folded_at(0));
                assert!(state.display_map.is_folded_at(2));
                assert!(state.display_map.is_folded_at(7));
            });
        });
    }

    // Line 3 is hidden by both the outer and the nested fold, so both
    // open; the sibling fold does not.
    cx.update(|_, cx| {
        input.update(cx, |state, cx| {
            assert!(state.unfold_at(Position::new(3, 0), cx));
        });
        input.read_with(cx, |state, _| {
            assert!(!state.display_map.is_buffer_line_hidden(3));
            assert!(!state.display_map.is_folded_at(0));
            assert!(!state.display_map.is_folded_at(2));
            assert!(state.display_map.is_folded_at(7));
            // The opened ranges are still candidates for refolding.
            assert!(state.display_map.is_fold_candidate(0));
            assert!(state.display_map.is_fold_candidate(2));
        });
    });

    // Nothing is hidden there any more, so a second call is a no-op.
    cx.update(|_, cx| {
        input.update(cx, |state, cx| {
            assert!(!state.unfold_at(Position::new(3, 0), cx));
        });
    });
}

#[gpui::test]
fn test_auto_close_parens(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "(", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "(|)");
    // Selection must be collapsed: typing next must insert, not replace.
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "x", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "(x|)");
}

#[gpui::test]
fn test_auto_close_skip_over_closer(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "(|)");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, ")", window, cx);
        });
    });
    // No duplicate closer, cursor moves past the existing one.
    assert_cursors(&mut cx, &view.input, "()|");
    // Selection must be collapsed, not covering blank space.
    view.input.read_with(&cx, |state, _| {
        assert!(state.active_selection().is_empty());
    });
}

#[gpui::test]
fn test_auto_close_no_pair_inside_word(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "don|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "'", window, cx);
        });
    });
    // Contraction: no auto-close.
    assert_cursors(&mut cx, &view.input, "don'|");
}

#[gpui::test]
fn test_auto_close_quote_after_cjk(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    // Unicode-safe previous-char lookup: must not panic on multi-byte prefix.
    // CJK counts as word-like, so no pairing — single quote inserted.
    setup_cursors(&mut cx, &view.input, "中|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "'", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "中'|");
}

#[gpui::test]
fn test_auto_close_closer_skips_at_string_end(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    // Cursor before existing closing quote: typing `"` skips past it.
    setup_cursors(&mut cx, &view.input, "\"hello|\"");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "\"", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "\"hello\"|");
    view.input.read_with(&cx, |state, _| {
        assert!(state.active_selection().is_empty());
    });
}

#[gpui::test]
fn test_enter_split_is_independent_of_auto_close(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "{|}");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.set_auto_close(false, window, cx);
            state.enter(
                &Enter {
                    secondary: false,
                    shift: false,
                },
                window,
                cx,
            );
        });
    });
    // Disabling automatic insertion does not disable structural indentation.
    assert_cursors(&mut cx, &view.input, "{\n  |\n}");
}

#[gpui::test]
fn test_auto_close_before_is_language_configurable(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|word");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "(", window, cx)
        });
    });
    assert_cursors(&mut cx, &view.input, "(|word");
    setup_cursors(&mut cx, &view.input, "|word");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            crate::input::set_language_config(
                state.language_name(),
                LanguageConfig::default().auto_close_before("w"),
                cx,
            );
            state.replace_text_in_range(None, "(", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "(|)word");
}

#[gpui::test]
fn test_pair_context_restrictions_are_per_pair(cx: &mut TestAppContext) {
    use crate::input::{AutoClosingPair, SyntaxContext};
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            set_test_syntax_provider(std::rc::Rc::new(CommentAllProvider), cx);
            crate::input::set_language_config(
                state.language_name(),
                LanguageConfig::default().auto_closing_pairs([
                    AutoClosingPair::new("(", ")").not_in([SyntaxContext::String]),
                    AutoClosingPair::new("[", "]").not_in([SyntaxContext::Comment]),
                ]),
                cx,
            );
            state.replace_text_in_range(None, "(", window, cx);
            state.replace_text_in_range(None, "[", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "([|)");
}

#[gpui::test]
fn test_auto_closed_pairs_fallback_and_explicit_disable(cx: &mut TestAppContext) {
    use crate::input::BracketPair;
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            let mut rules = LanguageConfig::default().brackets([BracketPair::new("«", "»")]);
            rules.auto_closing_pairs = None;
            crate::input::set_language_config(state.language_name(), rules.clone(), cx);
            state.replace_text_in_range(None, "«", window, cx);
            crate::input::set_language_config(
                state.language_name(),
                rules.auto_closing_pairs([]),
                cx,
            );
            state.replace_text_in_range(None, "«", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "««|»");
}

#[gpui::test]
fn test_multiple_generated_pairs_retain_their_identity(cx: &mut TestAppContext) {
    use crate::input::{AutoClosingPair, SyntaxContext};
    struct CommentScope;
    impl crate::input::SyntaxContextProvider for CommentScope {
        fn context_at(&self, text: &ropey::Rope, offset: usize) -> SyntaxContext {
            if text
                .to_string()
                .find("*/")
                .is_some_and(|end| offset < end + 2)
            {
                SyntaxContext::Comment
            } else {
                SyntaxContext::Code
            }
        }
    }
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            set_test_syntax_provider(std::rc::Rc::new(CommentScope), cx);
            crate::input::set_language_config(
                state.language_name(),
                LanguageConfig::default().auto_closing_pairs([
                    AutoClosingPair::new("/*", "*/").not_in([SyntaxContext::Comment]),
                    AutoClosingPair::new("(", ")").not_in([SyntaxContext::Comment]),
                ]),
                cx,
            );
            state.replace_text_in_range(None, "/", window, cx);
            state.replace_text_in_range(None, "*", window, cx);
            state.set_selected_range(4..4, cx);
            state.replace_text_in_range(None, "(", window, cx);
            state.set_selected_range(2..2, cx);
            state.replace_text_in_range(None, "*", window, cx);
            state.replace_text_in_range(None, "/", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "/**/|()");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.set_selected_range(2..2, cx);
            state.backspace(&Backspace, window, cx);
            state.undo(&Undo, window, cx);
            state.redo(&Redo, window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "|()");
}
