use super::*;

#[gpui::test]
fn test_replacing_generated_opener_invalidates_the_pair(cx: &mut TestAppContext) {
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
            state.replace_text_in_range(Some(0..2), "//", window, cx);
            set_test_syntax_provider(std::rc::Rc::new(CommentAllProvider), cx);
            state.replace_text_in_range(None, "*", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "//*|*/");
}

#[gpui::test]
fn test_configuration_preserves_compiled_regex_options(cx: &mut TestAppContext) {
    use crate::input::IndentationRules;
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "BEGIN|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            let rules = |insensitive| {
                LanguageConfig::default().indentation_rules(IndentationRules::new(
                    regex::RegexBuilder::new("begin$")
                        .case_insensitive(insensitive)
                        .build()
                        .unwrap(),
                    regex::Regex::new("^end").unwrap(),
                ))
            };
            crate::input::set_language_config(state.language_name(), rules(false), cx);
            crate::input::set_language_config(state.language_name(), rules(true), cx);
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
    assert_cursors(&mut cx, &view.input, "BEGIN\n  |");
}

#[gpui::test]
fn test_custom_language_config(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|_window, cx| {
        view.input.update(cx, |state, cx| {
            crate::input::set_language_config(
                state.language_name(),
                crate::input::language_config::LanguageConfig::default()
                    .brackets([crate::input::BracketPair::new("«", "»")])
                    .auto_closing_pairs([crate::input::AutoClosingPair::new("«", "»")]),
                cx,
            );
        });
    });
    // Custom pair closes.
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "«", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "«|»");
    // Default `(` no longer pairs under custom rules.
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.set_value("\n", window, cx);
            state.set_selected_range(0..0, cx);
            state.replace_text_in_range(None, "(", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "(|");
}

#[gpui::test]
fn test_escaped_quote_does_not_skip(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    // Odd backslashes: the typed quote is escaped, insert literally.
    setup_cursors(&mut cx, &view.input, "\"hello\\|\"");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "\"", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "\"hello\\\"|\"");
}

#[gpui::test]
fn test_even_backslashes_still_skip(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    // Even backslashes: quote is not escaped, skip over the terminator.
    setup_cursors(&mut cx, &view.input, "\"hello\\\\|\"");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "\"", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "\"hello\\\\\"|");
}

#[gpui::test]
fn test_comment_context_disables_pairing(cx: &mut TestAppContext) {
    use std::rc::Rc;

    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|_window, cx| {
        set_test_syntax_provider(Rc::new(CommentAllProvider), cx);
    });
    setup_cursors(&mut cx, &view.input, "|");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "(", window, cx);
        });
    });
    // In comments every character is literal.
    assert_cursors(&mut cx, &view.input, "(|");
}

#[gpui::test]
fn test_enter_splits_brackets(cx: &mut TestAppContext) {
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
    // Selection must be collapsed: typing next must insert, not replace.
    view.input.read_with(&cx, |state, _| {
        assert!(state.active_selection().is_empty());
    });
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "x", window, cx);
        });
    });
    assert_cursors(&mut cx, &view.input, "{\n  x|\n}");
}
