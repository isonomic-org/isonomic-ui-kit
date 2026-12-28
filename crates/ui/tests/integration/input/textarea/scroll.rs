use super::*;

#[isonomic_ui::test]
fn document_navigation_reveals_both_ends_of_a_fixed_viewport(cx: &mut TestAppContext) {
    let value = (0..40).map(|n| format!("line {n}\n")).collect::<String>();
    let (handle, _, text) = composer(cx, |state| state.rows(3).default_value(value.clone()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(START, cx);
        let initial_height = window.find(target(&text)).bounds().size.height;
        window.press(END, cx);
        assert_eq!(text.read(cx).cursor(), value.len());
        assert!(text.read(cx).scroll_offset().y < px(0.));
        assert_caret_visible(text.read(cx));
        window.press(START, cx);
        assert_eq!(text.read(cx).cursor(), 0);
        assert_eq!(text.read(cx).scroll_offset().y, px(0.));
        assert_caret_visible(text.read(cx));
        assert_eq!(
            window.find(target(&text)).bounds().size.height,
            initial_height
        );
    })
    .unwrap();
}

#[isonomic_ui::test]
fn typing_reveals_caret_after_user_scrolls_away(cx: &mut TestAppContext) {
    let value = (0..40).map(|n| format!("line {n}\n")).collect::<String>();
    let (handle, _, text) = composer(cx, |state| {
        state.auto_grow(1, 4).default_value(value.clone())
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(END, cx);
        let at_end = text.read(cx).scroll_offset().y;
        window.scroll(target(&text), ScrollDelta::Lines(point(0., 100.)), cx);
        assert!(
            text.read(cx).scroll_offset().y > at_end,
            "wheel must move the viewport"
        );
        assert_eq!(
            text.read(cx).cursor(),
            value.len(),
            "wheel must not move the caret"
        );
        window.input("X", cx);
        assert_eq!(text.read(cx).value(), format!("{value}X"));
        assert_eq!(text.read(cx).cursor(), value.len() + 1);
        assert!(text.read(cx).scroll_offset().y < px(0.));
        assert_caret_visible(text.read(cx));
    })
    .unwrap();
}

#[isonomic_ui::test]
fn horizontal_movement_does_not_scroll_a_fully_visible_row(cx: &mut TestAppContext) {
    let value = (0..20).map(|n| format!("line {n}\n")).collect::<String>();
    let offset = value.find("line 8").unwrap();
    let (handle, _, text) = composer(cx, |state| state.rows(4).default_value(value));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        text.update(cx, |state, cx| state.set_selected_range(offset..offset, cx));
        window.render_frame(cx);
        let (caret, line_height) = text.read(cx).cursor_layout().unwrap();
        let row_top = caret.top() - (line_height - caret.size.height) / 2.;
        let scroll_y = text.read(cx).input_bounds().top() - row_top;
        text.update(cx, |state, cx| {
            state.set_scroll_offset(point(px(0.), scroll_y), cx);
        });
        window.render_frame(cx);
        assert_caret_visible(text.read(cx));
        let before = text.read(cx).scroll_offset();
        window.press("right", cx);
        assert_eq!(text.read(cx).cursor(), offset + 1);
        assert_eq!(text.read(cx).scroll_offset(), before);
        assert_caret_visible(text.read(cx));
    })
    .unwrap();
}

#[isonomic_ui::test]
fn reflow_keeps_a_visible_caret_without_undoing_manual_scroll(cx: &mut TestAppContext) {
    let value = "日本語 word ".repeat(80);
    let (handle, _, text) = composer(cx, |state| state.rows(3).default_value(value.clone()));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        window.press(END, cx);
        assert_caret_visible(text.read(cx));
    })
    .unwrap();
    for width in [240., 480.] {
        cx.simulate_window_resize(handle.into(), size(px(width), px(480.)));
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            assert_eq!(text.read(cx).value(), value);
            assert_eq!(text.read(cx).selected_range(), value.len()..value.len());
            assert_caret_visible(text.read(cx));
        })
        .unwrap();
    }
    cx.update_window(handle.into(), |_, window, cx| {
        window.scroll(target(&text), ScrollDelta::Lines(point(0., 100.)), cx);
        window.render_frame(cx);
        assert_eq!(text.read(cx).scroll_offset().y, px(0.));
    })
    .unwrap();
    cx.simulate_window_resize(handle.into(), size(px(320.), px(480.)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(text.read(cx).scroll_offset().y, px(0.));
        assert_eq!(text.read(cx).cursor(), value.len());
        window.input("X", cx);
        assert_caret_visible(text.read(cx));
    })
    .unwrap();
}

