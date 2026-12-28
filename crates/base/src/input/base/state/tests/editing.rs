use super::*;

#[gpui::test]
fn accessibility_set_value_preserves_exact_editor_text(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (editor, cx) = cx
        .add_window_view(|window, cx| crate::input::EditorState::new(window, cx).language("rust"));
    let action = gpui::accesskit::ActionData::Value("(".into());
    cx.update(|window, cx| {
        editor.update(cx, |editor, cx| {
            editor.handle_accessibility_set_value(Some(&action), window, cx)
        });
    });
    assert_eq!(editor.read_with(cx, |editor, _| editor.value()), "(");
}

#[gpui::test]
fn text_input_configuration_follows_the_input(cx: &mut TestAppContext) {
    use crate::input::{InputState, TextareaState};

    cx.update(crate::init);
    let mut states = None;
    cx.open_window(size(px(400.), px(100.)), |window, cx| {
        states = Some((
            cx.new(|cx| InputState::new(window, cx)),
            cx.new(|cx| InputState::new(window, cx).masked(true)),
            cx.new(|cx| TextareaState::new(window, cx)),
            cx.new(|cx| {
                InputState::new(window, cx)
                    .input_action(TextInputAction::Search)
                    .autocorrect(true)
                    .autocapitalize(Autocapitalize::Words)
            }),
        ));
        gpui::EmptyView
    });
    let (plain, masked, textarea, search) = states.unwrap();

    cx.read(|cx| {
        assert_eq!(
            plain.read(cx).text_input_configuration(),
            TextInputConfiguration {
                input_action: TextInputAction::Done,
                ..Default::default()
            }
        );
        assert_eq!(
            masked.read(cx).text_input_configuration(),
            TextInputConfiguration {
                input_action: TextInputAction::Done,
                ..Default::default()
            }
        );
        assert_eq!(
            textarea.read(cx).text_input_configuration(),
            TextInputConfiguration {
                input_action: TextInputAction::Enter,
                ..Default::default()
            }
        );
        let search = search.read(cx).text_input_configuration();
        assert_eq!(search.input_action, TextInputAction::Search);
        assert_eq!(search.autocapitalize, Autocapitalize::Words);
        assert!(search.autocorrect);
        assert!(search.suggestions);
    });
}

#[gpui::test]
fn test_set_tokens_undo_redo_replays_edits_inside_and_before_a_token(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InputContent};
    let view = InputView::build_textarea(cx, |state| state.default_value("a **** c"));
    let bold = |text: &str, range: Range<usize>| {
        InputContent::new(text.to_string())
            .with_token(range, InlineToken::new("bold", "**b**"))
            .unwrap()
    };
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_selected_range(4..4, cx);
                state.insert("b", window, cx);
                state.set_selected_range(9..9, cx);
                state.set_tokens(bold("a **b** c", 2..7), cx).unwrap();

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "a **** c");
                assert!(state.tokens().is_empty());
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "a **b** c");
                assert!(state.tokens().is_empty());
                assert_eq!(state.selected_range(), 5..5);

                state.set_selected_range(0..0, cx);
                state.insert("z", window, cx);
                state.set_selected_range(10..10, cx);
                state.set_tokens(bold("za **b** c", 3..8), cx).unwrap();

                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "a **b** c");
                let ranges: Vec<_> = state.tokens().iter().map(|s| s.range()).collect();
                assert_eq!(ranges, vec![2..7]);
                state.redo(&Redo, window, cx);
                assert_eq!(state.value(), "za **b** c");
                let ranges: Vec<_> = state.tokens().iter().map(|s| s.range()).collect();
                assert_eq!(ranges, vec![3..8]);
            });
        })
        .unwrap();
}

