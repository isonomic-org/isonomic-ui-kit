use super::*;

#[gpui::test]
fn test_add_selection_merges_overlaps_before_copy_and_cut(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            // Cover partial overlaps, a containing range, and a bridge
            // between two previously disjoint selections.
            for additions in [vec![2..5], vec![0..5], vec![4..5, 2..4]] {
                state.set_value("abcdef", window, cx);
                state.set_selected_range(0..3, cx);
                let active_id = state.active_selection().id;
                for range in additions {
                    state.add_selection(range, cx);
                }
                assert_eq!(state.active_selection().id, active_id);
                assert_eq!(state.selected_range(), 0..5);
                assert_eq!(state.selections.len(), 1);
                state.copy(&Copy, window, cx);
                assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "abcde");
                state.cut(&Cut, window, cx);
                assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "abcde");
                assert_eq!(state.value(), "f");
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "abcdef");
                assert_eq!(state.selected_range(), 0..5);
            }
        });
    });
}

#[gpui::test]
fn test_add_selection_clears_inline_completion(cx: &mut TestAppContext) {
    use crate::input::CompletionProvider;
    use gpui::Task;
    use lsp_types::{
        CompletionContext, CompletionResponse, InlineCompletionContext, InlineCompletionItem,
        InlineCompletionResponse,
    };
    use std::time::Duration;

    struct Provider(Rc<Cell<usize>>);

    impl CompletionProvider for Provider {
        fn is_completion_trigger(&self, _: usize, _: &str, _: &mut App) -> bool {
            false
        }

        fn completions(
            &self,
            _: &Rope,
            _: usize,
            _: CompletionContext,
            _: &mut Window,
            _: &mut App,
        ) -> Task<anyhow::Result<CompletionResponse>> {
            Task::ready(Ok(CompletionResponse::Array(vec![])))
        }

        fn inline_completion(
            &self,
            _: &Rope,
            _: usize,
            _: InlineCompletionContext,
            _: &mut Window,
            _: &mut App,
        ) -> Task<anyhow::Result<InlineCompletionResponse>> {
            self.0.set(self.0.get() + 1);
            Task::ready(Ok(InlineCompletionResponse::Array(vec![])))
        }
    }

    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let calls = Rc::new(Cell::new(0));
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.focus(window, cx);
            state.set_value("aa\naa", window, cx);
            state.set_selected_range(2..2, cx);
            state.extras.inline_completion.item = Some(InlineCompletionItem {
                insert_text: "suggestion".into(),
                filter_text: None,
                range: None,
                command: None,
                insert_text_format: None,
            });
            state.add_selection(5..5, cx);
            assert!(!state.has_inline_completion());
            state.indent_inline(&IndentInline, window, cx);
            assert_eq!(state.value(), "aa  \naa  ");
            assert_eq!(state.selections.len(), 2);

            // The active cursor stays put, so only canceling the task
            // prevents this pending request from fetching a suggestion.
            state.set_value("aa\naa", window, cx);
            state.set_selected_range(2..2, cx);
            state.extras.lsp.completion_provider = Some(Rc::new(Provider(calls.clone())));
            state.schedule_inline_completion(window, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.input
            .update(cx, |state, cx| state.add_selection(5..5, cx));
    });
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(calls.get(), 0);
    view.input.read_with(&cx, |state, _| {
        assert!(!state.has_inline_completion());
        assert_eq!(state.selections.len(), 2);
        assert_eq!(state.value(), "aa\naa");
    });
}

#[gpui::test]
fn test_column_selection_stays_on_unicode_boundaries(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "ab\n你好\ncd");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.build_columnar_selection(ColumnarPoint::new(1, 0), ColumnarPoint::new(11, 0), cx);
            let text = state.value();
            for sel in state.selections.iter() {
                assert!(text.is_char_boundary(sel.start));
                assert!(text.is_char_boundary(sel.end));
            }
            state.replace_text_in_range(None, "X", window, cx);
        });
    });
}

#[gpui::test]
fn test_ime_restores_original_selection(cx: &mut TestAppContext) {
    let view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.set_value("abc", window, cx);
            state.set_selected_range(1..2, cx);
            state.replace_and_mark_text_in_range(None, "ni", None, window, cx);
            state.replace_text_in_range(None, "你", window, cx);
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "abc");
            assert_eq!(state.selected_range(), 1..2);
            state.redo(&Redo, window, cx);
            assert_eq!(state.selected_range(), 4..4);
        });
    });
}

#[gpui::test]
fn test_noop_does_not_change_redo_selection(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.set_value("abc", window, cx);
            state.set_selected_range(1..1, cx);
            state.replace_text_in_range(None, "X", window, cx);
            state.set_selected_range(0..0, cx);
            state.replace_text_in_range(None, "", window, cx);
            state.undo(&Undo, window, cx);
            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "aXbc");
            assert_eq!(state.selected_range(), 2..2);
        });
    });
}

