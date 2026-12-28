use super::*;

#[gpui::test]
fn test_cursor_moves_and_deletes_whole_graphemes(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    let graphemes = ["a", "\u{267B}\u{FE0F}", "👍🏽", "👨‍👩‍👧", "🇸🇪", "e\u{301}", "b"];
    let text = graphemes.concat();
    let ends: Vec<usize> = graphemes
        .iter()
        .scan(0, |end, g| {
            *end += g.len();
            Some(*end)
        })
        .collect();

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value(text.clone(), window, cx);
            state.set_selected_range(0..0, cx);
            for &end in &ends {
                state.right(&MoveRight, window, cx);
                assert_eq!(state.cursor(), end);
            }
            for &end in ends.iter().rev().skip(1).chain([&0]) {
                state.left(&MoveLeft, window, cx);
                assert_eq!(state.cursor(), end);
            }

            state.set_selected_range(ends[3]..ends[3], cx);
            state.backspace(&Backspace, window, cx);
            assert_eq!(
                state.value(),
                ["a", graphemes[1], graphemes[2]].concat() + &graphemes[4..].concat()
            );
            state.delete(&Delete, window, cx);
            assert_eq!(
                state.value(),
                ["a", graphemes[1], graphemes[2]].concat() + &graphemes[5..].concat()
            );
        });
    });
}

#[gpui::test]
fn test_pair_redo_restores_interior_cursor(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "(", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "(|)");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.undo(&Undo, window, cx);
            state.redo(&Redo, window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "(|)");
}

#[gpui::test]
fn test_pair_enter_redo_restores_interior_cursor(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "{|}");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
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
    assert_cursors(&mut cx, &view.input, "{\n  |\n}");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.undo(&Undo, window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "{|}");
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.redo(&Redo, window, cx));
    });
    assert_cursors(&mut cx, &view.input, "{\n  |\n}");
}

#[gpui::test]
fn test_block_outdent_clamps_cursor_inside_indent(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "ab\n | cd");
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.outdent(true, window, cx));
    });
    assert_cursors(&mut cx, &view.input, "ab\n|cd");
}

#[gpui::test]
fn test_multi_cursor_insert_text(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "|hello |world|");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, ">>>", window, cx);
        });
    });
    assert_cursors(&mut cx, &input, ">>>|hello >>>|world>>>|");
}

#[gpui::test]
fn test_multi_cursor_delete_backward(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "|islands| cars|");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.backspace(&Backspace, window, cx);
        });
    });
    // The first cursor has nothing to delete. The others delete an `s`.
    assert_cursors(&mut cx, &input, "|island| car|");
}

#[gpui::test]
fn test_multi_cursor_delete_forward_merges(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "hello| |world");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.delete(&Delete, window, cx);
        });
    });
    // Adjacent deletions merge into a single cursor.
    assert_cursors(&mut cx, &input, "hello|orld");
}

#[gpui::test]
fn test_multi_cursor_multiline_insert_and_delete(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "|1\n|2\n|3");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "a", window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "a|1\na|2\na|3");

    // The whole multi-edit insert is a single undo transaction.
    input.read_with(&cx, |state, _| {
        assert_eq!(state.undo_manager.undo_count(), 1);
    });

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.backspace(&Backspace, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "|1\n|2\n|3");
}

#[gpui::test]
fn test_add_cursor_below_preserves_column(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "ab|cd\nabcd");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.add_cursor_below(&AddCursorBelow, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "ab|cd\nab|cd");
}

#[gpui::test]
fn test_add_cursor_at_rejects_duplicates(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "he|llo");
    cx.update(|_, cx| {
        input.update(cx, |state, cx| {
            // Duplicate of the existing cursor is rejected.
            state.add_cursor_at(2, cx);
            assert_eq!(state.selections.len(), 1);
            // A distinct offset adds a cursor.
            state.add_cursor_at(4, cx);
            assert_eq!(state.selections.len(), 2);
        });
    });
}

#[gpui::test]
fn test_multi_cursor_undo_redo_different_line_lengths(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "abc123|\nabc12345|\nabc1234567|");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "a", window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "abc123a|\nabc12345a|\nabc1234567a|");

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.undo(&Undo, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "abc123|\nabc12345|\nabc1234567|");

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.redo(&Redo, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "abc123a|\nabc12345a|\nabc1234567a|");
}