#[gpui::test]
fn test_inline_token_edit_history_and_validation(cx: &mut TestAppContext) {
    let view = InputView::build(cx, |state| state.default_value("问 @alice!"));
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                let token = crate::input::InlineToken::new("alice-1", "@alice").with_label("Alice");
                state
                    .replace_range_with_token(4..10, token.clone(), window, cx)
                    .unwrap();
                assert_eq!(state.value().as_ref(), "问 @alice!");
                assert_eq!(state.tokens()[0].range(), 4..10);
                assert_eq!(state.next_end_of_word_at(4), 10);
                assert_eq!(state.previous_start_of_word_at(10), 4);
                state.undo(&Undo, window, cx);
                assert!(
                    state.tokens().is_empty(),
                    "identity-only association is undoable"
                );
                assert_eq!(state.value().as_ref(), "问 @alice!");
                state.redo(&Redo, window, cx);
                assert_eq!(state.tokens()[0].token(), &token);
                state.set_selected_range(6..7, cx);
                assert_eq!(state.selected_range(), 4..10);
                state.replace("", window, cx);
                assert_eq!(state.value().as_ref(), "问 !");
                assert!(state.tokens().is_empty());
                state.undo(&Undo, window, cx);
                assert_eq!(state.tokens()[0].token(), &token);
                state.set_selected_range(0..0, cx);
                state.replace("🙂", window, cx);
                assert_eq!(state.tokens()[0].range(), 8..14);
                state.undo(&Undo, window, cx);
                assert_eq!(state.tokens()[0].range(), 4..10);
                let before = state.content();
                state
                    .replace_range_with_token(0..0, token.clone(), window, cx)
                    .expect("the same reference may occur twice");
                assert_eq!(state.value().as_ref(), "@alice问 @alice!");
                assert_eq!(state.tokens().len(), 2);
                assert_eq!(state.tokens()[1].token(), &token);
                state.undo(&Undo, window, cx);
                assert_eq!(state.content(), before);
                state.set_value(before.text().clone(), window, cx);
                assert!(state.tokens().is_empty());
                assert!(!state.undo_manager.has_undos());
            });
        })
        .unwrap();
}

#[gpui::test]
fn context_menu_handler_can_read_its_input(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};
    cx.update(crate::init);
    let input_view = InputView::new(cx);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;
    let cursor = Rc::new(Cell::new(None));

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("hello", window, cx);
            let weak = cx.weak_entity();
            let cursor = cursor.clone();
            state.on_context_menu(Rc::new(move |_, _, _, _, cx| {
                cursor.set(weak.upgrade().map(|input| input.read(cx).cursor()));
            }));
            state.handle_right_click_menu(point(px(0.), px(0.)), 2, window, cx);
        })
    });
    assert_eq!(cursor.get(), Some(2));
}

#[gpui::test]
fn test_readonly_rejects_user_edits_only(cx: &mut TestAppContext) {
    let input_view = InputView::new(cx);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("hello", window, cx);
            state.set_readonly(true, cx);
        });
    });

    cx.update(|_, cx| {
        input.read_with(cx, |state, _| {
            assert!(!state.is_editable());
            assert!(!state.is_replaceable());
        });
    });

    // Typing (and IME) goes through the input handler, it must be rejected.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, " world", window, cx);
            state.replace_and_mark_text_in_range(None, "あ", None, window, cx);
        });
    });
    cx.update(|_, cx| {
        input.read_with(cx, |state, _| assert_eq!(state.value(), "hello"));
    });

    // The programmatic APIs are not limited by the readonly mode.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.insert(" world", window, cx);
            state.set_value("changed", window, cx);
        });
    });
    cx.update(|_, cx| {
        input.read_with(cx, |state, _| assert_eq!(state.value(), "changed"));
    });

    // And the user can edit again after leaving the readonly mode.
    // The caret is at the start, because `set_value` has reset the selection.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_readonly(false, cx);
            state.replace_text_in_range(None, "!", window, cx);
        });
    });
    cx.update(|_, cx| {
        input.read_with(cx, |state, _| {
            assert!(state.is_editable());
            assert_eq!(state.value(), "!changed");
        });
    });
}

