use super::*;

#[gpui::test]
fn selected_range_restores_unicode_direction_without_splitting_characters(cx: &mut TestAppContext) {
    use crate::input::EditorState;
    cx.update(crate::init);
    cx.open_window(size(px(400.), px(100.)), |window, cx| {
        let _state = cx.new(|cx| {
            let mut state = EditorState::new(window, cx).default_value("中😀a");
            state.set_selected_range_with_direction(3..8, true, cx);
            let selected = state.selected_text_range(false, window, cx).unwrap();
            assert_eq!(selected.range, 1..4);
            assert!(selected.reversed);
            assert_eq!(state.selected_range(), 3..8);
            assert!(state.is_selection_reversed());
            let range = state.selected_range();
            let reversed = state.is_selection_reversed();
            state.set_selected_range_with_direction(range, reversed, cx);
            assert!(state.is_selection_reversed());
            state.set_selected_range(3..8, cx);
            let selected = state.selected_text_range(false, window, cx).unwrap();
            assert_eq!(selected.range, 1..4);
            assert!(!selected.reversed);
            assert!(!state.is_selection_reversed());
            // A reversed Rust Range remains empty for existing callers.
            state.set_selected_range(Range { start: 8, end: 3 }, cx);
            assert_eq!(state.selected_range(), 8..8);
            assert!(!state.is_selection_reversed());
            state.set_selected_range_with_direction(4..4, true, cx);
            assert!(!state.is_selection_reversed());
            assert_eq!(
                state.selected_text_range(false, window, cx).unwrap().range,
                1..1
            );
            state
        });
        gpui::EmptyView
    });
}

#[gpui::test]
fn test_set_tokens_keeps_text_selection_and_history(cx: &mut TestAppContext) {
    use crate::input::{InlineToken, InlineTokenError, InputContent};
    let view = InputView::build_textarea(cx, |state| state.default_value("a **b** c"));
    let bold = |text: &str| {
        InputContent::new(text.to_string())
            .with_token(2..7, InlineToken::new("bold", "**b**"))
            .unwrap()
    };
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                state.set_selected_range(9..9, cx);
                state.insert("!", window, cx);
                state.set_selected_range(9..9, cx);
                state.set_tokens(bold("a **b** c!"), cx).unwrap();
                assert_eq!(state.value(), "a **b** c!");
                assert_eq!(state.selected_range(), 9..9);
                assert_eq!(state.tokens().len(), 1);

                assert_eq!(
                    state.set_tokens(bold("a **b** c"), cx),
                    Err(InlineTokenError::TextMismatch)
                );
                state
                    .set_tokens(InputContent::new("a **b** c!"), cx)
                    .unwrap();
                assert!(state.tokens().is_empty());
                state.set_selected_range(4..4, cx);
                assert_eq!(
                    state.set_tokens(bold("a **b** c!"), cx),
                    Err(InlineTokenError::SplitsSelection)
                );
                state.undo(&Undo, window, cx);
                assert_eq!(state.value(), "a **b** c");
            });
        })
        .unwrap();
}