#[gpui::test]
fn test_multi_cursor_undo_redo_restores_selections(cx: &mut TestAppContext) {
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

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.undo(&Undo, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "|1\n|2\n|3");

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.redo(&Redo, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "a|1\na|2\na|3");
}

#[gpui::test]
fn test_block_indent_outdent_with_selection(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("line1\nline2\nline3", window, cx);
            let id = state.selections.generate_id();
            state
                .selections
                .replace_all(vec![CursorSelection::new(id, 0, 17)]);
            cx.notify();
        });
    });

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.indent(true, window, cx);
        });
    });
    input.read_with(&cx, |state, _| {
        assert_eq!(state.text.to_string(), "  line1\n  line2\n  line3");
    });

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.outdent(true, window, cx);
        });
    });
    input.read_with(&cx, |state, _| {
        assert_eq!(state.text.to_string(), "line1\nline2\nline3");
    });
}

#[gpui::test]
fn test_multi_cursor_selection_commands(cx: &mut TestAppContext) {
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
            state.select_to_start_of_line(&SelectToStartOfLine, window, cx);
        });
    });
    assert_cursors(
        &mut cx,
        &input,
        "|one two three\n|one two three\n|one two three",
    );

    // Select to document start collapses to the active cursor only.
    setup_cursors(
        &mut cx,
        &input,
        "on|e two three\none t|wo three\non|e two three",
    );
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.select_to_start(&SelectToStart, window, cx);
        });
    });
    input.read_with(&cx, |state, _| {
        let cursors: Vec<usize> = state.selections.iter().map(|s| s.cursor_offset()).collect();
        assert_eq!(cursors, vec![0]);
    });
}

#[gpui::test]
fn test_multi_cursor_replace_selection(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "|a\n|b\n|c");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.select_right(&SelectRight, window, cx);
        });
    });
    input.read_with(&cx, |state, _| {
        let ranges: Vec<_> = state.selections.iter().map(|s| (s.start, s.end)).collect();
        assert_eq!(ranges, vec![(0, 1), (2, 3), (4, 5)]);
    });

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "x", window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "x|\nx|\nx|");
}

#[gpui::test]
fn test_build_columnar_selection(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "abcd\nabcd\nabcd");
    cx.update(|_, cx| {
        input.update(cx, |state, cx| {
            // From row 0 col 1 to row 2 col 3.
            state.build_columnar_selection(ColumnarPoint::new(1, 0), ColumnarPoint::new(13, 0), cx);
            let ranges: Vec<_> = state.selections.iter().map(|s| (s.start, s.end)).collect();
            assert_eq!(ranges, vec![(1, 3), (6, 8), (11, 13)]);
        });
    });
}

#[gpui::test]
fn test_columnar_selection_keeps_width_over_short_rows(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "abcdef\nab\nabcdef");
    cx.update(|_, cx| {
        input.update(cx, |state, cx| {
            // Ends on the short row, 3 columns past its end: the block still spans
            // columns 1..5, and only that row is clipped to what it has.
            state.build_columnar_selection(ColumnarPoint::new(1, 0), ColumnarPoint::new(9, 3), cx);
            let ranges: Vec<_> = state.selections.iter().map(|s| (s.start, s.end)).collect();
            assert_eq!(ranges, vec![(1, 5), (8, 9)]);
        });
    });
}

#[gpui::test]
fn test_paste_without_text_leaves_the_selection_alone(cx: &mut TestAppContext) {
    use gpui::{ClipboardEntry, Image, ImageFormat};

    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("hello world", window, cx);
            state.select_all(window, cx);
            cx.write_to_clipboard(ClipboardItem {
                entries: vec![ClipboardEntry::Image(Image::from_bytes(
                    ImageFormat::Png,
                    vec![0x89, b'P', b'N', b'G'],
                ))],
            });

            // An image-only clipboard must not replace the selection
            // with nothing.
            state.paste(&Paste, window, cx);
            assert_eq!(state.value(), "hello world");
            assert_eq!(state.selected_range(), 0..11);
        });
    });
}

#[gpui::test]
fn test_paste_target_tracks_edits_and_selections(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    setup_cursors(&mut cx, &input, "ab|c");
    let target = input.read_with(&cx, |state, _| state.paste_target());
    // Nothing happened: a paste asked for then still applies.
    assert_eq!(
        input.read_with(&cx, |state, _| state.paste_target()),
        target
    );

    // Moving the caret changes where the paste would go.
    cx.update(|_, cx| {
        input.update(cx, |state, cx| {
            let id = state.selections.generate_id();
            state
                .selections
                .replace_all(vec![CursorSelection::new(id, 1, 1)]);
            cx.notify();
        });
    });
    let moved = input.read_with(&cx, |state, _| state.paste_target());
    assert_ne!(moved, target);

    // Editing the text changes it too, even with the caret put back.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range_silent(None, "x", window, cx);
            let id = state.selections.generate_id();
            state
                .selections
                .replace_all(vec![CursorSelection::new(id, 1, 1)]);
        });
    });
    assert_ne!(input.read_with(&cx, |state, _| state.paste_target()), moved);
}
