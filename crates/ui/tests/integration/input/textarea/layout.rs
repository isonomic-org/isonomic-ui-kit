use super::*;

#[isonomic_ui::test]
fn vertical_arrows_follow_soft_wrapped_rows(cx: &mut TestAppContext) {
    let value = "word ".repeat(80);
    let (handle, _, text) = composer(cx, |state| state.rows(6).default_value(value.clone()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        let first = text.read(cx).cursor_layout().unwrap().0;
        window.press("down", cx);
        let state = text.read(cx);
        assert!(state.cursor() > 0 && state.cursor() < value.len());
        assert_eq!(
            state.cursor_position().line,
            0,
            "soft wrap is not a buffer newline"
        );
        assert!(state.cursor_layout().unwrap().0.top() > first.top());
        assert_caret_visible(state);
        window.press("up", cx);
        assert_eq!(text.read(cx).cursor(), 0);
        assert_eq!(text.read(cx).cursor_layout().unwrap().0.top(), first.top());
        assert_eq!(text.read(cx).value(), value);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn shrinking_preserves_trailing_wrap_affinity_outside_the_shaped_range(cx: &mut TestAppContext) {
    let prefix = "prefix\n".repeat(6);
    let mut value = format!("{prefix}{}\ntail", "x".repeat(1000));
    let (handle, owner, text) = composer(cx, |state| state.rows(1).default_value(value.clone()));
    cx.update_window(handle.into(), |_, window, cx| {
        owner.update(cx, |view, cx| {
            view.height = Some(px(240.));
            cx.notify();
        });
        window.render_frame(cx);
        window.click(target(&text), cx);
        window.press(START, cx);
        for _ in 0..6 {
            window.press("down", cx);
        }
        // Measure a visual row without assuming the font's glyph width, then
        // make two full rows. Up from logical End preserves trailing affinity.
        window.press("down", cx);
        let row_length = text.read(cx).cursor() - prefix.len();
        value = format!("{prefix}{}\ntail", "x".repeat(row_length * 2));
        text.update(cx, |state, cx| state.set_value(value.clone(), window, cx));
        window.press(START, cx);
        for _ in 0..6 {
            window.press("down", cx);
        }
        let row_top = text.read(cx).cursor_layout().unwrap().0.top();
        window.press(LINE_END, cx);
        window.press("up", cx);
        let selected = text.read(cx).selected_range();
        let row_end = prefix.len() + row_length;
        assert_eq!(selected, row_end..row_end);
        assert_eq!(text.read(cx).cursor_layout().unwrap().0.top(), row_top);
        text.update(cx, |state, cx| {
            state.set_scroll_offset(point(px(0.), px(0.)), cx)
        });
        window.render_frame(cx);
        assert_caret_visible(text.read(cx));
        let (_, line_height) = text.read(cx).cursor_layout().unwrap();
        let padding = window.find(target(&text)).bounds().size.height
            - text.read(cx).input_bounds().size.height;
        owner.update(cx, |view, cx| {
            view.height = Some(line_height + padding);
            cx.notify();
        });
        // The first narrow layout cannot shape logical line six. Check the
        // subsequent frame too, once its actual trailing-affinity caret is shaped.
        for _ in 0..2 {
            window.render_frame(cx);
            assert_caret_visible(text.read(cx));
            assert_eq!(text.read(cx).selected_range(), selected);
            assert_eq!(text.read(cx).value(), value);
        }
    })
    .unwrap();
}

#[isonomic_ui::test]
fn arrows_recover_preferred_column_after_short_rows_and_reset_it_after_horizontal_motion(
    cx: &mut TestAppContext,
) {
    let (handle, _, text) = composer(cx, |state| {
        state.rows(4).default_value("abcdefghij\nx\n\nabcdefghij")
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        for _ in 0..6 {
            window.press("right", cx);
        }
        for (key, cursor) in [
            ("down", 12),
            ("down", 13),
            ("down", 20),
            ("up", 13),
            ("up", 12),
            ("up", 6),
        ] {
            window.press(key, cx);
            assert_eq!(text.read(cx).selected_range(), cursor..cursor, "{key}");
        }
        window.press("down", cx);
        window.press("left", cx);
        assert_eq!(text.read(cx).cursor(), 11);
        window.press("down", cx);
        window.press("down", cx);
        assert_eq!(
            text.read(cx).cursor(),
            14,
            "horizontal motion resets the preferred column"
        );
        window.press("up", cx);
        window.press("up", cx);
        window.press("up", cx);
        assert_eq!(text.read(cx).cursor(), 0);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn page_navigation_preserves_column_and_clamps_at_document_boundaries(cx: &mut TestAppContext) {
    let value = vec!["abcdef"; 30].join("\n");
    let (handle, _, text) = composer(cx, |state| state.rows(4).default_value(value.clone()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        for _ in 0..3 {
            window.press("right", cx);
        }
        let state = text.read(cx);
        let page_rows =
            (state.input_bounds().size.height / state.cursor_layout().unwrap().1) as usize;
        assert!(
            page_rows > 0 && page_rows < 29,
            "fixture must have a partial-document viewport"
        );
        window.press("pagedown", cx);
        let cursor = text.read(cx).cursor();
        assert_eq!(
            cursor,
            3 + page_rows * 7,
            "PageDown moves one visible page at the same column"
        );
        assert_eq!(cursor % 7, 3);
        assert_caret_visible(text.read(cx));
        window.press("pageup", cx);
        assert_eq!(text.read(cx).cursor(), 3);
        window.press(END, cx);
        window.press("pagedown", cx);
        assert_eq!(text.read(cx).selected_range(), value.len()..value.len());
        window.press(START, cx);
        window.press("pageup", cx);
        assert_eq!(text.read(cx).selected_range(), 0..0);
        assert_eq!(text.read(cx).value(), value);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn rows_set_the_minimum_height_of_a_plain_textarea(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, _) = common::open_window(cx, Some(size(px(480.), px(480.))), |window, cx| {
        let one = cx.new(|cx| TextareaState::new(window, cx).rows(1));
        let two = cx.new(|cx| TextareaState::new(window, cx).rows(2));
        let five = cx.new(|cx| TextareaState::new(window, cx).rows(5));
        cx.new(|_| RowCounts { one, two, five })
    });
    cx.update_window(handle.into(), |_, window, _| {
        let height = |id: &'static str| window.find(id).bounds().size.height;
        let line = height("rows-two") - height("rows-one");
        assert!(line > px(0.), "a second row adds height");
        assert_eq!(height("rows-five") - height("rows-one"), line * 4.);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn plain_rows_one_reports_content_rows_without_growing(cx: &mut TestAppContext) {
    let (handle, _, text) = composer(cx, |state| state.rows(1));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        let height = window.find(target(&text)).bounds().size.height;
        assert_eq!(text.read(cx).display_map().wrap_row_count(), 1);
        window.input("one\ntwo\nthree", cx);
        assert_eq!(text.read(cx).display_map().wrap_row_count(), 3);
        assert_eq!(window.find(target(&text)).bounds().size.height, height);
        window.press(END, cx);
        assert!(text.read(cx).scroll_offset().y < px(0.));
        assert_caret_visible(text.read(cx));
        window.press("secondary-a", cx);
        window.press("backspace", cx);
        assert_eq!(text.read(cx).display_map().wrap_row_count(), 1);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn cached_visual_rows_follow_unicode_wrapping_and_resize(cx: &mut TestAppContext) {
    let value = "日本語 e\u{301} 👩‍👩‍👧‍👦 ".repeat(20);
    let (handle, _, text) = composer(cx, |state| state.rows(1).default_value(value.clone()));
    let initial = cx
        .update_window(handle.into(), |_, window, cx| {
            window.click(target(&text), cx);
            window.press(END, cx);
            let rows = text.read(cx).display_map().wrap_row_count();
            assert!(rows > 1, "soft wraps count, not just newlines");
            rows
        })
        .unwrap();
    cx.simulate_window_resize(handle.into(), size(px(240.), px(480.)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(text.read(cx).display_map().wrap_row_count() > initial);
        assert_eq!(text.read(cx).value(), value);
        assert_eq!(text.read(cx).cursor(), value.len());
    })
    .unwrap();
    cx.simulate_window_resize(handle.into(), size(px(480.), px(480.)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(text.read(cx).display_map().wrap_row_count(), initial);
        text.update(cx, |state, cx| state.set_soft_wrap(false, window, cx));
        window.render_frame(cx);
        assert_eq!(text.read(cx).display_map().wrap_row_count(), 1);
        assert_eq!(text.read(cx).value(), value);
        assert_eq!(text.read(cx).cursor(), value.len());
    })
    .unwrap();
}