#[isonomic_ui::test]
fn shrinking_preserves_horizontal_scroll_and_resize_respects_wheel_away(cx: &mut TestAppContext) {
    let (handle, owner, text) = horizontally_scrolled_composer(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        let value = text.read(cx).value().to_string();
        let selected = text.read(cx).selected_range();
        let x = text.read(cx).scroll_offset().x;
        let (_, line_height) = text.read(cx).cursor_layout().unwrap();
        let padding = window.find(target(&text)).bounds().size.height
            - text.read(cx).input_bounds().size.height;
        for rows in [3., 1.] {
            owner.update(cx, |view, cx| {
                view.height = Some(line_height * rows + padding);
                cx.notify();
            });
            // A continuous resize can deliver another size before the target
            // line is shaped in the repaint requested by cursor-follow.
            window.render_frame(cx);
            assert_eq!(text.read(cx).scroll_offset().x, x);
        }
        // Cursor-follow schedules a repaint after moving the viewport; the
        // target line's x is available once that newly visible line is shaped.
        for _ in 0..2 {
            window.render_frame(cx);
            assert_caret_visible(text.read(cx));
            assert_eq!(text.read(cx).scroll_offset().x, x);
        }
        let caret = text.read(cx).cursor_layout().unwrap().0;
        let viewport = text.read(cx).input_bounds();
        assert!(
            caret.left() >= viewport.left() && caret.right() <= viewport.right(),
            "caret {caret:?}, viewport {viewport:?}"
        );
        window.scroll(target(&text), ScrollDelta::Lines(point(1000., 0.)), cx);
        window.render_frame(cx);
        let scrolled = text.read(cx).scroll_offset();
        assert_eq!(scrolled.x, px(0.));
        assert!(
            text.read(cx).cursor_layout().unwrap().0.left() > text.read(cx).input_bounds().right()
        );
        owner.update(cx, |view, cx| {
            view.height = Some(line_height * 4. + padding);
            cx.notify();
        });
        window.render_frame(cx);
        assert_eq!(text.read(cx).scroll_offset(), scrolled);
        assert_eq!(text.read(cx).selected_range(), selected);
        assert_eq!(text.read(cx).value(), value);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn empty_document_navigation_and_forward_crlf_deletion_respect_grapheme_boundaries(
    cx: &mut TestAppContext,
) {
    let (handle, _, text) = composer(cx, |state| state.rows(4));
    cx.update_window(handle.into(), |_, window, cx| {
        window.click(target(&text), cx);
        for key in [
            "up",
            "down",
            "left",
            "right",
            "shift-up",
            "shift-down",
            "pageup",
            "pagedown",
            "delete",
            "backspace",
            START,
            END,
        ] {
            window.press(key, cx);
            assert_eq!(text.read(cx).selected_range(), 0..0, "{key}");
            assert_eq!(text.read(cx).value(), "");
        }
        cx.write_to_clipboard(ClipboardItem::new_string("e\u{301}\r\n🦀".into()));
        window.press("secondary-v", cx);
        window.press(START, cx);
        // Text editing moves through grapheme clusters: a letter with its
        // combining mark is one step, and so is CRLF.
        window.press("right", cx);
        assert_eq!(text.read(cx).cursor(), "e\u{301}".len());
        window.press("shift-right", cx);
        assert_eq!(text.read(cx).selected_range(), 3..5);
        window.press("left", cx);
        assert_eq!(text.read(cx).cursor(), 3);
        window.press("delete", cx);
        assert_eq!(text.read(cx).value(), "e\u{301}🦀");
        window.press("delete", cx);
        assert_eq!(text.read(cx).value(), "e\u{301}");
        window.press("backspace", cx);
        assert_eq!(text.read(cx).value(), "");
        assert_eq!(text.read(cx).cursor(), 0);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn cached_rows_support_host_preferred_height_shrink_and_internal_scroll(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, view) = common::open_window(cx, Some(size(px(480.), px(480.))), |window, cx| {
        let text = cx.new(|cx| TextareaState::new(window, cx).rows(1));
        cx.new(|_| PreferredRows { text })
    });
    let text = cx.update(|cx| view.read(cx).text.clone());
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(text.read(cx).display_map().wrap_row_count(), 1);
        assert_eq!(window.find("preferred-rows").bounds().size.height, px(104.));
        for rows in [6, 20] {
            let value = (0..rows).map(|_| "line").collect::<Vec<_>>().join("\n");
            text.update(cx, |state, cx| state.set_value(value, window, cx));
            window.render_frame(cx);
            // The host consumes the cache on its next render, not by shaping
            // another copy of the text during its own layout.
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
            assert_eq!(text.read(cx).display_map().wrap_row_count(), rows);
            assert_eq!(
                window.find("preferred-rows").bounds().size.height,
                px(rows.clamp(3, 12) as f32 * 24. + 32.)
            );
        }
    })
    .unwrap();
    cx.simulate_window_resize(handle.into(), size(px(480.), px(120.)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("preferred-rows").bounds().size.height <= px(120.));
        assert_eq!(text.read(cx).display_map().wrap_row_count(), 20);
        window.click(target(&text), cx);
        window.press(END, cx);
        assert!(text.read(cx).scroll_offset().y < px(0.));
        assert_caret_visible(text.read(cx));
        window.press("secondary-a", cx);
        window.press("backspace", cx);
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        assert_eq!(text.read(cx).display_map().wrap_row_count(), 1);
        assert_eq!(window.find("preferred-rows").bounds().size.height, px(104.));
    })
    .unwrap();
}

#[isonomic_ui::test]
fn scrolling_past_the_end_of_a_textarea_does_not_scroll_the_page(cx: &mut TestAppContext) {
    use isonomic_ui::TouchPhase::{Ended, Moved, Started};

    let value = (0..40).map(|n| format!("line {n}\n")).collect::<String>();
    let (handle, text, page) = scrolling_page(cx, value);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        // A swipe that runs far past the end of the text, then its momentum.
        scroll_over(window, &text, -40., Started, cx);
        scroll_over(window, &text, -2000., Moved, cx);
        let end = text.read(cx).scroll_offset().y;
        assert!(end < px(0.), "the text scrolls");
        scroll_over(window, &text, 0., Ended, cx);
        scroll_over(window, &text, -300., Moved, cx);
        // A wheel flick, or a new swipe, that starts at the end.
        scroll_over(window, &text, -40., Moved, cx);
        scroll_over(window, &text, -40., Started, cx);
        assert_eq!(
            text.read(cx).scroll_offset().y,
            end,
            "the text stays at its end"
        );
        assert_eq!(page.offset().y, px(0.), "the page stays where it was");
    })
    .unwrap();
}

