use super::*;

#[gpui::test]
fn test_multicursor_unicode_completion_uses_post_edit_start(cx: &mut TestAppContext) {
    use crate::input::{CompletionProvider, EditorState};
    use gpui::Task;
    use lsp_types::{CompletionContext, CompletionResponse};
    use std::cell::RefCell;

    #[derive(Default)]
    struct Provider {
        starts: RefCell<Vec<usize>>,
        queries: RefCell<Vec<(usize, String)>>,
    }

    impl CompletionProvider for Provider {
        fn is_completion_trigger(&self, offset: usize, _: &str, _: &mut App) -> bool {
            self.starts.borrow_mut().push(offset);
            true
        }

        fn completions(
            &self,
            _: &Rope,
            offset: usize,
            trigger: CompletionContext,
            _: &mut Window,
            _: &mut App,
        ) -> Task<anyhow::Result<CompletionResponse>> {
            self.queries
                .borrow_mut()
                .push((offset, trigger.trigger_character.unwrap()));
            Task::ready(Ok(CompletionResponse::Array(vec![])))
        }
    }

    cx.update(crate::init);
    let mut editor = None;
    let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
        editor = Some(cx.new(|cx| EditorState::new(window, cx).default_value("aa")));
        gpui::EmptyView
    });
    let editor = editor.unwrap();
    let provider = Rc::new(Provider::default());
    window
        .update(cx, |_, window, cx| {
            editor.update(cx, |state, cx| {
                state.extras.lsp.completion_provider = Some(provider.clone());
                state
                    .extras
                    .context_menu_content
                    .completion
                    .trigger_start_offset = Some(0);
                state.extras.context_menu_content.completion.query = "aa".into();
                state.set_cursor_to(1);
                state.add_cursor_at(0, cx);

                state.replace_text_in_range(None, "中", window, cx);

                assert_eq!(state.value(), "中a中a");
                assert_eq!(provider.starts.borrow().as_slice(), &[4]);
                assert_eq!(provider.queries.borrow().as_slice(), &[(7, "中".into())]);
            });
        })
        .unwrap();
}

#[gpui::test]
fn test_set_tokens_rejects_a_token_through_any_cursor(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenError, InputContent};
    let view = InputView::build_textarea(cx, |state| state.default_value("a **b** c"));
    view.window_handle
        .update(cx, |_, _, cx| {
            view.input.update(cx, |state, cx| {
                state.set_selected_range(9..9, cx);
                let id = state.selections.generate_id();
                state.selections.add(CursorSelection::new(id, 4, 4));
                let content = InputContent::new("a **b** c")
                    .with_token(2..7, InlineToken::new("bold", "**b**"))
                    .unwrap();
                assert_eq!(
                    state.set_tokens(content, cx),
                    Err(InlineTokenError::SplitsSelection)
                );
                assert!(state.tokens().is_empty());
            });
        })
        .unwrap();
}

#[gpui::test]
fn textarea_cursor_treats_crlf_as_one_newline(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let view = InputView::build_textarea(cx, |state| state);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            for original in ["\r\nlast", "\u{feff}first\r\nlast\n", "first\nlast\r\n"] {
                state.set_value(original, window, cx);
                let newline = original.find('\n').unwrap();
                let end = if original.as_bytes()[newline.saturating_sub(1)] == b'\r' {
                    newline - 1
                } else {
                    newline
                };
                state.end(&MoveEnd, window, cx);
                assert_eq!(state.cursor(), end);
                state.right(&MoveRight, window, cx);
                assert_eq!(state.cursor(), newline + 1);
                state.left(&MoveLeft, window, cx);
                assert_eq!(state.cursor(), end);
                state.select_to_end_of_line(&SelectToEndOfLine, window, cx);
                assert_eq!(state.selected_range(), end..end);
                state.move_to_end(&MoveToEnd, window, cx);
                assert_eq!(state.cursor(), original.len());
                state.move_to_start(&MoveToStart, window, cx);
                assert_eq!(state.cursor(), 0);
                assert_eq!(state.value().as_bytes(), original.as_bytes());
            }
            // A lone CR is an ordinary character; it must not skip its neighbour.
            state.set_value("a\rb", window, cx);
            state.right(&MoveRight, window, cx);
            assert_eq!(state.cursor(), 1);
            state.right(&MoveRight, window, cx);
            assert_eq!(state.cursor(), 2);
        })
    });
}

/// Regression test: editing at a caret that sits far outside the viewport
/// must reveal it in one frame. The cursor-follow in `layout_cursors` runs
/// only on the frame the selection changes, so its old one-line step left
/// the caret offscreen after typing at the end of a long paste.
#[gpui::test]
fn test_edit_reveals_far_offscreen_caret(cx: &mut TestAppContext) {
    let mut input = None;
    let window = cx.open_window(size(px(720.), px(400.)), |window, cx| {
        cx.set_global(Theme::default());
        super::super::super::init(cx);
        let state = cx.new(|cx| crate::input::TextareaState::new(window, cx).auto_grow(1, 6));
        input = Some(state.clone());
        TestRoot(state)
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let input = input.unwrap();

    let text: String = (1..=100)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(text, window, cx);
            let end = state.text.len();
            state.set_selection(end, end);
        });
    });
    cx.run_until_parked();

    // The user scrolled back to the top to read the pasted text.
    cx.update(|_, cx| {
        input.update(cx, |state, cx| {
            state.scroll_handle.set_offset(point(px(0.), px(0.)));
            cx.notify();
        });
    });
    cx.run_until_parked();

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "X", window, cx);
        });
    });
    cx.run_until_parked();

    cx.update(|_, cx| {
        input.read_with(cx, |state, _| {
            assert!(state.value().ends_with("line 100X"));
            let (caret, _) = state.cursor_layout().expect("caret painted");
            let viewport = state.input_bounds();
            let scroll_y = state.scroll_handle.offset().y;
            let top = caret.origin.y - viewport.origin.y + scroll_y;
            assert!(
                top >= px(0.) && top + caret.size.height <= viewport.size.height,
                "caret top {top:?} outside viewport height {:?} (scroll {scroll_y:?})",
                viewport.size.height,
            );
        });
    });
}

