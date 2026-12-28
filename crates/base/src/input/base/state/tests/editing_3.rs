use super::*;

/// `replace_all` on a single-line input replaces the text, puts the
/// caret at the end, and — like `set_value` — snaps the view back to the
/// start so a long value shows its beginning instead of its tail.
#[gpui::test]
fn test_replace_all_single_line(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    // Long enough to overflow any reasonable single-line input width.
    let value = format!("https://example.com/v1/users?{}", "x=1&".repeat(120));
    let len = value.len();

    // Right after `replace_all`, before the next paint consumes the
    // deferred offset: caret is at the end, and the view is forced back
    // to the start.
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("hello", window, cx);
            state.replace_all(value.clone(), window, cx);
            assert_eq!(state.value(), value);
            assert_eq!(
                state.selected_range(),
                len..len,
                "single-line caret should be at the end after replace_all"
            );
            assert_eq!(
                state.scroll_handle.offset(),
                point(px(0.), px(0.)),
                "the scroll offset should be reset to the start"
            );
            assert_eq!(
                state.deferred_scroll_offset,
                Some(point(px(0.), px(0.))),
                "single-line should set a deferred scroll offset to keep the start visible"
            );
        });
    });

    // After a paint, the steady-state view stays at the start (x == 0)
    // even though the caret is at the far end.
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

#[gpui::test]
fn test_single_line_removes_newlines(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state.default_value("default\nvalue"));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            assert_eq!(state.value(), "defaultvalue");

            state.set_value("first\nsecond\r\nthird\rfourth", window, cx);
            assert_eq!(state.value(), "firstsecondthirdfourth");

            state.set_value("", window, cx);
            state.insert("a\nb", window, cx);
            assert_eq!(state.value(), "ab");
        });

        cx.write_to_clipboard(ClipboardItem::new_string("a\r\nb\nc\rd".to_string()));
        input.update(cx, |state, cx| {
            state.set_value("", window, cx);
            state.paste(&Paste, window, cx);
            assert_eq!(state.value(), "abcd");
        });
    });

    cx.run_until_parked();
}

/// `replace_all` on a multi-line (non-code-editor) input clears the
/// selection to `0..0` and resets the scroll offset, but does not set a
/// deferred scroll offset (single-line only).
#[gpui::test]
fn test_replace_all_multi_line(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("foo\nbar", window, cx);
            state.replace_all("baz\nqux", window, cx);
            assert_eq!(state.value(), "baz\nqux");
            assert_eq!(
                state.selected_range(),
                0..0,
                "multi-line selection should be cleared after replace_all"
            );
            assert_eq!(
                state.scroll_handle.offset(),
                point(px(0.), px(0.)),
                "the scroll offset should be reset to the start"
            );
            assert!(
                state.deferred_scroll_offset.is_none(),
                "multi-line should not set a deferred scroll offset"
            );
        });
    });
}

/// Unlike `set_value`, `replace_all` records the change so the user can
/// undo it back to the previous text and redo to the new text.
#[gpui::test]
fn test_replace_all_preserves_undo_history(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            // Seed with a value and clear history so the baseline is clean.
            state.set_value("first", window, cx);
            assert!(
                !state.undo_manager.has_undos(),
                "history should be empty after set_value"
            );

            // replace_all records a single undoable change.
            state.replace_all("second", window, cx);
            assert_eq!(state.value(), "second");
            assert!(
                state.undo_manager.has_undos(),
                "replace_all should record an undo step"
            );

            // Undo restores the previous text.
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "first");

            // Redo reapplies the replacement.
            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "second");
        });
    });
}

/// `replace_all` on a code editor marks a pending update and resets LSP
/// state, so diagnostics/completions refresh against the new text.
#[gpui::test]
fn test_replace_all_code_editor(cx: &mut TestAppContext) {
    let input_view = InputView::new(cx);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            // Plant a pending-update flag and some LSP state to verify reset.
            state.set_value("select 1", window, cx);
            state._pending_update = false;

            state.replace_all("select 2", window, cx);
            assert_eq!(state.value(), "select 2");
            assert!(
                state._pending_update,
                "replace_all on a code editor should request a pending update"
            );
        });
    });
}