#[gpui::test]
fn test_set_selected_text_range(cx: &mut TestAppContext) {
    use gpui::EntityInputHandler as _;
    cx.update(crate::init);
    // "🙂" is 2 UTF-16 units and 4 bytes.
    let view = InputView::build(cx, |state| state.default_value("🙂 hello world"));
    view.window_handle
        .update(cx, |_, window, cx| {
            view.input.update(cx, |state, cx| {
                fn selection(
                    state: &mut InputBaseState<InputMode>,
                    window: &mut Window,
                    cx: &mut Context<InputBaseState<InputMode>>,
                ) -> (Range<usize>, bool) {
                    let selection = state.selected_text_range(false, window, cx).unwrap();
                    (selection.range, selection.reversed)
                }

                state.set_selected_text_range(3..8, window, cx);
                assert_eq!(state.selected_range(), 5..10);
                assert_eq!(selection(state, window, cx), (3..8, false));

                // Dragging the end handle keeps the selection forward.
                state.set_selected_text_range(3..14, window, cx);
                assert_eq!(selection(state, window, cx), (3..14, false));
                assert_eq!(state.cursor(), 16);

                // Dragging the start handle reverses it, so the start is the cursor.
                state.set_selected_text_range(9..14, window, cx);
                assert_eq!(selection(state, window, cx), (9..14, true));
                assert_eq!(state.cursor(), 11);

                // A repeated range keeps its direction.
                state.set_selected_text_range(9..14, window, cx);
                assert_eq!(selection(state, window, cx), (9..14, true));

                // Out of range clamps; a backwards range is normalized.
                state.set_selected_text_range(100..9, window, cx);
                assert_eq!(selection(state, window, cx), (9..14, true));

                // Either handle can cross the stationary end.
                state.set_selected_text_range(3..8, window, cx);
                state.set_selected_text_range(2..3, window, cx);
                assert_eq!(selection(state, window, cx), (2..3, true));
                assert_eq!(state.cursor(), 4);
                state.set_selected_text_range(3..8, window, cx);
                state.set_selected_text_range(8..9, window, cx);
                assert_eq!(selection(state, window, cx), (8..9, false));
                assert_eq!(state.cursor(), 11);

                // Collapsing places a forward cursor and leaves the text alone.
                state.set_selected_text_range(2..2, window, cx);
                assert_eq!(selection(state, window, cx), (2..2, false));
                assert_eq!(state.value(), "🙂 hello world");
            });
        })
        .unwrap();
}

#[gpui::test]
fn test_cursor_layout_consumer_updates_after_selection(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc};
    struct Panel {
        input: Entity<crate::input::EditorState>,
        observed: Rc<Cell<Option<(Bounds<Pixels>, Pixels)>>>,
    }
    impl Render for Panel {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.observed.set(self.input.read(cx).cursor_layout());
            div().size_full().child(self.input.clone())
        }
    }
    struct Root(Entity<Panel>);
    impl Render for Root {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(
                self.0
                    .clone()
                    .cached(gpui::StyleRefinement::default().size_full()),
            )
        }
    }
    cx.update(crate::init);
    let observed = Rc::new(Cell::new(None));
    let mut input = None;
    let window = cx.open_window(size(px(400.), px(100.)), |window, cx| {
        let state = cx.new(|cx| {
            let mut state = crate::input::EditorState::new(window, cx);
            state.set_value("abcdefgh", window, cx);
            state
        });
        input = Some(state.clone());
        Root(cx.new(|_| Panel {
            input: state,
            observed: observed.clone(),
        }))
    });
    cx.run_until_parked();
    let input = input.unwrap();
    let before = input.read_with(cx, |state, _| state.cursor_layout());
    // The caret geometry only exists once the input has painted, and a
    // notify sent from inside a draw marks the view dirty without asking
    // for another frame, so the consumer reads the geometry on the next
    // invalidation rather than during the paint that produced it.
    input.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(observed.get(), before);
    window
        .update(cx, |_, _, cx| {
            input.update(cx, |state, cx| state.select_to_with_affinity(3, false, cx));
        })
        .unwrap();
    cx.run_until_parked();
    window.update(cx, |_, _, cx| cx.notify()).unwrap();
    let after = input.read_with(cx, |state, _| state.cursor_layout());
    assert_ne!(after, before, "the caret must actually move");
    assert_eq!(
        observed.get(),
        after,
        "render consumers must receive the newly painted caret geometry"
    );
}

#[gpui::test]
fn test_undo_manager_selection_round_trip_splits_typing(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "a", window, cx);
            state.replace_text_in_range(None, "b", window, cx);
            state.select_all(window, cx);
            state.unselect(window, cx);
            state.replace_text_in_range(None, "c", window, cx);

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "ab");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_undo_manager_selected_replacement_is_atomic(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "abc", window, cx);
            state.set_selected_range(1..2, cx);
            state.replace_text_in_range(None, "X", window, cx);
            state.replace_text_in_range(None, "z", window, cx);
            assert_eq!(state.value(), "aXzc");

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "aXc");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "abc");
            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "");
        });
    });
}

