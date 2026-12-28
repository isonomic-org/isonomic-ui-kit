use super::*;

#[gpui::test]
fn test_mouse_down_shows_cursor_like_a_cursor_move(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "abcd|efgh");
    let position = |offset: Pixels, cx: &mut VisualTestContext| {
        view.input.read_with(cx, |state, _| {
            let layout = state.last_layout.as_ref().unwrap();
            state.last_bounds.unwrap().origin
                + point(layout.line_number_width + offset, layout.line_height * 0.5)
        })
    };
    let visible = |cx: &mut VisualTestContext| {
        view.input
            .read_with(cx, |state, cx| state.blink_cursor.read(cx).visible())
    };

    // The press itself shows the caret, without waiting for the focus
    // observer, and the idle delay holds it there like a cursor move.
    let first = position(px(2.), &mut cx);
    cx.simulate_mouse_down(first, MouseButton::Left, Default::default());
    assert!(visible(&mut cx));
    cx.simulate_mouse_up(first, MouseButton::Left, Default::default());
    cx.run_until_parked();

    // Pressing elsewhere in the focused input, in the hidden phase of the
    // blink, shows the caret again at the press.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    cx.run_until_parked();
    assert!(!visible(&mut cx));
    let second = position(px(30.), &mut cx);
    cx.simulate_mouse_down(second, MouseButton::Left, Default::default());
    assert!(visible(&mut cx));
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(250));
    cx.run_until_parked();
    assert!(visible(&mut cx));
    cx.simulate_mouse_up(second, MouseButton::Left, Default::default());
}

#[gpui::test]
fn test_multi_cursor_actions_reveal_hidden_carets(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "ab\na|b\nab");
    // Start each action in the hidden phase without depending on a
    // key-down listener: actions and text input also arrive directly.
    for action in 0..6 {
        cx.update(|_, cx| {
            view.input.update(cx, |state, cx| {
                state.blink_cursor = cx.new(BlinkCursor::new);
                state.blink_cursor.update(cx, |cursor, cx| cursor.start(cx));
            });
        });
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(500));
        cx.run_until_parked();
        view.input.read_with(&cx, |state, cx| {
            assert!(!state.blink_cursor.read(cx).visible(), "action {action}");
        });

        cx.update(|window, cx| {
            view.input.update(cx, |state, cx| {
                match action {
                    0 => state.add_cursor_above(&AddCursorAbove, window, cx),
                    1 => state.add_cursor_below(&AddCursorBelow, window, cx),
                    2 => state.select_up(&SelectUp, window, cx),
                    3 => state.select_down(&SelectDown, window, cx),
                    4 => state.replace_text_in_range(None, "x", window, cx),
                    _ => state.backspace(&Backspace, window, cx),
                }
                assert!(state.blink_cursor.read(cx).visible(), "action {action}");
            });
        });
    }
}

#[gpui::test]
fn test_multi_cursor_keyboard_dispatch(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "ab\na|b\nab");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| state.focus(window, cx));
    });
    #[cfg(target_os = "macos")]
    cx.simulate_keystrokes("cmd-alt-up");
    #[cfg(target_os = "windows")]
    cx.simulate_keystrokes("ctrl-alt-up");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    cx.simulate_keystrokes("alt-shift-up");
    view.input
        .read_with(&cx, |state, _| assert_eq!(state.selections.len(), 2));
    #[cfg(target_os = "macos")]
    cx.simulate_keystrokes("cmd-alt-down");
    #[cfg(target_os = "windows")]
    cx.simulate_keystrokes("ctrl-alt-down");
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    cx.simulate_keystrokes("alt-shift-down");
    view.input
        .read_with(&cx, |state, _| assert_eq!(state.selections.len(), 3));
    cx.simulate_keystrokes("x");
    assert_cursors(&mut cx, &view.input, "ax|b\nax|b\nax|b");
}

#[gpui::test]
fn test_multi_cursor_platform_word_selection_dispatch(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "one |two\none |two");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| state.focus(window, cx));
    });
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    cx.simulate_keystrokes("alt-shift-right");
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    cx.simulate_keystrokes("ctrl-shift-right");
    cx.simulate_keystrokes("x");
    assert_cursors(&mut cx, &view.input, "one x|\none x|");
    setup_cursors(&mut cx, &view.input, "one two|\none two|");
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    cx.simulate_keystrokes("alt-shift-left");
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    cx.simulate_keystrokes("ctrl-shift-left");
    cx.simulate_keystrokes("x");
    assert_cursors(&mut cx, &view.input, "one x|\none x|");
}

