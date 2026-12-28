use super::*;

#[gpui::test]
fn test_search_shortcut_reaches_the_host_when_not_searchable(cx: &mut TestAppContext) {
    let (editor, search_requests) = press_search_shortcut(cx, false);
    assert_eq!(search_requests.get(), 1);
    editor.read_with(cx, |state, _| {
        assert!(!state.search_session().open);
        assert!(!state.search_session().is_active());
    });
}

#[gpui::test]
fn test_search_shortcut_opens_the_panel_when_searchable(cx: &mut TestAppContext) {
    let (editor, search_requests) = press_search_shortcut(cx, true);
    assert_eq!(search_requests.get(), 0);
    editor.read_with(cx, |state, _| {
        assert!(state.search_session().open);
        assert!(state.search_session().is_active());
    });
}

#[gpui::test]
fn test_set_search_query_highlights_without_the_panel(cx: &mut TestAppContext) {
    let input_view = InputView::build_editor(cx, |state| state.searchable(false));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("foo bar foo", window, cx);
            state.set_search_query("foo", true, cx);
        });
    });
    cx.run_until_parked();
    input.read_with(&cx, |state, _| {
        let session = state.search_session();
        assert!(session.is_active());
        assert!(!session.open);
        assert_eq!(session.matcher.len(), 2);
    });
    cx.update(|_, cx| {
        input.update(cx, |state, cx| state.close_search(cx));
    });
    input.read_with(&cx, |state, _| {
        assert!(!state.search_session().is_active());
    });
}

#[gpui::test]
fn test_search_reveals_offscreen_wrapped_match(cx: &mut TestAppContext) {
    let input_view = InputView::new(cx);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;
    let text = format!(
        "match\n{}\n{}match\n{}",
        "line\n".repeat(80),
        "wrapped text ".repeat(500),
        "line\n".repeat(80)
    );
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_cursor_surrounding_lines(Some(3), window, cx);
            state.set_value(text, window, cx);
            state.set_search_query("match", true, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        input.update(cx, |state, cx| {
            state.next_search_match(cx).unwrap();
        });
    });
    cx.run_until_parked();
    input.read_with(&cx, |state, _| {
        let range = state.search_session.matcher.matched_ranges()[1].clone();
        let layout = state.last_layout.as_ref().unwrap();
        let (_, _, position) = state.line_and_position_for_offset(range.end);
        let y =
            position.expect("wrapped match must be laid out").y + state.scroll_handle.offset().y;
        assert!(y >= layout.line_height * 2. - px(0.1));
        assert!(
            y + layout.line_height * 3. <= state.last_bounds.unwrap().size.height + px(0.1),
            "wrapped match must retain surrounding display rows"
        );
    });
}

/// Nothing that reads the text on a person's behalf tells what a masked
/// value says.
#[gpui::test]
fn test_masked_textarea_answers_no_search_or_spelling(cx: &mut TestAppContext) {
    struct KnowsNothing;
    impl crate::input::SpellChecker for KnowsNothing {
        fn is_known(&self, _: &str) -> bool {
            false
        }
        fn suggestions(&self, _: &str) -> Vec<SharedString> {
            Vec::new()
        }
        fn learn(&self, _: &str) {}
    }
    let input_view = InputView::build_textarea(cx, |state| state.searchable(true));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    cx.update(|window, cx| {
        input_view.input.update(cx, |state, cx| {
            state.set_value("maple river\nmaple stone", window, cx);
            state.set_spell_checker(Some(Rc::new(KnowsNothing)), cx);
            state.open_search(false, cx);
            state.set_search_query("maple", true, cx);
            assert_eq!(state.search_session().matcher.len(), 2);
            assert!(state.misspelled_word_at(2).is_some());

            state.set_masked(true, window, cx);
            assert!(!state.search_session().open);
            assert_eq!(state.search_session().matcher.len(), 0);
            state.set_search_query("river", true, cx);
            assert_eq!(state.search_session().matcher.len(), 0);
            assert_eq!(state.next_search_match(cx), None);
            assert!(state.misspelled_word_at(2).is_none());

            state.set_masked(false, window, cx);
            state.set_search_query("river", true, cx);
            assert_eq!(state.search_session().matcher.len(), 1);
        });
    });
}

#[gpui::test]
fn test_ordinary_typing_does_not_query_syntax(cx: &mut TestAppContext) {
    struct UnexpectedQuery;
    impl crate::input::SyntaxContextProvider for UnexpectedQuery {
        fn context_at(&self, _: &ropey::Rope, _: usize) -> crate::input::SyntaxContext {
            panic!("ordinary typing must not query syntax");
        }
    }
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            set_test_syntax_provider(std::rc::Rc::new(UnexpectedQuery), cx);
            for c in ["a", "b", "c"] {
                state.replace_text_in_range(None, c, window, cx);
            }
        });
    });
    assert_cursors(&mut cx, &view.input, "abc|");
}

#[gpui::test]
fn test_auto_close_is_atomic_at_history_limit(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            for _ in 0..999 {
                state.replace_text_in_range(None, "a", window, cx);
            }
            state.replace_text_in_range(None, "(", window, cx);
            state.undo(&Undo, window, cx);
            assert!(!state.text.to_string().contains('('));
            assert!(!state.text.to_string().contains(')'));
            state.redo(&Redo, window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, &format!("{}(|)", "a".repeat(999)));
}

#[gpui::test]
fn test_skip_records_no_history(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "(a|)");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            // Type a normal char (recorded), then skip over `)`.
            state.replace_text_in_range(None, "b", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "(ab|)");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, ")", window, cx);
        });
    });
    // Skip is a pure cursor move: no history entry of its own.
    assert_cursors(&mut cx, &view.input, "(ab)|");
    // Undo removes `b`, never exposing a transient `())`.
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.undo(&Undo, window, cx));
    });
    assert_cursors(&mut cx, &view.input, "(a|)");
}
