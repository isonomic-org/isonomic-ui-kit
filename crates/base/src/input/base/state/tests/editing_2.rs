use super::*;

#[gpui::test]
fn test_undo_manager_atomic_paste_isolated_from_typing(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("P".to_string()));
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "a", window, cx);
            state.paste(&Paste, window, cx);
            state.replace_text_in_range(None, "b", window, cx);
            assert_eq!(state.value(), "aPb");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "aP");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "a");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_undo_manager_programmatic_insert_is_atomic(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "a", window, cx);
            state.insert("P", window, cx);
            state.replace_text_in_range(None, "b", window, cx);
            assert_eq!(state.value(), "aPb");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "aP");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "a");
        });
    });
}

#[gpui::test]
fn test_undo_manager_enter_is_atomic(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "a", window, cx);
            state.enter(
                &Enter {
                    secondary: false,
                    shift: false,
                },
                window,
                cx,
            );
            state.replace_text_in_range(None, "b", window, cx);

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "a\n");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "a");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_textarea_secondary_enter_does_not_insert_newline(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "hello", window, cx);
            state.set_selection(0, 0);
            state.enter(
                &Enter {
                    secondary: true,
                    shift: false,
                },
                window,
                cx,
            );
            assert_eq!(state.value(), "hello");
        });
    });
}

#[gpui::test]
fn test_undo_manager_single_line_return_commits_the_typing_session(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            for part in ["a", "b", "c"] {
                state.replace_text_in_range(None, part, window, cx);
            }
            state.enter(
                &Enter {
                    secondary: false,
                    shift: false,
                },
                window,
                cx,
            );
            for part in ["d", "e", "f"] {
                state.replace_text_in_range(None, part, window, cx);
            }
            assert_eq!(state.value(), "abcdef");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "abc");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_undo_manager_submit_on_enter_commits_the_textarea_session(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state.submit_on_enter(true));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "before submit", window, cx);
            state.enter(
                &Enter {
                    secondary: false,
                    shift: false,
                },
                window,
                cx,
            );
            state.replace_text_in_range(None, " after submit", window, cx);
            assert_eq!(state.value(), "before submit after submit");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "before submit");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_undo_manager_coalesces_long_unicode_typing_without_a_timer(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;
    let parts = [
        "The ",
        "quick ",
        "brown fox, ",
        "你好，世界 ",
        "🦀 jumps over 13 lazy dogs.",
    ];
    let expected = parts.concat();

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            for part in parts {
                state.replace_text_in_range(None, part, window, cx);
            }
            assert_eq!(state.value(), expected);

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), expected);
        });
    });
}

#[gpui::test]
fn test_undo_manager_long_multiline_sequence_has_structural_boundaries(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;
    let enter = Enter {
        secondary: false,
        shift: false,
    };

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            for (index, line) in [
                "first line with punctuation!",
                "第二行包含 Unicode 🦀",
                "third line has several words",
            ]
            .into_iter()
            .enumerate()
            {
                for chunk in line.split_inclusive(' ') {
                    state.replace_text_in_range(None, chunk, window, cx);
                }
                if index < 2 {
                    state.enter(&enter, window, cx);
                }
            }

            assert_eq!(
                state.value(),
                "first line with punctuation!\n第二行包含 Unicode 🦀\nthird line has several words"
            );
            state.undo(&Undo, window, cx);
            assert_eq!(
                state.value(),
                "first line with punctuation!\n第二行包含 Unicode 🦀\n"
            );
            state.undo(&Undo, window, cx);
            assert_eq!(
                state.value(),
                "first line with punctuation!\n第二行包含 Unicode 🦀"
            );
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "first line with punctuation!\n");
        });
    });
}

#[gpui::test]
fn test_masked_input_keeps_its_value_out_of_the_clipboard(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("hunter2", window, cx);
            state.set_masked(true, window, cx);
            state.select_all(window, cx);
            cx.write_to_clipboard(ClipboardItem::new_string("sentinel".into()));

            state.copy(&Copy, window, cx);
            assert_eq!(
                cx.read_from_clipboard().and_then(|item| item.text()),
                Some("sentinel".to_string())
            );

            // Cut neither copies nor deletes.
            state.cut(&Cut, window, cx);
            assert_eq!(state.value(), "hunter2");
            assert_eq!(
                cx.read_from_clipboard().and_then(|item| item.text()),
                Some("sentinel".to_string())
            );

            // Revealing the value restores both.
            state.set_masked(false, window, cx);
            state.copy(&Copy, window, cx);
            assert_eq!(
                cx.read_from_clipboard().and_then(|item| item.text()),
                Some("hunter2".to_string())
            );
        });
    });
}