/// A closed search skips rescanning on edits, so every path that reads
/// the matches again must see the edited text, not the text at close.
#[gpui::test]
fn test_closed_search_resyncs_matches_after_edits(cx: &mut TestAppContext) {
    let input_view = InputView::build_editor(cx, |state| state.searchable(false));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("foo bar foo", window, cx);
            state.set_search_query("foo", true, cx);
            state.close_search(cx);

            state.set_value("bar foo", window, cx);
            assert_eq!(state.next_search_match(cx), Some(4..7));

            state.set_value("foo foo foo", window, cx);
            state.set_search_query("foo", true, cx);
            assert_eq!(state.search_session().matcher.len(), 3);
        });
    });
}

#[gpui::test]
fn test_number_input_normalization(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| {
        state.mask_pattern(MaskPattern::Number {
            separator: None,
            fraction: None,
        })
    });
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    // Full-width digits and the ideographic full stop are normalized,
    // and the cursor is at the end (in normalized bytes, not the
    // original 12 bytes).
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "12。5", window, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        input.read_with(cx, |state, _| {
            assert_eq!(state.value(), "12.5");
            let cursor: Range<usize> = state.selected_range();
            assert_eq!(cursor, 4..4);
        });
    });

    // Non-numeric input is rejected.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "abc", window, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        input.read_with(cx, |state, _| {
            assert_eq!(state.value(), "12.5");
        });
    });

    // A bare leading dot is kept as-is (normalized from the ideographic
    // full stop), not completed to "0.", so it stays editable.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            let range = state.range_to_utf16(&(0..state.text.len()));
            state.replace_text_in_range(Some(range), "。", window, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        input.read_with(cx, |state, _| {
            assert_eq!(state.value(), ".");
            let cursor: Range<usize> = state.selected_range();
            assert_eq!(cursor, 1..1);
        });
    });
}

#[gpui::test]
fn test_number_input_normalization_with_separator(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| {
        state.mask_pattern(MaskPattern::Number {
            separator: Some(','),
            fraction: Some(2),
        })
    });
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "1234", window, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        input.read_with(cx, |state, _| {
            assert_eq!(state.value(), "1,234");
            assert_eq!(state.unmask_value(), "1234");
        });
    });
}

#[gpui::test]
fn test_number_input_undo_with_mask(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| {
        state.mask_pattern(MaskPattern::Number {
            separator: Some(','),
            fraction: None,
        })
    });
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    // When the mask changes the text (regrouping separators), a
    // whole-document change is recorded, so undo/redo can restore it.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "1234", window, cx);
            assert_eq!(state.value(), "1,234");
            state.replace_text_in_range(None, "5", window, cx);
            assert_eq!(state.value(), "12,345");

            // Each whole-document mask rewrite is an atomic undo step.
            // Before the whole-document history fix, undo produced a
            // corrupted value like "1,2344".
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "1,234");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "1,234");
            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "12,345");
        });
    });
}

#[gpui::test]
fn test_undo_manager_splits_backward_and_forward_delete(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("abcd", window, cx);
            state.set_selected_range(2..2, cx);
            state.backspace(&Backspace, window, cx);
            state.delete(&Delete, window, cx);
            assert_eq!(state.value(), "ad");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "acd");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "abcd");
        });
    });
}

#[gpui::test]
fn test_undo_manager_coalesces_directional_character_deletes(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("abcd", window, cx);
            state.backspace(&Backspace, window, cx);
            state.backspace(&Backspace, window, cx);
            assert_eq!(state.value(), "ab");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "abcd");
            assert_eq!(state.selected_range(), 4..4);

            state.set_value("abcd", window, cx);
            state.set_selected_range(1..1, cx);
            state.delete(&Delete, window, cx);
            state.delete(&Delete, window, cx);
            assert_eq!(state.value(), "ad");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "abcd");
            assert_eq!(state.selected_range(), 1..1);
        });
    });
}
