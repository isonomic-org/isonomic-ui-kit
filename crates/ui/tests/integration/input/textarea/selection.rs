use super::*;

#[isonomic_ui::test]
fn selection_across_soft_wraps_copies_and_replaces_buffer_text(cx: &mut TestAppContext) {
    let value = "中🦀 word ".repeat(80);
    let (handle, _, text) = composer(cx, |state| state.rows(6).default_value(value.clone()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        let first_row = text.read(cx).cursor_layout().unwrap().0.top();
        // Measure the native Down destination in this layout instead of
        // assuming a font-dependent wrap offset. Shift should retain the
        // anchor while reaching the same destination.
        window.press("down", cx);
        let next_row_cursor = text.read(cx).cursor();
        assert!(next_row_cursor > 0 && next_row_cursor < value.len());
        assert!(text.read(cx).cursor_layout().unwrap().0.top() > first_row);
        window.press(START, cx);
        window.press("shift-down", cx);
        let selected = text.read(cx).selected_range();
        assert_eq!(
            selected,
            0..next_row_cursor,
            "Shift-Down should extend selection to the same visual row as Down"
        );
        assert_eq!(text.read(cx).cursor_position().line, 0);
        assert!(text.read(cx).cursor_layout().unwrap().0.top() > first_row);
        window.press("secondary-c", cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some(&value[selected.clone()])
        );
        assert_eq!(text.read(cx).value(), value);
        window.input("X", cx);
        let expected = format!("X{}", &value[selected.end..]);
        assert_eq!(text.read(cx).value(), expected);
        assert_eq!(text.read(cx).selected_range(), 1..1);
        assert_eq!(window.find(target(&text)).value(), Some(expected.as_str()));
        window.press("secondary-z", cx);
        assert_eq!(text.read(cx).value(), value);
        assert_eq!(text.read(cx).selected_range(), selected);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn wrapped_selection_repeats_and_reverses_across_its_anchor(cx: &mut TestAppContext) {
    let value = "中🦀 word ".repeat(80);
    let (handle, _, text) = composer(cx, |state| state.rows(6).default_value(value.clone()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        // Measure four visual rows through native movement, without assuming
        // a font-dependent wrap offset. Start selection on the third row.
        let mut rows = vec![(
            text.read(cx).cursor(),
            text.read(cx).cursor_layout().unwrap().0,
        )];
        for _ in 0..3 {
            window.press("down", cx);
            let state = text.read(cx);
            let caret = state.cursor_layout().unwrap().0;
            assert!(state.cursor() > rows.last().unwrap().0);
            assert!(caret.top() > rows.last().unwrap().1.top());
            rows.push((state.cursor(), caret));
        }
        window.press(START, cx);
        window.press("down", cx);
        window.press("down", cx);
        let anchor = rows[2].0;
        assert_eq!(text.read(cx).cursor(), anchor);
        for (key, row) in [
            ("shift-up", 1),
            ("shift-up", 0),
            ("shift-down", 1),
            ("shift-down", 2),
            ("shift-down", 3),
            ("shift-up", 2),
        ] {
            window.press(key, cx);
            let state = text.read(cx);
            let cursor = rows[row].0;
            assert_eq!(state.cursor(), cursor, "{key} to visual row {row}");
            assert_eq!(
                state.selected_range(),
                anchor.min(cursor)..anchor.max(cursor)
            );
            assert_eq!(state.cursor_layout().unwrap().0.top(), rows[row].1.top());
            assert_eq!(state.cursor_position().line, 0);
            assert_caret_visible(state);
            assert_eq!(window.find(target(&text)).value(), Some(value.as_str()));
        }
    })
    .unwrap();
}

#[isonomic_ui::test]
fn vertical_selection_preserves_column_across_short_and_empty_lines(cx: &mut TestAppContext) {
    let value = "abcdefghij\nx\n\nabcdefghij";
    let (handle, _, text) = composer(cx, |state| state.rows(4).default_value(value));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        for _ in 0..6 {
            window.press("right", cx);
        }
        let anchor = 6;
        assert_eq!(text.read(cx).cursor(), anchor);
        let original_x = text.read(cx).cursor_layout().unwrap().0.left();
        // Clamp at the short/empty row, then recover column six in either
        // direction. The selection anchor stays on the first line throughout.
        for (key, cursor) in [
            ("shift-down", 12),
            ("shift-down", 13),
            ("shift-down", 20),
            ("shift-up", 13),
            ("shift-up", 12),
            ("shift-up", 6),
        ] {
            window.press(key, cx);
            let state = text.read(cx);
            assert_eq!(state.cursor(), cursor, "{key}");
            assert_eq!(state.selected_range(), anchor..cursor);
            if cursor == 20 || cursor == anchor {
                assert_eq!(state.cursor_layout().unwrap().0.left(), original_x);
            }
            assert_caret_visible(state);
            assert_eq!(window.find(target(&text)).value(), Some(value));
        }
    })
    .unwrap();
}

#[isonomic_ui::test]
fn vertical_selection_reaches_document_edges_from_inside_the_only_row(cx: &mut TestAppContext) {
    let (handle, _, text) = composer(cx, |state| state.rows(4).default_value("abcdef"));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        for (key, range, cursor) in [("shift-up", 0..3, 0), ("shift-down", 3..6, 6)] {
            window.press(START, cx);
            for _ in 0..3 {
                window.press("right", cx);
            }
            window.press(key, cx);
            assert_eq!(text.read(cx).selected_range(), range, "{key}");
            assert_eq!(text.read(cx).cursor(), cursor);
            window.press(key, cx);
            assert_eq!(text.read(cx).selected_range(), range, "repeated {key}");
            window.press("secondary-c", cx);
            assert_eq!(
                cx.read_from_clipboard().unwrap().text().as_deref(),
                Some(&"abcdef"[range])
            );
        }
        assert_eq!(text.read(cx).value(), "abcdef");
    })
    .unwrap();
}