#[gpui::test]
fn test_masked_input_collapses_word_boundaries(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("aaa bbb ccc", window, cx);
            state.set_masked(true, window, cx);
            state.set_selected_range(7..7, cx);

            // The mask hides word boundaries, so a word delete takes
            // everything before the caret and leaves the rest.
            state.delete_previous_word(&DeleteToPreviousWordStart, window, cx);
            assert_eq!(state.value(), " ccc");
            assert_eq!(state.selected_range(), 0..0);

            state.delete_next_word(&DeleteToNextWordEnd, window, cx);
            assert_eq!(state.value(), "");

            // A double click takes the whole value, not one word.
            state.set_value("aaa bbb ccc", window, cx);
            state.select_word(9, window, cx);
            assert_eq!(state.selected_range(), 0..11);

            // Unmasked, the same delete only takes one word.
            state.set_masked(false, window, cx);
            state.set_value("aaa bbb ccc", window, cx);
            state.set_selected_range(11..11, cx);
            state.delete_previous_word(&DeleteToPreviousWordStart, window, cx);
            assert_eq!(state.value(), "aaa bbb ");

            state.set_value("aaa bbb ccc", window, cx);
            state.select_word(9, window, cx);
            assert_eq!(state.selected_range(), 8..11);
        });
    });
}

#[gpui::test]
fn test_masked_input_disables_the_copy_context_menu_items(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("hunter2", window, cx);
            state.select_all(window, cx);
            assert!(state.context_menu_capabilities().is_copyable());

            state.set_masked(true, window, cx);
            let capabilities = state.context_menu_capabilities();
            assert!(capabilities.is_masked());
            assert!(capabilities.has_selection());
            assert!(!capabilities.is_copyable());
        });
    });
}

#[gpui::test]
fn test_undo_manager_word_and_line_deletes_do_not_coalesce(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("one two three\nfour five", window, cx);
            state.set_selected_range(13..13, cx);
            state.delete_previous_word(&DeleteToPreviousWordStart, window, cx);
            assert_eq!(state.value(), "one two \nfour five");
            state.delete_to_end_of_line(&DeleteToEndOfLine, window, cx);
            assert_eq!(state.value(), "one two four five");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "one two \nfour five");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "one two three\nfour five");
        });
    });
}

#[gpui::test]
fn test_undo_manager_composition_isolated_from_long_typing(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "prefix ", window, cx);
            state.replace_and_mark_text_in_range(None, "n", None, window, cx);
            state.replace_and_mark_text_in_range(None, "ni", None, window, cx);
            state.replace_and_mark_text_in_range(None, "你", None, window, cx);
            state.unmark_text(window, cx);
            state.replace_text_in_range(None, " suffix", window, cx);
            assert_eq!(state.value(), "prefix 你 suffix");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "prefix 你");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "prefix ");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_number_input_leading_dot_editable(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| {
        state.mask_pattern(MaskPattern::Number {
            separator: None,
            fraction: None,
        })
    });
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "1.2", window, cx);

            // Delete the integer part "1": the value keeps the leading dot
            // (".2"), not completed to "0.2", so the digits before the dot
            // stay editable.
            let range = state.range_to_utf16(&(0..1));
            state.replace_text_in_range(Some(range), "", window, cx);
            assert_eq!(state.value(), ".2");
            let cursor: Range<usize> = state.selected_range();
            assert_eq!(cursor, 0..0);

            // The user can type a new integer part.
            state.replace_text_in_range(Some(0..0), "3", window, cx);
            assert_eq!(state.value(), "3.2");
        });
    });
}

#[gpui::test]
fn test_number_input_escape_invalid_text(cx: &mut TestAppContext) {
    // A pre-existing invalid text (e.g. a `default_value` that does not
    // conform) must not trap the user, the edit is allowed to fix it.
    let input_view = InputView::build(cx, |state| {
        state
            .mask_pattern(MaskPattern::Number {
                separator: None,
                fraction: None,
            })
            .default_value("1,234")
    });
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            // Delete the last char, the pending text "1,23" is still
            // invalid, but the edit is allowed since the old text was
            // already invalid.
            let range = state.range_to_utf16(&(4..5));
            state.replace_text_in_range(Some(range), "", window, cx);
            assert_eq!(state.value(), "1,23");

            // Once the text becomes valid, the validation works as usual.
            let range = state.range_to_utf16(&(1..2));
            state.replace_text_in_range(Some(range), "", window, cx);
            assert_eq!(state.value(), "123");
            state.replace_text_in_range(None, "a", window, cx);
            assert_eq!(state.value(), "123");
        });
    });
}