#[gpui::test]
fn test_set_selected_range(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state.default_value("hello world"));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|_, cx| {
        input.update(cx, |s, cx| {
            s.set_selected_range(0..5, cx);
            assert_eq!(s.selected_range(), 0..5);
            assert_eq!(s.selected_text().to_string(), "hello");

            s.set_selected_range(6..11, cx);
            assert_eq!(s.selected_text().to_string(), "world");

            // clamped + collapsed
            s.set_selected_range(100..100, cx);
            assert_eq!(s.selected_range(), 11..11);
        });
    });
}

#[gpui::test]
fn test_set_selected_range_clips_to_utf8_boundaries(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state.default_value("éx"));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_selected_range(0..1, cx);
            assert_eq!(state.selected_range(), 0..2);
            state.copy(&Copy, window, cx);

            state.set_selected_range(1..1, cx);
            assert_eq!(state.selected_range(), 0..0);
        });
    });
}

#[gpui::test]
fn test_ime_selection_is_relative_to_replacement_start(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state.default_value("你好 "));
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_selected_range(7..7, cx);
            state.replace_and_mark_text_in_range(None, "s", Some(1..1), window, cx);
            state.replace_and_mark_text_in_range(None, "sh", Some(2..2), window, cx);

            assert_eq!(state.value(), "你好 sh");
            assert_eq!(state.selected_range(), 9..9);
            assert_eq!(state.ime_marked_range, Some((7..9).into()));
        });
    });
}

#[gpui::test]
fn test_undo_manager_selection_restored_by_undo_and_redo(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.set_value("abc", window, cx);
            state.set_selected_range(1..2, cx);
            state.replace_text_in_range(None, "X", window, cx);

            state.undo(&Undo, window, cx);
            assert_eq!(state.value(), "abc");
            assert_eq!(state.selected_range(), 1..2);

            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "aXc");
            assert_eq!(state.selected_range(), 2..2);
        });
    });
}

#[gpui::test]
fn test_undo_manager_selection_movement_preserves_redo(cx: &mut TestAppContext) {
    let input_view = InputView::build(cx, |state| state);
    let mut cx = VisualTestContext::from_window(input_view.window_handle.into(), cx);
    let input = input_view.input;

    cx.update(|window, cx| {
        input.update(cx, |state, cx| {
            state.replace_text_in_range(None, "ab", window, cx);
            state.undo(&Undo, window, cx);
            state.set_selected_range(0..0, cx);
            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "ab");

            state.undo(&Undo, window, cx);
            state.replace_text_in_range(None, "x", window, cx);
            state.redo(&Redo, window, cx);
            assert_eq!(state.value(), "x");
        });
    });
}

#[gpui::test]
fn test_add_selection(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.focus(window, cx);
            state.set_value("foo bar foo", window, cx);
            state.set_selected_range(0..3, cx);
            // The programmatic second cursor: the next occurrence.
            state.add_selection(8..11, cx);
            // Adding a range that is already selected changes nothing.
            state.add_selection(0..3, cx);
        });
    });
    view.input.read_with(&cx, |state, _| {
        let mut ranges: Vec<Range<usize>> =
            state.selections.iter().map(|s| s.start..s.end).collect();
        ranges.sort_by_key(|r| r.start);
        assert_eq!(ranges, vec![0..3, 8..11]);
    });
    // Typing replaces every selection at once.
    cx.simulate_keystrokes("x");
    view.input.read_with(&cx, |state, _| {
        assert_eq!(state.text.to_string(), "x bar x")
    });
}

#[gpui::test]
fn test_add_selection_preserves_crlf_boundaries(cx: &mut TestAppContext) {
    let view = InputView::build_textarea(cx, |state| state.default_value("a\r\nb"));
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.focus(window, cx);
            state.set_selected_range(4..4, cx);
            state.add_selection(2..2, cx);
            let ranges: Vec<_> = state.selections.iter().map(|s| s.start..s.end).collect();
            assert_eq!(ranges, vec![4..4, 1..1]);
        });
    });
    cx.simulate_keystrokes("x");
    view.input.read_with(&cx, |state, _| {
        assert_eq!(state.value(), "ax\r\nbx");
    });
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| {
            state.set_value("a\r\nb", window, cx);
            state.set_selected_range(4..4, cx);
            state.add_selection(2..3, cx);
            state.cut(&Cut, window, cx);
            assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "\r\n");
            assert_eq!(state.value(), "ab");
        });
    });
}