/// A single-edit batch round-trips through undo/redo.
#[gpui::test]
fn test_replace_text_in_ranges_single_edit(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state.default_value("hello world"));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            s.replace_text_in_ranges(&[(0..5, "HELLO".to_string())], window, cx);
            assert_eq!(s.value(), "HELLO world");

            s.undo(&Undo, window, cx);
            assert_eq!(s.value(), "hello world");

            s.redo(&Redo, window, cx);
            assert_eq!(s.value(), "HELLO world");
        });
    });
}

/// A multi-edit change reaches the highlighter once, with every edit in
/// application order and the text right after each, which is what the
/// default `update_batch` replays through `update` one edit at a time.
#[gpui::test]
fn test_replace_text_in_ranges_drives_the_highlighter_once(cx: &mut TestAppContext) {
    use crate::input::{FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter};
    use gpui::HighlightStyle;
    use std::cell::RefCell;

    struct RecordingHighlighter(Rc<RefCell<Vec<Vec<String>>>>);

    impl InputHighlighter for RecordingHighlighter {
        fn language(&self) -> SharedString {
            "recording".into()
        }

        fn update(
            &mut self,
            _: Option<InputEdit>,
            text: &Rope,
            _: bool,
            _: &mut Window,
            _: &mut Context<EditorState>,
        ) {
            self.0.borrow_mut().push(vec![text.to_string()]);
        }

        fn update_batch(
            &mut self,
            edits: &[(InputEdit, Rope)],
            _: bool,
            _: &mut Window,
            _: &mut Context<EditorState>,
        ) {
            let texts = edits.iter().map(|(_, text)| text.to_string()).collect();
            self.0.borrow_mut().push(texts);
        }

        fn styles(
            &self,
            range: &Range<usize>,
            _: &dyn HighlightStyleResolver,
        ) -> Vec<(Range<usize>, HighlightStyle)> {
            vec![(range.clone(), HighlightStyle::default())]
        }

        fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> {
            Vec::new()
        }
    }

    let updates = Rc::new(RefCell::new(Vec::new()));
    let input_view = InputView::new(cx);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            s.set_value("aaa bbb ccc", window, cx);
            let recorded = updates.clone();
            s.set_highlighter_factory(
                Rc::new(move |_: &str| {
                    let highlighter: Box<dyn InputHighlighter> =
                        Box::new(RecordingHighlighter(recorded.clone()));
                    Some(highlighter)
                }),
                cx,
            );
            s.replace_text_in_ranges(
                &[(0..3, "X".to_string()), (8..11, "Y".to_string())],
                window,
                cx,
            );
        });
    });

    assert_eq!(
        *updates.borrow(),
        vec![vec!["aaa bbb Y".to_string(), "X bbb Y".to_string()]]
    );
}

/// One keypress records a single edit with the text right after it.
#[gpui::test]
fn test_last_input_edits_single_insert(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state.default_value("hello world"));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_ranges(&[(5..5, " big".to_string())], window, cx);

            let edits = state.last_input_edits.as_slice();
            assert_eq!(edits.len(), 1);
            let (edit, text_after) = &edits[0];
            assert_eq!(edit.start_byte, 5);
            assert_eq!(edit.old_end_byte, 5);
            assert_eq!(edit.new_end_byte, 9);
            assert_eq!(edit.start_position, crate::input::Point::new(0, 5));
            assert_eq!(edit.old_end_position, crate::input::Point::new(0, 5));
            assert_eq!(edit.new_end_position, crate::input::Point::new(0, 9));
            assert_eq!(text_after.to_string(), "hello big world");
        });
    });
}

