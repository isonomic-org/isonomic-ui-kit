use super::*;

#[gpui::test]
fn test_inline_token_textarea_ime_and_modes(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenError, InputContent};
    let view = InputView::build_textarea(cx, |state| state);
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                let content = InputContent::new("@a@b\n后面")
                    .with_token(0..2, InlineToken::new("a", "@a"))
                    .unwrap()
                    .with_token(2..4, InlineToken::new("b", "@b"))
                    .unwrap();
                state.set_value(content.clone(), window, cx);
                state.set_selected_range(2..2, cx);
                assert_eq!(state.previous_boundary(2), 0);
                assert_eq!(state.next_boundary(2), 4);
                state.replace_and_mark_text_in_range(Some(1..2), "中", Some(1..1), window, cx);
                assert_eq!(state.value().as_ref(), "中@b\n后面");
                assert_eq!(state.tokens().len(), 1);
                assert_eq!(
                    state.replace_with_token(InlineToken::new("x", "x"), window, cx),
                    Err(InlineTokenError::CompositionActive)
                );
                state.replace_text_in_range(None, "中文", window, cx);
                state.undo(&Undo, window, cx);
                assert_eq!(state.content(), content);
                state.redo(&Redo, window, cx);
                assert_eq!(state.value().as_ref(), "中文@b\n后面");
                state.undo(&Undo, window, cx);
                state.replace_all("plain", window, cx);
                assert!(state.tokens().is_empty());
                state.undo(&Undo, window, cx);
                assert_eq!(state.content(), content);
            });
        })
        .unwrap();
    let view = InputView::build(cx, |state| state);
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                assert_eq!(
                    InputContent::new("a\u{301}")
                        .with_token(0..1, InlineToken::new("bad", "a"))
                        .err(),
                    Some(InlineTokenError::InvalidBoundary)
                );
                assert_eq!(
                    InputContent::new("@a@a")
                        .with_token(0..2, InlineToken::new("a", "@a"))
                        .unwrap()
                        .with_token(1..3, InlineToken::new("x", "a@"))
                        .err(),
                    Some(InlineTokenError::OverlappingTokens)
                );
                state
                    .replace_with_token(InlineToken::new("a", "@a"), window, cx)
                    .unwrap();
                let before = state.content();
                state.set_masked(true, window, cx);
                assert!(!state.tokens_visible());
                assert_eq!(
                    state.replace_with_token(InlineToken::new("b", "b"), window, cx),
                    Err(InlineTokenError::UnsupportedMode)
                );
                assert_eq!(state.content(), before);
                state.undo(&Undo, window, cx);
                assert!(state.tokens().is_empty());
                state.redo(&Redo, window, cx);
                assert_eq!(state.content(), before);
                assert!(!state.tokens_visible());
            });
        })
        .unwrap();
}

/// Canceling a composition via `unmark_text` closes its transaction so it
/// does not leak and swallow a later edit.
#[gpui::test]
fn test_composition_cancel_via_unmark_does_not_leak(cx: &mut TestAppContext) {
    let input_view = InputView::build_textarea(cx, |state| state.default_value(""));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            // Start a composition, then cancel it via unmark.
            s.replace_and_mark_text_in_range(None, "n", Some(1..1), window, cx);
            s.unmark_text(window, cx);
            let after_cancel = s.undo_manager.undo_count();

            // A later edit is recorded independently.
            s.replace_text_in_range(None, "x", window, cx);
            assert_eq!(s.undo_manager.undo_count(), after_cancel + 1);
        });
    });
}

/// Once the editor is laid out, layout owns the wrap and prewrap leaves it.
#[gpui::test]
fn test_prewrap_does_nothing_once_laid_out(cx: &mut TestAppContext) {
    struct Frame(Entity<crate::input::EditorState>);
    impl Render for Frame {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            crate::input::InputBase::new("frame")
                .h(px(100.))
                .child(crate::input::Editor::new(&self.0))
        }
    }

    cx.update(crate::init);
    let text = "select id, name, email, phone from users where active\nlimit 10";
    let mut input = None;
    let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
        let state = cx.new(|cx| crate::input::EditorState::new(window, cx).default_value(text));
        input = Some(state.clone());
        Frame(state)
    });
    let input = input.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let laid_out = input.read_with(&cx, |state, _| state.display_map().wrap_row_count());
    assert!(laid_out >= 2, "laid out to {laid_out} rows");
    let font = cx.update(|window, _| window.text_style().font());
    input.update(&mut cx, |state, cx| {
        state.prewrap(font, px(14.), px(60.), cx)
    });
    assert_eq!(
        input.read_with(&cx, |state, _| state.display_map().wrap_row_count()),
        laid_out
    );
}

/// Soft wrap is on by default, for every mode that can wrap.
///
/// The default lives in the shared constructor, where a mode-specific
/// `new` can silently fail to restore it; this pins it down.
#[gpui::test]
fn test_soft_wrap_is_enabled_by_default(cx: &mut TestAppContext) {
    let textarea = InputView::build_textarea(cx, |state| state);
    let mut textarea_cx = VisualTestContext::from_window(textarea.window_handle.into(), cx);
    textarea
        .input
        .read_with(&mut textarea_cx, |state, _| assert!(state.soft_wrap));

    let editor = InputView::<EditorMode>::new(cx);
    let mut editor_cx = VisualTestContext::from_window(editor.window_handle.into(), cx);
    editor
        .input
        .read_with(&mut editor_cx, |state, _| assert!(state.soft_wrap));
}

#[gpui::test]
fn test_shift_end_respects_soft_wrap_end(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.set_value("abcdef ".repeat(30), window, cx);
            state.display_map.on_layout_changed(Some(px(60.)), cx);
            let line = state.display_map.line(0).unwrap();
            assert!(line.wrapped_lines.len() > 1);
            let boundary = line.wrapped_lines[0].end;
            state.move_to_with_affinity(boundary, None, true, cx);
            state.select_to_end_of_line(&SelectToEndOfLine, window, cx);
            assert_eq!(state.selected_range(), boundary..state.text.len());
        });
    });
}

#[gpui::test]
fn test_ime_candidate_bounds_multiline_line_end(cx: &mut TestAppContext) {
    let input_view =
        InputView::build_textarea(cx, |state| state.default_value("First line\nSecond line"));
    let mut visual = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    visual.update(|window, cx| window.draw(cx).clear(cx));

    visual.update(|window, cx| {
        input_view.input.update(cx, |state, cx| {
            state.focus(window, cx);
            // Position at end of first line ("First line".len() == 10)
            state.set_cursor_to(10);
        });
    });
    visual.update(|window, cx| window.draw(cx).clear(cx));

    visual.update(|window, cx| {
        input_view.input.update(cx, |state, cx| {
            let bounds = state.text_bounds().unwrap_or_default();
            let candidate_bounds = state.bounds_for_range(10..10, bounds, window, cx).unwrap();

            // Candidate bounds for end of line 0 must be positioned at the end of line 0,
            // and must not jump to the start of the next line (column 0).
            let line_number_width = state
                .last_layout
                .as_ref()
                .map(|l| l.line_number_width)
                .unwrap_or_default();
            assert!(
                candidate_bounds.origin.x > bounds.origin.x + line_number_width,
                "candidate bounds at line end must be past the line start, got {:?}",
                candidate_bounds.origin.x
            );

            let (line_idx, sub_line, pos) = state.line_and_position_for_offset(10);
            assert_eq!(line_idx, 0);
            assert_eq!(sub_line, 0);
            assert!(pos.is_some());
            assert!(pos.unwrap().x > line_number_width);
        });
    });
}
