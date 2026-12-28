use super::*;

/// `set_value` is silent and leaves no edits behind for the next change.
#[gpui::test]
fn test_last_input_edits_cleared_by_set_value(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state.default_value("hello"));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_ranges(&[(5..5, "!".to_string())], window, cx);
            assert_eq!(state.last_input_edits.as_slice().len(), 1);

            state.set_value("replaced", window, cx);
            assert!(state.last_input_edits.as_slice().is_empty());

            state.replace_text_in_ranges(&[(8..8, "?".to_string())], window, cx);
            let edits = state.last_input_edits.as_slice();
            assert_eq!(edits.len(), 1);
            assert_eq!(edits[0].1.to_string(), "replaced?");
        });
    });
}

/// An IME composition (marking then commit) undoes as a single unit.
#[gpui::test]
fn test_ime_composition_undoes_as_one_unit(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state.default_value(""));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            // Simulate an IME composition: mark, refine, then commit.
            s.replace_and_mark_text_in_range(None, "n", Some(1..1), window, cx);
            s.replace_and_mark_text_in_range(None, "ni", Some(2..2), window, cx);
            s.replace_text_in_range(None, "你", window, cx);
            assert_eq!(s.value(), "你");

            // The entire composition is one undo transaction.
            assert_eq!(s.undo_manager.undo_count(), 1);

            s.undo(&Undo, window, cx);
            assert_eq!(s.value(), "");

            s.redo(&Redo, window, cx);
            assert_eq!(s.value(), "你");
        });
    });
}

/// A keystroke right after a committed composition must be its own undo
/// entry, not merged into the (finalized) composition transaction.
#[gpui::test]
fn test_edit_after_composition_is_separate_undo(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state.default_value(""));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            s.replace_and_mark_text_in_range(None, "n", Some(1..1), window, cx);
            s.replace_text_in_range(None, "你", window, cx);
            assert_eq!(s.value(), "你");
            assert_eq!(s.undo_manager.undo_count(), 1);

            // Typing after the commit is a distinct transaction.
            s.replace_text_in_range(None, "x", window, cx);
            assert_eq!(s.value(), "你x");
            assert_eq!(s.undo_manager.undo_count(), 2);

            s.undo(&Undo, window, cx);
            assert_eq!(s.value(), "你");
            s.undo(&Undo, window, cx);
            assert_eq!(s.value(), "");
        });
    });
}

#[gpui::test]
fn test_undo_manager_composition_is_one_undo_group(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("a", window, cx);
            state.replace_and_mark_text_in_range(None, "s", None, window, cx);
            state.replace_and_mark_text_in_range(None, "sh", None, window, cx);
            state.replace_text_in_range(None, "是", window, cx);
            assert_eq!(state.value(), "a是");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "a");
            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "a是");
        });
    });
}

#[gpui::test]
fn test_undo_manager_consecutive_compositions_are_separate_groups(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            // First composition: "jin" -> "今天"
            state.replace_and_mark_text_in_range(None, "j", None, window, cx);
            state.replace_and_mark_text_in_range(None, "jin", None, window, cx);
            state.replace_text_in_range(None, "今天", window, cx);
            // Second composition: "wo" -> "我们"
            state.replace_and_mark_text_in_range(None, "w", None, window, cx);
            state.replace_and_mark_text_in_range(None, "wo", None, window, cx);
            state.replace_text_in_range(None, "我们", window, cx);
            assert_eq!(state.value(), "今天我们");
            assert_eq!(state.selected_range(), 12..12);

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "今天");
            assert_eq!(state.selected_range(), 6..6);

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
            assert_eq!(state.selected_range(), 0..0);

            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "今天");
            assert_eq!(state.selected_range(), 6..6);

            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "今天我们");
            assert_eq!(state.selected_range(), 12..12);
        });
    });
}

#[gpui::test]
fn test_undo_manager_typing_after_composition_is_a_separate_group(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_and_mark_text_in_range(None, "n", None, window, cx);
            state.replace_text_in_range(None, "你", window, cx);
            state.undo_manager.set_pending_intent(EditIntent::Typing);
            state.replace_text_in_range(None, "a", window, cx);
            state.undo_manager.set_pending_intent(EditIntent::Typing);
            state.replace_text_in_range(None, "b", window, cx);
            assert_eq!(state.value(), "你ab");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "你");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_undo_manager_composition_cancel_leaves_no_entry(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("a", window, cx);
            state.replace_and_mark_text_in_range(None, "s", None, window, cx);
            state.replace_and_mark_text_in_range(None, "", None, window, cx);

            assert_eq!(state.value(), "a");
            assert!(!state.undo_manager.has_undos());
        });
    });
}