#[gpui::test]
fn test_undo_manager_cursor_movement_splits_typing(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "a", window, cx);
            state.replace_text_in_range(None, "b", window, cx);
            state.left(&MoveLeft, window, cx);
            state.replace_text_in_range(None, "x", window, cx);
            assert_eq!(state.value(), "axb");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "ab");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

/// After `set_value` on a single-line input the caret sits at the end (like
/// HTML `<input>`), yet the view is scrolled back to the start so a long
/// value shows its beginning instead of its tail.
#[gpui::test]
fn test_set_value_single_line_caret_at_end_view_at_start(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    // Long enough to overflow any reasonable single-line input width.
    let value = format!("https://example.com/v1/users?{}", "x=1&".repeat(120));
    let len = value.len();

    // Right after `set_value`, before the next paint consumes the deferred
    // offset: caret is at the end, and the view is forced back to the start.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(value.clone(), window, cx);

            assert_eq!(
                state.selected_range(),
                len..len,
                "single-line caret should be at the end after set_value"
            );
            assert_eq!(
                state.deferred_scroll_offset,
                Some(point(px(0.), px(0.))),
                "the view should be forced back to the start"
            );
        });
    });

    // After a paint, the steady-state view stays at the start (x == 0) even
    // though the caret is at the far end.
    cx.run_until_parked();
    cx.update(|_, cx| {
        input.read_with(cx, |state, _| {
            assert!(
                state.scroll_size.width > state.input_bounds.size.width,
                "value must overflow the input width or this test is vacuous"
            );
            assert_eq!(
                state.scroll_handle.offset().x,
                px(0.),
                "long value should display from its start, not its tail"
            );
        });
    });
}

/// Pasting past the right edge of a single-line input scrolls the caret
/// into view in the paint that lays the pasted text out.
#[gpui::test]
fn test_paste_reveals_caret_single_line(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;
    cx.run_until_parked();

    let value = format!("https://example.com/v1/users?{}", "x=1&".repeat(120));
    cx.update(|window, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(value.clone()));
        input.update(cx, |state, cx| state.paste(&Paste, window, cx));
    });
    cx.run_until_parked();

    cx.update(|_, cx| {
        input.read_with(cx, |state, _| {
            assert!(
                state.scroll_size.width > state.input_bounds.size.width,
                "value must overflow the input width or this test is vacuous"
            );
            let caret = state
                .last_layout
                .as_ref()
                .and_then(|layout| layout.cursor_bounds)
                .expect("a caret");
            assert!(
                caret.left() >= state.input_bounds.left()
                    && caret.right() <= state.input_bounds.right(),
                "the caret at {caret:?} should be inside {:?}",
                state.input_bounds
            );
        });
    });
}

#[gpui::test]
fn test_undo_manager_rewrite_after_cursor_movement_is_separate(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "c", window, cx);
            state.replace_text_in_range(None, "e", window, cx);
            state.left(&MoveLeft, window, cx);
            state.right(&MoveRight, window, cx);
            state.replace_text_in_range(Some(1..2), "é", window, cx);
            assert_eq!(state.value(), "cé");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "ce");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_undo_manager_forward_delete_restores_cursor(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("abc", window, cx);
            state.set_selected_range(1..1, cx);
            state.delete(&Delete, window, cx);

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "abc");
            assert_eq!(state.selected_range(), 1..1);
        });
    });
}

#[gpui::test]
fn test_cursor_round_trip_stops_typing_coalescing(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "a", window, cx);
            state.left(&MoveLeft, window, cx);
            state.right(&MoveRight, window, cx);
            state.replace_text_in_range(None, "b", window, cx);

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "a");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_undo_manager_masked_redo_restores_actual_cursor(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| {
        state.mask_pattern(MaskPattern::Number {
            separator: Some(','),
            fraction: None,
        })
    });
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("12345", window, cx);
            state.set_selected_range(2..2, cx);
            state.replace_text_in_range(None, "9", window, cx);
            let selection_after_edit = state.selected_range();
            assert_ne!(selection_after_edit.end, state.value().len());

            state.undo(&Undo, window, cx);
            state.redo(&Redo, window, cx);
            assert_eq!(state.selected_range(), selection_after_edit);
        });
    });
}

#[gpui::test]
fn test_word_delete_undo_restores_caret(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "hello|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.delete_previous_word(&DeleteToPreviousWordStart, window, cx);
            state.undo(&Undo, window, cx);
            assert_eq!(state.selected_range(), 5..5);
        });
    });
}

#[gpui::test]
fn test_merged_delete_undo_restores_all_carets(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "a|b|c");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.backspace(&Backspace, window, cx);
            state.undo(&Undo, window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "a|b|c");
}