#[isonomic_ui::test]
fn scrolling_over_a_textarea_whose_text_fits_scrolls_the_page(cx: &mut TestAppContext) {
    let (handle, text, page) = scrolling_page(cx, "one line".into());
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        scroll_over(window, &text, -40., isonomic_ui::TouchPhase::Moved, cx);
        assert!(page.offset().y < px(0.), "the page scrolls");
    })
    .unwrap();
}

#[isonomic_ui::test]
fn scrolling_vertically_over_a_single_line_input_scrolls_the_page(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let page = isonomic_ui::ScrollHandle::new();
    let (handle, view) = common::open_window(cx, Some(size(px(480.), px(480.))), {
        let page = page.clone();
        move |window, cx| {
            let value = "a value much wider than the input it sits in";
            let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
            cx.new(|_| SingleLinePage { input, page })
        }
    });
    let input = cx.update(|cx| view.read(cx).input.clone());
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let position = window
            .find(ElementId::from(("input", input.entity_id())))
            .bounds()
            .center();
        window.dispatch_event(
            MouseMoveEvent {
                position,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        // A trackpad swipe that is mostly vertical still drifts sideways,
        // here toward the start the text already sits at.
        window.dispatch_event(
            isonomic_ui::ScrollEvent {
                position,
                delta: ScrollDelta::Pixels(point(px(2.), px(-40.))),
                touch_phase: isonomic_ui::TouchPhase::Moved,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
        assert!(page.offset().y < px(0.), "the page scrolls");
    })
    .unwrap();
}
