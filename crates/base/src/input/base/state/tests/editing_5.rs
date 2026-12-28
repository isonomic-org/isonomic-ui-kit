use super::*;

#[gpui::test]
fn test_language_config_updates_existing_editors(cx: &mut TestAppContext) {
    use crate::input::{AutoClosingPair, set_language_config};
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.set_highlighter("CUSTOM", cx);
            state.set_auto_close(false, window, cx);
            state.set_smart_indent(false, window, cx);
        });
        set_language_config(
            "custom",
            LanguageConfig::default().auto_closing_pairs([AutoClosingPair::new("«", "»")]),
            cx,
        );
        // Batched registrations must update every affected language.
        set_language_config("other", LanguageConfig::default(), cx);
        view.input.update(cx, |state, cx| {
            assert!(!state.mode.is_auto_close());
            assert!(!state.mode.is_smart_indent());
            state.set_auto_close(true, window, cx);
            state.replace_text_in_range(None, "«", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "«|»");
}

#[gpui::test]
fn test_multichar_delimiters_insert_delete_and_skip(cx: &mut TestAppContext) {
    use crate::input::{AutoClosingPair, SyntaxContext};
    struct BlockComment;
    impl crate::input::SyntaxContextProvider for BlockComment {
        fn context_at(&self, text: &ropey::Rope, _: usize) -> SyntaxContext {
            if text.to_string().contains("/*") {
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
            set_test_syntax_provider(std::rc::Rc::new(BlockComment), cx);
            crate::input::set_language_config(
                state.language_name(),
                LanguageConfig::default().auto_closing_pairs([AutoClosingPair::new("/*", "*/")
                    .not_in([SyntaxContext::String, SyntaxContext::Comment])]),
                cx,
            );
            state.replace_text_in_range(None, "/", window, cx);
            state.replace_text_in_range(None, "*", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "/*|*/");
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.backspace(&Backspace, window, cx));
    });
    assert_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.undo(&Undo, window, cx);
            state.replace_text_in_range(None, "*", window, cx);
            state.replace_text_in_range(None, "/", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "/**/|");
}

#[gpui::test]
fn test_undo_open_composition_preserves_generated_pairs(cx: &mut TestAppContext) {
    use crate::input::{AutoClosingPair, SyntaxContext};
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            crate::input::set_language_config(
                state.language_name(),
                LanguageConfig::default().auto_closing_pairs([
                    AutoClosingPair::new("/*", "*/").not_in([SyntaxContext::Comment])
                ]),
                cx,
            );
            state.replace_text_in_range(None, "/", window, cx);
            state.replace_text_in_range(None, "*", window, cx);
            set_test_syntax_provider(std::rc::Rc::new(CommentAllProvider), cx);
            state.replace_and_mark_text_in_range(None, "x", Some(1..1), window, cx);
            state.undo(&Undo, window, cx);
            state.replace_text_in_range(None, "*", window, cx);
            state.replace_text_in_range(None, "/", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "/**/|");
}

#[gpui::test]
fn test_undo_does_not_promote_literal_comment_delimiters(cx: &mut TestAppContext) {
    use crate::input::{AutoClosingPair, SyntaxContext};
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "/*|*/");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            set_test_syntax_provider(std::rc::Rc::new(CommentAllProvider), cx);
            crate::input::set_language_config(
                state.language_name(),
                LanguageConfig::default().auto_closing_pairs([
                    AutoClosingPair::new("/*", "*/").not_in([SyntaxContext::Comment])
                ]),
                cx,
            );
            state.delete_to_end_of_line(&DeleteToEndOfLine, window, cx);
            state.undo(&Undo, window, cx);
            state.backspace(&Backspace, window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "/|*/");
}

#[gpui::test]
fn test_indent_patterns_are_applied_on_enter(cx: &mut TestAppContext) {
    use crate::input::IndentationRules;
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let rules = LanguageConfig::default().indentation_rules(IndentationRules::new(
        regex::Regex::new(r"\bbegin\s*$").unwrap(),
        regex::Regex::new(r"^\s*end\b").unwrap(),
    ));
    for (before, expected) in [("begin|", "begin\n  |"), ("  |end", "  \n|end")] {
        setup_cursors(&mut cx, &view.input, before);
        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                crate::input::set_language_config(state.language_name(), rules.clone(), cx);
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
        assert_cursors(&mut cx, &view.input, expected);
    }
}

#[gpui::test]
fn test_pair_insert_undo_removes_both(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "(", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "(|)");
    // One undo removes the whole pair (typing coalescing).
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.undo(&Undo, window, cx));
    });
    assert_cursors(&mut cx, &view.input, "|");
}

#[gpui::test]
fn test_editor_options_survive_configuration_replacement(cx: &mut TestAppContext) {
    use crate::input::{BracketPair, LanguageConfig};

    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            // Language changes update rules without changing editor preferences.
            state.set_smart_indent(false, window, cx);
            crate::input::set_language_config(
                state.language_name(),
                LanguageConfig::default().brackets([BracketPair::new("«", "»")]),
                cx,
            );
        });
    });
    view.input.read_with(&cx, |state, _| {
        assert!(!state.mode.is_smart_indent(), "editor option preserved");
        assert!(state.mode.is_auto_close());
        let pairs = &state.mode.language_config().unwrap().brackets;
        assert_eq!(pairs.len(), 1, "pairs follow configuration");
        assert_eq!(pairs[0].open.as_ref(), "«");
    });
}

#[gpui::test]
fn test_backspace_deletes_empty_pair(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "{|}");
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.backspace(&Backspace, window, cx));
    });
    assert_cursors(&mut cx, &view.input, "|");
}

#[gpui::test]
fn test_backspace_keeps_closer_with_content(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "{d|}");
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.backspace(&Backspace, window, cx));
    });
    // Only `d` is deleted, the closing brace stays.
    assert_cursors(&mut cx, &view.input, "{|}");
}

#[gpui::test]
fn test_enter_smart_indent_after_brace(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "fn main() {|");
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
    assert_cursors(&mut cx, &view.input, "fn main() {\n  |");
}

#[gpui::test]
fn test_block_indent_tracks_all_preceding_edits(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "|ab\n|cd\n|ef");
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.indent(true, window, cx));
    });
    assert_cursors(&mut cx, &view.input, "  |ab\n  |cd\n  |ef");
    cx.update(|window, cx| {
        view.input
            .update(cx, |state, cx| state.outdent(true, window, cx));
    });
    assert_cursors(&mut cx, &view.input, "|ab\n|cd\n|ef");
}

#[gpui::test]
fn test_inline_outdent_only_removes_line_indentation(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;

    // A mid-line indent lands at the cursor, and the outdent does not
    // take it back: it only ever removes leading line indentation.
    setup_cursors(&mut cx, &input, "1|2\n1|2");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.indent(false, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "1  |2\n1  |2");

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.outdent(false, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "1  |2\n1  |2");

    // A line with leading indentation loses that, wherever the cursor is.
    setup_cursors(&mut cx, &input, "  1|2\n  1|2");
    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.outdent(false, window, cx);
        });
    });
    assert_cursors(&mut cx, &input, "1|2\n1|2");
}
