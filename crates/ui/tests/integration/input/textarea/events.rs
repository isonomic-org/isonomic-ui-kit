use super::*;

#[isonomic_ui::test]
fn enter_and_shift_enter_insert_plain_newlines(cx: &mut TestAppContext) {
    let (handle, owner, text) = composer(cx, |state| state.rows(4));
    for (key, typed, expected) in [
        ("enter", "first", "first\n"),
        ("shift-enter", "中🦀", "first\n中🦀\n"),
    ] {
        cx.update_window(handle.into(), |_, window, cx| {
            if text.read(cx).value().is_empty() {
                window.click(target(&text), cx);
            }
            window.input(typed, cx);
            window.press(key, cx);
            assert_eq!(text.read(cx).value(), expected);
            assert_eq!(text.read(cx).cursor(), expected.len());
            assert_eq!(window.find(target(&text)).value(), Some(expected));
        })
        .unwrap();
        cx.run_until_parked();
    }
    cx.update(|cx| {
        assert_eq!(
            owner.read(cx).enters,
            vec![
                (false, false, "first\n".into()),
                (false, true, "first\n中🦀\n".into()),
            ]
        )
    });
}

#[isonomic_ui::test]
fn submit_on_enter_preserves_text_but_shift_enter_inserts(cx: &mut TestAppContext) {
    let (handle, owner, text) = composer(cx, |state| state.submit_on_enter(true));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.input("send", cx);
        window.press("enter", cx);
        assert_eq!(text.read(cx).value(), "send");
        assert_eq!(text.read(cx).cursor(), 4);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert_eq!(owner.read(cx).enters, vec![(false, false, "send".into())]));
    cx.update_window(handle.into(), |_, window, cx| {
        window.press("shift-enter", cx);
        assert_eq!(text.read(cx).value(), "send\n");
        assert_eq!(text.read(cx).cursor(), 5);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        assert_eq!(
            owner.read(cx).enters,
            vec![
                (false, false, "send".into()),
                (false, true, "send\n".into()),
            ]
        )
    });
}

#[isonomic_ui::test]
fn keyboard_selection_cuts_and_pastes_across_unicode_lines(cx: &mut TestAppContext) {
    let (handle, _, text) = composer(cx, |state| state.default_value("a🦀\n中b"));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(END, cx);
        for _ in 0..3 {
            window.press("shift-left", cx);
        }
        assert_eq!(
            text.read(cx).selected_range(),
            "a🦀".len().."a🦀\n中b".len()
        );
        window.press("secondary-c", cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some("\n中b")
        );
        assert_eq!(text.read(cx).value(), "a🦀\n中b");
        window.press("secondary-x", cx);
        assert_eq!(text.read(cx).value(), "a🦀");
        assert_eq!(text.read(cx).selected_range(), 5..5);
        window.press("secondary-v", cx);
        assert_eq!(text.read(cx).value(), "a🦀\n中b");
        assert_eq!(text.read(cx).cursor(), "a🦀\n中b".len());
    })
    .unwrap();
}

#[isonomic_ui::test]
fn pasted_crlf_is_one_navigation_and_deletion_boundary(cx: &mut TestAppContext) {
    let (handle, _, text) = composer(cx, |state| state);
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        cx.write_to_clipboard(ClipboardItem::new_string("é\r\n中".into()));
        window.press("secondary-v", cx);
        assert_eq!(text.read(cx).value(), "é\r\n中");
        window.press(START, cx);
        window.press("right", cx);
        assert_eq!(text.read(cx).cursor(), "é".len());
        window.press("right", cx);
        assert_eq!(text.read(cx).cursor(), "é\r\n".len());
        window.press("backspace", cx);
        assert_eq!(text.read(cx).value(), "é中");
        assert_eq!(text.read(cx).cursor(), "é".len());
    })
    .unwrap();
}