#[gpui::test]
fn test_multi_cursor_undo_multiple_inserts(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "|1\n|2\n|3");
    for ch in ['a', 'b', 'c'] {
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.replace_text_in_range(None, &ch.to_string(), window, cx);
            });
        });
    }
    assert_cursors(&mut cx, &input, "abc|1\nabc|2\nabc|3");

    // The repeated keystrokes form one typing gesture.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            assert_eq!(state.undo_manager.undo_count(), 1);
            state.undo(&Undo, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "|1\n|2\n|3");

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.redo(&Redo, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "abc|1\nabc|2\nabc|3");
}

#[gpui::test]
fn test_multi_cursor_backspace_run_is_one_undo(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "abc|1\nabc|2\nabc|3");
    for _ in 0..3 {
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.backspace(&Backspace, window, cx);
            });
        });
    }
    assert_cursors(&mut cx, &input, "|1\n|2\n|3");

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            assert_eq!(state.undo_manager.undo_count(), 1);
            state.undo(&Undo, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "abc|1\nabc|2\nabc|3");
}

#[gpui::test]
fn test_adding_a_cursor_splits_the_typing_gesture(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "|1\n2\n3");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "a", window, cx);
            state.add_cursor_below(&AddCursorBelow, window, cx);
            state.replace_text_in_range(None, "b", window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "ab|1\n2b|\n3");

    // The keystroke after the cursor was added is its own undo entry.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.undo(&Undo, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "a|1\n2|\n3");
}

#[gpui::test]
fn test_multi_cursor_indent_is_one_undo(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "|1\n|2\n|3");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.indent_inline(&IndentInline, window, cx);
            assert_eq!(state.undo_manager.undo_count(), 1);
            state.undo(&Undo, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "|1\n|2\n|3");
}

#[gpui::test]
fn test_multi_cursor_indent_then_outdent_roundtrips(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    // Cursors at line starts.
    setup_cursors(&mut cx, &input, "|1\n|2\n|3");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.indent(false, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "  |1\n  |2\n  |3");

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.outdent(false, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "|1\n|2\n|3");
}

#[gpui::test]
fn test_readonly_multi_cursor_commands_leave_state_unchanged(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "a|b\nc|d");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            let before: Vec<_> = state.selections.iter().copied().collect();
            state.set_readonly(true, cx);
            state.backspace(&Backspace, window, cx);
            state.indent_inline(&IndentInline, window, cx);

            assert_eq!(state.value(), "ab\ncd\n");
            assert_eq!(state.selections.iter().copied().collect::<Vec<_>>(), before);
        });
    });
}

#[gpui::test]
fn test_multi_cursor_edit_preserves_the_active_cursor(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "x|\n|y");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            let mut selections: Vec<_> = state.selections.iter().copied().collect();
            selections.swap(0, 1);
            state.selections.replace_all(selections);
            let active_id = state.active_selection().id;
            state.replace_text_in_range(None, "!", window, cx);
            assert_eq!(state.active_selection().id, active_id);
        });
    });
}

#[gpui::test]
fn test_multi_cursor_word_movement(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(
        &mut cx,
        &input,
        "on|e two three\none t|wo three\non|e two three",
    );

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.move_to_next_word(&MoveToNextWord, window, cx);
        });
    });
    assert_cursors(
        &mut cx,
        &input,
        "one| two three\none two| three\none| two three",
    );

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.move_to_previous_word(&MoveToPreviousWord, window, cx);
        });
    });
    assert_cursors(
        &mut cx,
        &input,
        "|one two three\none |two three\n|one two three",
    );

    // Move to end/start of document collapses to a single cursor.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.move_to_end(&MoveToEnd, window, cx);
        });
    });
    input.read_with(&cx, |state, _| {
        let cursors: Vec<usize> = state.selections.iter().map(|s| s.cursor_offset()).collect();
        assert_eq!(cursors, vec![state.text.len()]);
    });

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.move_to_start(&MoveToStart, window, cx);
        });
    });
    input.read_with(&cx, |state, _| {
        let cursors: Vec<usize> = state.selections.iter().map(|s| s.cursor_offset()).collect();
        assert_eq!(cursors, vec![0]);
    });
}

#[gpui::test]
fn test_multi_cursor_escape_collapses(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "|a\n|b\n|c");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.escape(&Escape, window, cx);
        });
    });
    input.read_with(&cx, |state, _| {
        assert_eq!(state.selections.len(), 1);
    });
}

#[gpui::test]
fn test_multi_cursor_paste_distributes_lines(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "|1\n|2\n|3");
    cx.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("x\ny\nz".to_string()));
    });
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.paste(&Paste, window, cx);
        });
    });
    // One clipboard line per cursor.
    assert_cursors(&mut cx, &input, "x|1\ny|2\nz|3");
}
