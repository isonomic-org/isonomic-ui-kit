use super::*;

#[isonomic_ui::test]
fn typing_keeps_an_interior_caret_visible_in_one_row_viewports(cx: &mut TestAppContext) {
    let value = (0..20).map(|n| format!("line {n}\n")).collect::<String>();
    let offset = value.find("line 8").unwrap();
    for (auto_grow, surrounding) in [
        (false, None),
        (false, Some(0)),
        (false, Some(50)),
        (true, None),
    ] {
        let (handle, _, text) = composer(cx, |state| {
            let state = if auto_grow {
                state.auto_grow(1, 1)
            } else {
                state.rows(1)
            };
            state
                .cursor_surrounding_lines(surrounding)
                .default_value(value.clone())
        });
        cx.update_window(handle.into(), |_, window, cx| {
            window.click(target(&text), cx);
            text.update(cx, |state, cx| state.set_selected_range(offset..offset, cx));
            window.render_frame(cx);
            let (caret, line_height) = text.read(cx).cursor_layout().unwrap();
            let viewport = text.read(cx).input_bounds();
            assert!(viewport.size.height >= line_height);
            assert!(viewport.size.height < line_height * 2.);
            let centered =
                viewport.top() + (viewport.size.height - caret.size.height) / 2. - caret.top();
            text.update(cx, |state, cx| {
                state.set_scroll_offset(point(px(0.), centered), cx);
            });
            window.render_frame(cx);
            assert_caret_visible(text.read(cx));
            for (i, character) in ["x", "y", "z"].into_iter().enumerate() {
                window.input(character, cx);
                assert_eq!(text.read(cx).cursor(), offset + i + 1);
                assert_caret_visible(text.read(cx));
            }
        })
        .unwrap();
    }
}

#[isonomic_ui::test]
fn shrinking_a_host_sized_textarea_keeps_its_caret_visible(cx: &mut TestAppContext) {
    let value = (0..20).map(|n| format!("line {n}\n")).collect::<String>();
    let (handle, owner, text) = composer(cx, |state| state.rows(1).default_value(value.clone()));
    cx.update_window(handle.into(), |_, window, cx| {
        owner.update(cx, |view, cx| {
            view.height = Some(px(160.));
            cx.notify();
        });
        window.render_frame(cx);
        window.click(target(&text), cx);
        window.press(END, cx);
        assert_caret_visible(text.read(cx));
        let (_, line_height) = text.read(cx).cursor_layout().unwrap();
        let padding = window.find(target(&text)).bounds().size.height
            - text.read(cx).input_bounds().size.height;
        owner.update(cx, |view, cx| {
            view.height = Some(line_height + padding);
            cx.notify();
        });
        window.render_frame(cx);
        assert_eq!(text.read(cx).value(), value);
        assert_eq!(text.read(cx).selected_range(), value.len()..value.len());
        assert_caret_visible(text.read(cx));
    })
    .unwrap();
}

#[isonomic_ui::test]
fn a_wheel_packet_cancels_pending_resize_reveal_before_repaint(cx: &mut TestAppContext) {
    let (handle, owner, text) = horizontally_scrolled_composer(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        let selected = text.read(cx).selected_range();
        let (_, line_height) = text.read(cx).cursor_layout().unwrap();
        let padding = window.find(target(&text)).bounds().size.height
            - text.read(cx).input_bounds().size.height;
        owner.update(cx, |view, cx| {
            view.height = Some(line_height * 3. + padding);
            cx.notify();
        });
        window.render_frame(cx);
        let position = text.read(cx).input_bounds().center();
        window.dispatch_event(
            MouseMoveEvent {
                position,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        window.dispatch_event(
            isonomic_ui::ScrollEvent {
                position,
                delta: ScrollDelta::Lines(point(1000., 0.)),
                touch_phase: isonomic_ui::TouchPhase::Moved,
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        // Deliberately do not paint between this wheel packet and the resize.
        let scrolled = text.read(cx).scroll_offset();
        assert_eq!(scrolled.x, px(0.));
        owner.update(cx, |view, cx| {
            view.height = Some(line_height + padding);
            cx.notify();
        });
        for _ in 0..2 {
            window.render_frame(cx);
            assert_eq!(text.read(cx).scroll_offset(), scrolled);
        }
        assert_eq!(text.read(cx).selected_range(), selected);
        assert!(
            text.read(cx).cursor_layout().unwrap().0.left() > text.read(cx).input_bounds().right()
        );
    })
    .unwrap();
}

#[isonomic_ui::test]
fn resizing_reflows_auto_grow_without_changing_text_or_caret(cx: &mut TestAppContext) {
    let value = "word ".repeat(32);
    let (handle, _, text) = composer(cx, |state| {
        state.auto_grow(1, 30).default_value(value.clone())
    });
    let initial = cx
        .update_window(handle.into(), |_, window, cx| {
            window.click(target(&text), cx);
            window.press(END, cx);
            window.find(target(&text)).bounds().size
        })
        .unwrap();
    cx.simulate_window_resize(handle.into(), size(px(240.), px(720.)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let narrow = window.find(target(&text)).bounds().size;
        assert!(narrow.width < initial.width);
        assert!(narrow.height > initial.height);
        assert_eq!(text.read(cx).value(), value);
        assert_eq!(text.read(cx).cursor(), value.len());
    })
    .unwrap();
    cx.simulate_window_resize(handle.into(), size(px(480.), px(480.)));
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(target(&text)).bounds().size, initial);
        assert_eq!(text.read(cx).cursor(), value.len());
        assert_eq!(text.read(cx).value(), value);
    })
    .unwrap();
}