#[cfg(not(target_os = "macos"))]
#[gpui::test]
fn test_multi_cursor_horizontal_selection_dispatch(cx: &mut TestAppContext) {
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "ab\na|b");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| state.focus(window, cx));
    });
    #[cfg(target_os = "windows")]
    cx.simulate_keystrokes("ctrl-alt-up");
    #[cfg(not(target_os = "windows"))]
    cx.simulate_keystrokes("alt-shift-up");
    #[cfg(target_os = "linux")]
    cx.simulate_keystrokes("shift-right");
    #[cfg(not(target_os = "linux"))]
    cx.simulate_keystrokes("alt-shift-right");
    view.input.read_with(&cx, |state, _| {
        assert_eq!(
            state
                .selections
                .iter()
                .map(|s| s.start..s.end)
                .collect::<Vec<_>>(),
            vec![4..5, 1..2]
        );
    });
    #[cfg(target_os = "linux")]
    cx.simulate_keystrokes("shift-left shift-left");
    #[cfg(not(target_os = "linux"))]
    cx.simulate_keystrokes("alt-shift-left alt-shift-left");
    view.input.read_with(&cx, |state, _| {
        assert_eq!(
            state
                .selections
                .iter()
                .map(|s| s.start..s.end)
                .collect::<Vec<_>>(),
            vec![3..4, 0..1]
        );
    });
    cx.simulate_keystrokes("x");
    assert_cursors(&mut cx, &view.input, "x|b\nx|b");
}

#[gpui::test]
fn test_multi_cursor_alt_click_dispatch(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    setup_cursors(&mut cx, &view.input, "a|b\nab\nab");
    cx.update(|window, cx| {
        view.input.update(cx, |state, cx| state.focus(window, cx));
    });
    let position = view.input.read_with(&cx, |state, _| {
        let bounds = state.last_bounds.unwrap();
        let layout = state.last_layout.as_ref().unwrap();
        bounds.origin + point(layout.line_number_width + px(2.), layout.line_height * 1.5)
    });
    cx.simulate_click(
        position,
        gpui::Modifiers {
            alt: true,
            ..Default::default()
        },
    );
    view.input
        .read_with(&cx, |state, _| assert_eq!(state.selections.len(), 2));
}

#[gpui::test]
fn test_smart_indent_suppressed_in_strings(cx: &mut TestAppContext) {
    use std::rc::Rc;

    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|_window, cx| {
        set_test_syntax_provider(Rc::new(StringAllProvider), cx);
    });
    // Trigger `{` inside a string: no extra level, base indent only.
    setup_cursors(&mut cx, &view.input, "  x = {|");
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
    assert_cursors(&mut cx, &view.input, "  x = {\n  |");
}

#[gpui::test]
fn test_split_suppressed_in_strings(cx: &mut TestAppContext) {
    use std::rc::Rc;

    let view = InputView::<EditorMode>::new(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    cx.update(|_window, cx| {
        set_test_syntax_provider(Rc::new(StringAllProvider), cx);
    });
    // No three-way split inside strings: plain newline instead.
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
    assert_cursors(&mut cx, &view.input, "{\n|}");
}

#[gpui::test]
fn test_rtl_arrow_keys_move_visually(cx: &mut TestAppContext) {
    let view = multi_line(cx);
    let mut cx = VisualTestContext::from_window(view.window_handle.into(), cx);
    let input = view.input;
    // Each Arabic letter is two bytes.
    let text = "مرحبا عالم";
    let place = |cx: &mut VisualTestContext, offset: usize| {
        cx.update(|window, cx| {
            input.update(cx, |state, cx| {
                state.set_value(text, window, cx);
                let id = state.selections.generate_id();
                state
                    .selections
                    .replace_all(vec![CursorSelection::new(id, offset, offset)]);
            });
        });
    };
    let selection = |cx: &mut VisualTestContext| {
        input.read_with(cx, |state, _| {
            let sel = state.active_selection();
            (sel.start, sel.end, sel.cursor_offset())
        })
    };

    cx.update(|_, cx| crate::LayoutDirection::Rtl.set_global(cx));

    // Right moves toward the start of a right-to-left paragraph.
    place(&mut cx, 4);
    cx.update(|window, cx| input.update(cx, |s, cx| s.right(&MoveRight, window, cx)));
    assert_eq!(selection(&mut cx).2, 2);
    cx.update(|window, cx| input.update(cx, |s, cx| s.left(&MoveLeft, window, cx)));
    assert_eq!(selection(&mut cx).2, 4);

    // Shift-arrows extend the selection the same way.
    cx.update(|window, cx| input.update(cx, |s, cx| s.select_right(&SelectRight, window, cx)));
    assert_eq!(selection(&mut cx), (2, 4, 2));
    place(&mut cx, 4);
    cx.update(|window, cx| input.update(cx, |s, cx| s.select_left(&SelectLeft, window, cx)));
    assert_eq!(selection(&mut cx), (4, 6, 6));

    // Word movement: Right goes to the previous word start.
    let second_word = text.find('ع').unwrap();
    place(&mut cx, text.len());
    cx.update(|window, cx| {
        input.update(cx, |s, cx| s.move_to_next_word(&MoveToNextWord, window, cx))
    });
    assert_eq!(selection(&mut cx).2, second_word);
    place(&mut cx, 0);
    cx.update(|window, cx| {
        input.update(cx, |s, cx| {
            s.move_to_previous_word(&MoveToPreviousWord, window, cx)
        })
    });
    assert_eq!(selection(&mut cx).2, text.find(' ').unwrap());

    // Left to right keeps the logical meaning.
    cx.update(|_, cx| crate::LayoutDirection::Ltr.set_global(cx));
    place(&mut cx, 4);
    cx.update(|window, cx| input.update(cx, |s, cx| s.right(&MoveRight, window, cx)));
    assert_eq!(selection(&mut cx).2, 6);
}