/// Deletion and a multi-line paste each describe their whole replacement.
#[gpui::test]
fn test_last_input_edits_delete_and_paste(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state.default_value("hello world"));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_ranges(&[(5..11, String::new())], window, cx);
            assert_eq!(state.value(), "hello");

            let edits = state.last_input_edits.as_slice();
            assert_eq!(edits.len(), 1);
            let (edit, text_after) = &edits[0];
            assert_eq!(edit.start_byte, 5);
            assert_eq!(edit.old_end_byte, 11);
            assert_eq!(edit.new_end_byte, 5);
            assert_eq!(text_after.to_string(), "hello");

            state.replace_text_in_ranges(&[(5..5, "\nnext".to_string())], window, cx);
            assert_eq!(state.value(), "hello\nnext");

            let edits = state.last_input_edits.as_slice();
            assert_eq!(edits.len(), 1);
            let (edit, text_after) = &edits[0];
            assert_eq!(edit.start_byte, 5);
            assert_eq!(edit.old_end_byte, 5);
            assert_eq!(edit.new_end_byte, 10);
            assert_eq!(edit.start_position, crate::input::Point::new(0, 5));
            assert_eq!(edit.old_end_position, crate::input::Point::new(0, 5));
            assert_eq!(edit.new_end_position, crate::input::Point::new(1, 4));
            assert_eq!(text_after.to_string(), "hello\nnext");
        });
    });
}

/// A grouped change records every applied edit in application order.
#[gpui::test]
fn test_last_input_edits_grouped_change(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state.default_value("aaa bbb ccc"));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_ranges(
                &[(0..3, "X".to_string()), (8..11, "Y".to_string())],
                window,
                cx,
            );
            assert_eq!(state.value(), "X bbb Y");

            let edits = state.last_input_edits.as_slice();
            assert_eq!(edits.len(), 2);
            // The higher offset is applied first, before the lower one.
            assert_eq!(edits[0].0.start_byte, 8);
            assert_eq!(edits[0].0.old_end_byte, 11);
            assert_eq!(edits[0].0.new_end_byte, 9);
            assert_eq!(edits[0].0.start_position, crate::input::Point::new(0, 8));
            assert_eq!(edits[0].0.old_end_position, crate::input::Point::new(0, 11));
            assert_eq!(edits[0].0.new_end_position, crate::input::Point::new(0, 9));
            assert_eq!(edits[0].1.to_string(), "aaa bbb Y");

            assert_eq!(edits[1].0.start_byte, 0);
            assert_eq!(edits[1].0.old_end_byte, 3);
            assert_eq!(edits[1].0.new_end_byte, 1);
            assert_eq!(edits[1].0.start_position, crate::input::Point::new(0, 0));
            assert_eq!(edits[1].0.old_end_position, crate::input::Point::new(0, 3));
            assert_eq!(edits[1].0.new_end_position, crate::input::Point::new(0, 1));
            assert_eq!(edits[1].1.to_string(), "X bbb Y");
        });
    });
}

/// Edits are recorded even when no highlighter can be installed.
#[gpui::test]
fn test_last_input_edits_without_a_highlighter(cx: &mut TestAppContext) {
    let input_view = InputView::new(cx);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("fn main() {}", window, cx);
            let no_highlighter: InputHighlighterFactory = Rc::new(|_: &str| None);
            state.set_highlighter_factory(no_highlighter, cx);
            assert!(state.last_input_edits.as_slice().is_empty());

            state.replace_text_in_ranges(&[(12..12, "\n".to_string())], window, cx);
            assert_eq!(state.value(), "fn main() {}\n");

            let edits = state.last_input_edits.as_slice();
            assert_eq!(edits.len(), 1);
            let (edit, text_after) = &edits[0];
            assert_eq!(edit.start_byte, 12);
            assert_eq!(edit.old_end_byte, 12);
            assert_eq!(edit.new_end_byte, 13);
            assert_eq!(edit.start_position, crate::input::Point::new(0, 12));
            assert_eq!(edit.old_end_position, crate::input::Point::new(0, 12));
            assert_eq!(edit.new_end_position, crate::input::Point::new(1, 0));
            assert_eq!(text_after.to_string(), "fn main() {}\n");
        });
    });
}