#[isonomic_ui::test]
fn auto_grow_obeys_minimum_and_maximum_then_shrinks_after_delete(cx: &mut TestAppContext) {
    let (handle, _, text) = composer(cx, |state| state.auto_grow(2, 4));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        let minimum = window.find(target(&text)).bounds().size.height;
        window.input("one", cx);
        window.press("enter", cx);
        assert_eq!(window.find(target(&text)).bounds().size.height, minimum);
        window.press("enter", cx);
        let three_rows = window.find(target(&text)).bounds().size.height;
        assert!(three_rows > minimum);
        window.press("enter", cx);
        let maximum = window.find(target(&text)).bounds().size.height;
        assert!(maximum > three_rows);
        for _ in 0..8 {
            window.press("enter", cx);
        }
        assert_eq!(window.find(target(&text)).bounds().size.height, maximum);
        assert_caret_visible(text.read(cx));
        window.press("secondary-a", cx);
        window.press("backspace", cx);
        assert_eq!(text.read(cx).value(), "");
        assert_eq!(text.read(cx).cursor(), 0);
        assert_eq!(window.find(target(&text)).bounds().size.height, minimum);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn pointer_drag_across_unicode_rows_preserves_direction_and_replaces_selection(
    cx: &mut TestAppContext,
) {
    let value = "a🦀\n中b\nend";
    let (handle, _, text) = composer(cx, |state| state.auto_grow(4, 4).default_value(value));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        window.press("right", cx);
        let from = caret_point(text.read(cx));
        for _ in 0..4 {
            window.press("right", cx);
        }
        assert_eq!(text.read(cx).cursor(), "a🦀\n中b".len());
        let to = caret_point(text.read(cx));
        pointer_click(window, from, false, 1, cx);
        assert_eq!(
            text.read(cx).cursor(),
            1,
            "click at the measured insertion boundary before the emoji"
        );
        for (start, end, cursor) in [(from, to, 10), (to, from, 1)] {
            window.drag(start, end, cx);
            assert_eq!(text.read(cx).selected_range(), 1..10);
            assert_eq!(text.read(cx).cursor(), cursor);
            window.press("secondary-c", cx);
            assert_eq!(
                cx.read_from_clipboard().unwrap().text().as_deref(),
                Some("🦀\n中b")
            );
        }
        window.input("X", cx);
        assert_eq!(text.read(cx).value(), "aX\nend");
        assert_eq!(text.read(cx).selected_range(), 2..2);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn shift_click_extends_and_reverses_multiline_selection_from_the_original_anchor(
    cx: &mut TestAppContext,
) {
    let value = "abcd\nabcd\nabcd";
    let (handle, _, text) = composer(cx, |state| state.auto_grow(5, 5).default_value(value));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        window.press("right", cx);
        let first = caret_point(text.read(cx));
        window.press("down", cx);
        let anchor = caret_point(text.read(cx));
        window.press("down", cx);
        let last = caret_point(text.read(cx));
        pointer_click(window, anchor, false, 1, cx);
        assert_eq!(text.read(cx).selected_range(), 6..6);
        for (position, range, cursor) in [(last, 6..11, 11), (first, 1..6, 1), (anchor, 6..6, 6)] {
            pointer_click(window, position, true, 1, cx);
            assert_eq!(text.read(cx).selected_range(), range);
            assert_eq!(text.read(cx).cursor(), cursor);
        }
        pointer_click(window, last, true, 1, cx);
        window.input("X", cx);
        assert_eq!(text.read(cx).value(), "abcd\naXbcd");
        assert_eq!(text.read(cx).selected_range(), 7..7);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn double_click_selects_a_word_and_triple_click_selects_the_whole_wrapped_paragraph(
    cx: &mut TestAppContext,
) {
    let paragraph = "alpha beta ".repeat(16);
    let value = format!("first\n{paragraph}\nlast");
    let (handle, _, text) = composer(cx, |state| {
        state.auto_grow(8, 8).default_value(value.clone())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        for _ in 0..8 {
            window.press("right", cx);
        }
        assert_eq!(text.read(cx).cursor(), 8);
        let position = caret_point(text.read(cx));
        pointer_click(window, position, false, 2, cx);
        assert_eq!(text.read(cx).selected_range(), 6..11);
        window.press("secondary-c", cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some("alpha")
        );
        pointer_click(window, position, false, 3, cx);
        assert_eq!(text.read(cx).selected_range(), 6..6 + paragraph.len());
        window.press("secondary-c", cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some(paragraph.as_str())
        );
        cx.write_to_clipboard(ClipboardItem::new_string("replacement".into()));
        window.press("secondary-v", cx);
        assert_eq!(text.read(cx).value(), "first\nreplacement\nlast");
        window.press("secondary-z", cx);
        assert_eq!(text.read(cx).value(), value);
        assert_eq!(text.read(cx).selected_range(), 6..6 + paragraph.len());
    })
    .unwrap();
}

#[isonomic_ui::test]
fn dragging_beyond_viewport_autoscrolls_selection_and_release_stops_it(cx: &mut TestAppContext) {
    let value = vec!["abcdef"; 80].join("\n");
    let (handle, _, text) = composer(cx, |state| {
        state.auto_grow(4, 4).default_value(value.clone())
    });
    let (outside, initial_cursor, initial_scroll) = cx
        .update_window(handle.into(), |_, window, cx| {
            window.click(target(&text), cx);
            window.press(START, cx);
            window.press("right", cx);
            let from = caret_point(text.read(cx));
            let outside = point(from.x, text.read(cx).input_bounds().bottom() + px(40.));
            window.dispatch_event(
                MouseMoveEvent {
                    position: from,
                    pressed_button: None,
                    modifiers: Default::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
            window.dispatch_event(
                MouseDownEvent {
                    position: from,
                    button: MouseButton::Left,
                    click_count: 1,
                    first_mouse: false,
                    modifiers: Default::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
            assert_eq!(text.read(cx).cursor(), 1);
            window.dispatch_event(
                MouseMoveEvent {
                    position: outside,
                    pressed_button: Some(MouseButton::Left),
                    modifiers: Default::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
            assert_eq!(text.read(cx).selected_range().start, 1);
            assert!(text.read(cx).cursor() < value.len(), "dragging just below the viewport must not immediately select to EOF; cursor={}, document length={}", text.read(cx).cursor(), value.len());
            (
                outside,
                text.read(cx).cursor(),
                text.read(cx).scroll_offset().y,
            )
        })
        .unwrap();
    cx.run_until_parked();
    for _ in 0..8 {
        cx.background_executor
            .advance_clock(std::time::Duration::from_millis(16));
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
            .unwrap();
    }
    let released = cx
        .update_window(handle.into(), |_, window, cx| {
            assert!(
                text.read(cx).scroll_offset().y < initial_scroll,
                "holding beyond the viewport must scroll without additional pointer moves"
            );
            assert!(
                text.read(cx).cursor() > initial_cursor,
                "the selection must follow newly revealed rows"
            );
            assert_eq!(text.read(cx).selected_range().start, 1);
            assert_eq!(text.read(cx).value(), value);
            window.dispatch_event(
                MouseUpEvent {
                    position: outside,
                    button: MouseButton::Left,
                    click_count: 1,
                    modifiers: Default::default(),
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
            (
                text.read(cx).selected_range(),
                text.read(cx).scroll_offset(),
            )
        })
        .unwrap();
    for _ in 0..4 {
        cx.background_executor
            .advance_clock(std::time::Duration::from_millis(16));
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(text.read(cx).selected_range(), released.0);
            assert_eq!(text.read(cx).scroll_offset(), released.1);
        })
        .unwrap();
    }
}