#[isonomic_ui::test]
fn horizontal_selection_sets_the_column_for_vertical_extension(cx: &mut TestAppContext) {
    let (handle, _, text) = composer(cx, |state| state.rows(4).default_value("abcdef\nabcdef"));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        for (key, range, cursor) in [
            ("shift-right", 0..1, 1),
            ("shift-down", 0..8, 8),
            ("shift-left", 0..7, 7),
            ("shift-up", 0..0, 0),
            ("shift-down", 0..7, 7),
        ] {
            window.press(key, cx);
            assert_eq!(text.read(cx).selected_range(), range, "{key}");
            assert_eq!(text.read(cx).cursor(), cursor, "{key}");
        }
        window.press(END, cx);
        window.press("shift-left", cx);
        window.press("shift-up", cx);
        assert_eq!(text.read(cx).selected_range(), 5..13);
        assert_eq!(text.read(cx).cursor(), 5);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn document_selection_reverses_across_anchor_and_deletes_only_selected_text(
    cx: &mut TestAppContext,
) {
    let value = "ab\n中🦀\ncd";
    let anchor = "ab\n中".len();
    let (handle, _, text) = composer(cx, |state| state.rows(4).default_value(value));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        for _ in 0..4 {
            window.press("right", cx);
        }
        assert_eq!(text.read(cx).cursor(), anchor);
        for (key, range, cursor) in [
            (format!("shift-{START}"), 0..anchor, 0),
            (format!("shift-{END}"), anchor..value.len(), value.len()),
            (format!("shift-{START}"), 0..anchor, 0),
        ] {
            window.press(&key, cx);
            assert_eq!(text.read(cx).selected_range(), range);
            assert_eq!(text.read(cx).cursor(), cursor);
        }
        window.press("delete", cx);
        assert_eq!(text.read(cx).value(), "🦀\ncd");
        assert_eq!(text.read(cx).selected_range(), 0..0);
        window.press("secondary-z", cx);
        assert_eq!(text.read(cx).value(), value);
        assert_eq!(text.read(cx).selected_range(), 0..anchor);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn word_navigation_selection_and_deletion_preserve_adjacent_lines(cx: &mut TestAppContext) {
    let (handle, _, text) = composer(cx, |state| {
        state.rows(3).default_value("one two\nthree four")
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        window.press(&format!("{WORD_MODIFIER}-right"), cx);
        assert_eq!(text.read(cx).cursor(), 3);
        window.press(&format!("{WORD_MODIFIER}-shift-right"), cx);
        assert_eq!(text.read(cx).selected_range(), 3..7);
        window.press("delete", cx);
        assert_eq!(text.read(cx).value(), "one\nthree four");
        window.press(END, cx);
        window.press(&format!("{WORD_MODIFIER}-left"), cx);
        assert_eq!(text.read(cx).cursor(), "one\nthree ".len());
        window.press(&format!("{WORD_MODIFIER}-delete"), cx);
        assert_eq!(text.read(cx).value(), "one\nthree ");
        window.press("backspace", cx);
        window.press(&format!("{WORD_MODIFIER}-shift-left"), cx);
        assert_eq!(text.read(cx).selected_range(), 4..9);
        window.press(&format!("{WORD_MODIFIER}-backspace"), cx);
        assert_eq!(text.read(cx).value(), "one\n");
        window.press(START, cx);
        window.press(&format!("{WORD_MODIFIER}-right"), cx);
        window.press(&format!("{WORD_MODIFIER}-backspace"), cx);
        assert_eq!(text.read(cx).value(), "\n");
        assert_eq!(text.read(cx).cursor(), 0);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn wrapped_logical_line_end_and_last_row_selection_reach_document_end(cx: &mut TestAppContext) {
    let value = "word ".repeat(80);
    let (handle, _, text) = composer(cx, |state| state.rows(6).default_value(value.clone()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        window.press(LINE_END, cx);
        assert_eq!(
            text.read(cx).cursor(),
            value.len(),
            "Textarea End addresses the logical line"
        );
        window.press(LINE_START, cx);
        assert_eq!(text.read(cx).cursor(), 0);
        window.press(LINE_END, cx);
        window.press("left", cx);
        let anchor = value.len() - 1;
        window.press("shift-down", cx);
        assert_eq!(text.read(cx).selected_range(), anchor..value.len());
        window.press("shift-down", cx);
        assert_eq!(text.read(cx).selected_range(), anchor..value.len());
        assert_caret_visible(text.read(cx));
    })
    .unwrap();
}

#[isonomic_ui::test]
fn line_boundary_selection_reverses_without_consuming_crlf(cx: &mut TestAppContext) {
    let value = "first\r\na中🦀z\r\nlast";
    let (handle, _, text) = composer(cx, |state| state.rows(4).default_value(value));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        window.press("down", cx);
        window.press(LINE_START, cx);
        assert_eq!(text.read(cx).cursor(), 7);
        window.press("right", cx);
        window.press("right", cx);
        let anchor = "first\r\na中".len();
        assert_eq!(text.read(cx).cursor(), anchor);
        window.press(&format!("shift-{LINE_END}"), cx);
        assert_eq!(text.read(cx).selected_range(), anchor..16);
        window.press("secondary-c", cx);
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().as_deref(),
            Some("🦀z")
        );
        window.press(&format!("shift-{LINE_START}"), cx);
        assert_eq!(text.read(cx).selected_range(), 7..anchor);
        assert_eq!(text.read(cx).cursor(), 7);
        window.press("backspace", cx);
        assert_eq!(text.read(cx).value(), "first\r\n🦀z\r\nlast");
        assert_eq!(text.read(cx).selected_range(), 7..7);
        window.press(LINE_END, cx);
        assert_eq!(text.read(cx).cursor(), 12);
        window.press("delete", cx);
        assert_eq!(text.read(cx).value(), "first\r\n🦀zlast");
    })
    .unwrap();
}

#[isonomic_ui::test]
fn shift_line_end_then_down_retains_wrapped_textarea_selection_and_caret(cx: &mut TestAppContext) {
    let value = "x".repeat(600);
    let (handle, _, text) = composer(cx, |state| {
        state.auto_grow(6, 6).default_value(value.clone())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        let first_row_top = text.read(cx).cursor_layout().unwrap().0.top();
        window.press("down", cx);
        assert!(text.read(cx).cursor_layout().unwrap().0.top() > first_row_top);
        window.press(LINE_END, cx);
        let end = text.read(cx).cursor();
        let end_caret = text.read(cx).cursor_layout().unwrap().0;
        // Textarea Home/End address logical lines even when soft-wrapped.
        // The visual-row End affinity regression needs an Editor fixture.
        assert_eq!(end, value.len());

        window.press(START, cx);
        for _ in 0..3 {
            window.press("right", cx);
        }
        window.press(&format!("shift-{LINE_END}"), cx);
        assert_eq!(text.read(cx).selected_range(), 3..end);
        assert_eq!(text.read(cx).cursor_layout().unwrap().0, end_caret);
        window.press("shift-down", cx);
        assert_eq!(text.read(cx).selected_range(), 3..end);
        assert_eq!(text.read(cx).cursor(), end);
        assert_eq!(text.read(cx).cursor_layout().unwrap().0, end_caret);
        assert_caret_visible(text.read(cx));
    })
    .unwrap();
}