/// The macOS Korean IME rewrites the character it just inserted.
#[gpui::test]
fn test_undo_manager_ime_rewrites_of_typed_char_are_one_group(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("é ", window, cx);
            state.set_selected_range(3..3, cx);
            // g k s r m f: "ㅎ" -> "하" -> "한", then "ㄱ" -> "그" -> "글"
            state.replace_text_in_range(None, "ㅎ", window, cx);
            state.replace_text_in_range(Some(2..3), "하", window, cx);
            state.replace_text_in_range(Some(2..3), "한", window, cx);
            state.replace_text_in_range(None, "ㄱ", window, cx);
            state.replace_text_in_range(Some(3..4), "그", window, cx);
            state.replace_text_in_range(Some(3..4), "글", window, cx);
            assert_eq!(state.value(), "é 한글");
            assert_eq!(state.undo_manager.undo_count(), 1);

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "é ");
            assert_eq!(state.selected_range(), 3..3);

            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "é 한글");
            assert_eq!(state.selected_range(), 9..9);
        });
    });
}

#[gpui::test]
fn test_undo_manager_noop_edit_preserves_redo(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "a", window, cx);
            state.move_to(0, None, cx);
            state.replace_text_in_range(None, "", window, cx);
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "a");
            assert_eq!(state.cursor(), 1);
        });
    });
}

#[gpui::test]
fn test_undo_manager_noop_edit_breaks_coalescing_without_clearing_history(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "alpha", window, cx);
            state.replace_text_in_range(None, "", window, cx);
            state.replace_text_in_range(None, "beta", window, cx);
            assert_eq!(state.value(), "alphabeta");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "alpha");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

/// Prewrap counts with the state's wrapping indent, as the first layout
/// does: continuation rows indented as deep as their line take more rows.
#[gpui::test]
fn test_prewrap_wraps_with_the_wrapping_indent(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let text = "            select id, name, email, phone from users where active";
    let mut rows = Vec::new();
    for indent in [WrappingIndent::Same, WrappingIndent::None] {
        let mut input = None;
        cx.open_window(size(px(400.), px(100.)), |window, cx| {
            let font = window.text_style().font();
            input = Some(cx.new(|cx| {
                let mut state = crate::input::EditorState::new(window, cx)
                    .wrapping_indent(indent)
                    .default_value(text);
                state.prewrap(font, px(14.), px(200.), cx);
                state
            }));
            gpui::EmptyView
        });
        rows.push(
            input
                .unwrap()
                .read_with(cx, |state, _| state.display_map().wrap_row_count()),
        );
    }
    assert!(rows[0] > rows[1], "rows with Same, None: {rows:?}");
}

#[gpui::test]
fn test_outdent_unindented_unicode_is_unchanged(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|你好\n|世界");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.outdent(false, window, cx);
            state.outdent(true, window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "|你好\n|世界");
}

#[gpui::test]
fn test_editor_decorations_follow_typing(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.set_value("abc def", window, cx);
            state.create_decorations_collection(
                vec![crate::input::TextDecoration::new(
                    4..7,
                    gpui::HighlightStyle::default(),
                )],
                cx,
            );
            state.set_selected_range(0..0, cx);
            state.replace_text_in_range(None, "X", window, cx);
            let layers = state.extras.decoration_layers();
            assert_eq!(layers.into_iter().flatten().next().unwrap().range, 5..8);
        });
    });
}

#[gpui::test]
fn test_backspace_preserves_escaped_quote_terminator(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, r#"{"s":"\"|"}"#);
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            set_test_syntax_provider(std::rc::Rc::new(StringAllProvider), cx);
            state.backspace(&Backspace, window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, r#"{"s":"\|"}"#);
}

#[gpui::test]
fn test_comment_closer_is_inserted_literally(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "// (|)");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            set_test_syntax_provider(std::rc::Rc::new(CommentAllProvider), cx);
            state.replace_text_in_range(None, ")", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "// ()|)");
}

#[gpui::test]
fn test_explicit_range_skip_does_not_delete_existing_closer_on_undo(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "(a|)");
    let before = view.input.read_with(&cx, |state, _| state.text.to_string());
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(Some(2..2), ")", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "(a)|");
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.undo(&Undo, window, cx));
    });
    view.input.read_with(&cx, |state, _| {
        assert_eq!(
            state.text.to_string(),
            before,
            "skip must not remove an existing closer on undo"
        );
    });
}

#[gpui::test]
fn test_backspace_pair_with_cjk_prefix(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    // UTF-16 conversion: deleting `()` after CJK must not touch neighbors.
    setup_cursors(&mut cx, &view.input, "中(|)abc");
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.backspace(&Backspace, window, cx));
    });
    assert_cursors(&mut cx, &view.input, "中|abc");
}

#[gpui::test]
fn test_enter_split_respects_smart_indent_off(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "{|}");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.set_smart_indent(false, window, cx);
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
    // Smart indent controls both structural splitting and extra indentation.
    assert_cursors(&mut cx, &view.input, "{\n|}");
}
