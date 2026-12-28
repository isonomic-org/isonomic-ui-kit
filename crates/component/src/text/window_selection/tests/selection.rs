use super::*;

#[gpui::test]
fn clearing_base_state_leaves_no_root_owned_text_view_selection(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let content = cx.new(BaseOwnedTextViewSelection::new);
        Root::new(content, window, cx)
    });
    let content = root.read_with(cx, |root, _| {
        root.view()
            .clone()
            .downcast::<BaseOwnedTextViewSelection>()
            .unwrap()
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    cx.simulate_mouse_down(
        point(px(1.), px(15.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(
        point(px(300.), px(15.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(300.), px(15.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    assert_eq!(
        content
            .read_with(cx, |view, cx| view.text_view.read(cx).selected_text())
            .trim(),
        "Single authority"
    );

    cx.update(|window, cx| {
        TextSelection::clear(window, cx);
        let _ = window.draw(cx);
    });

    let selected = content.read_with(cx, |view, cx| view.text_view.read(cx).selected_text());
    assert!(
        selected.is_empty(),
        "TextView retained selection outside the window selection state: {selected:?}"
    );
}

#[gpui::test]
fn base_clear_resets_text_view_before_returning(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let content = cx.new(BaseOwnedTextViewSelection::new);
        Root::new(content, window, cx)
    });
    let content = root.read_with(cx, |root, _| {
        root.view()
            .clone()
            .downcast::<BaseOwnedTextViewSelection>()
            .unwrap()
    });
    let text_view = content.read_with(cx, |content, _| content.text_view.clone());
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
        text_view.update(cx, |state, cx| state.select_all(cx));
        TextSelection::clear(window, cx);
        assert_eq!(text_view.read(cx).selected_text(), "");
    });
}

#[gpui::test]
fn base_clear_then_select_all_in_one_effect_keeps_the_new_selection(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let content = cx.new(BaseOwnedTextViewSelection::new);
        Root::new(content, window, cx)
    });
    let content = root.read_with(cx, |root, _| {
        root.view()
            .clone()
            .downcast::<BaseOwnedTextViewSelection>()
            .unwrap()
    });
    let text_view = content.read_with(cx, |content, _| content.text_view.clone());
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
        text_view.update(cx, |state, cx| state.select_all(cx));
        TextSelection::clear(window, cx);
        text_view.update(cx, |state, cx| state.select_all(cx));
    });
    cx.run_until_parked();

    let (has_selection, selected) = cx.update(|window, cx| {
        (
            TextSelection::has_selection(window, cx),
            TextSelection::selected_text(window, cx),
        )
    });
    assert!(has_selection);
    assert_eq!(selected.trim(), "Single authority");
}

#[gpui::test]
fn shrinking_virtual_selection_drops_blocks_beyond_the_new_cursor(cx: &mut TestAppContext) {
    use gpui::ListOffset;

    const BLOCKS: usize = 20;
    let source = (0..BLOCKS)
        .map(|ix| format!("Paragraph{ix}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| ScrollableTextViewTest {
            text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
        });
        Root::new(view, window, cx)
    });
    let view = root.read_with(cx, |root, _| {
        root.view()
            .clone()
            .downcast::<ScrollableTextViewTest>()
            .unwrap()
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    cx.simulate_mouse_down(
        point(px(0.), px(1.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    let list_state = view.read_with(cx, |view, cx| view.text_view.read(cx).list_state().clone());
    list_state.scroll_to(ListOffset {
        item_ix: BLOCKS - 1,
        offset_in_item: px(0.),
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_move(
        point(px(150.), px(30.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let expanded = window_selected_text(cx);
    assert!(
        expanded.contains("Paragraph18"),
        "failed to expand near the last block: {expanded:?}"
    );

    list_state.scroll_to(ListOffset {
        item_ix: 5,
        offset_in_item: px(0.),
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_move(
        point(px(150.), px(10.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(150.), px(10.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let text = window_selected_text(cx);
    assert!(text.contains("Paragraph5"), "got: {text:?}");
    assert!(
        !text.contains("Paragraph18"),
        "stale blocks beyond the new cursor were copied: {text:?}"
    );
}

#[gpui::test]
fn selection_inside_one_block_leaves_the_rest(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let source = (0..20)
        .map(|ix| format!("Paragraph{ix}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| ScrollableTextViewTest {
            text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
        });
        Root::new(view, window, cx)
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    // Stay inside the first block. The blocks below are on screen and
    // simply not selected, so none of them may be filled in.
    drag(cx, point(px(2.), px(4.)), point(px(40.), px(4.)));

    let text = window_selected_text(cx);
    assert!(!text.trim().is_empty(), "nothing selected");
    assert!(
        !text.contains("Paragraph1"),
        "unselected block was filled in: {text:?}"
    );
}

/// A dock panel renders its content through `Entity::cached`, which replays
/// the recorded frame whenever nothing in it changed: the TextView paints
/// the same text at the same place without any of its elements running.
/// Sweeping the participant for the generation it could not stamp cleared
/// the selection it had just painted, and re-registering it on the next
/// frame brought the selection back — it blinked, and the window never
/// stopped redrawing.
#[gpui::test]
fn selection_inside_a_cached_view_survives_replayed_frames(cx: &mut TestAppContext) {
    let source = (0..20)
        .map(|ix| format!("Paragraph {ix} with enough text to select"))
        .collect::<Vec<_>>()
        .join("\n\n");
    cx.update(crate::init);
    let renders = Rc::new(Cell::new(0));
    let samples: Rc<RefCell<Vec<bool>>> = Rc::default();
    let panel_renders = renders.clone();
    let panel_samples = samples.clone();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| CachedPanelRoot {
            inner: cx.new(|cx| CachedInnerPanel {
                text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
                renders: panel_renders,
                samples: panel_samples,
            }),
        });
        Root::new(view, window, cx)
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let bounds = cx
        .debug_bounds("cached-text-view")
        .expect("cached TextView bounds");

    let start = bounds.origin + point(px(30.), px(8.));
    drag(cx, start, start + point(px(60.), px(40.)));
    cx.run_until_parked();

    let selected = window_selected_text(cx);
    assert!(!selected.is_empty(), "the drag must select text");
    let settled = renders.get();
    samples.borrow_mut().clear();

    for frame in 0..8 {
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx.run_until_parked();
        assert_eq!(
            window_selected_text(cx),
            selected,
            "frame {frame} lost the selection painted inside the cached panel"
        );
    }
    // Every frame the panel did repaint must have had the selection to
    // paint; a `false` here is the blink itself.
    assert!(
        samples.borrow().iter().all(|has_selection| *has_selection),
        "the panel repainted without a selection: {:?}",
        samples.borrow()
    );
    assert_eq!(
        renders.get(),
        settled,
        "a settled selection must let the cached panel stay cached"
    );
}

#[gpui::test]
fn same_size_content_replacement_invalidates_finished_selection(cx: &mut TestAppContext) {
    let (chat, cx) = setup(true, cx);

    drag(cx, point(px(0.), px(15.)), point(px(300.), px(15.)));
    assert_eq!(window_selected_text(cx).trim(), "Hello world");

    let first = chat.read_with(cx, |chat, _| chat.first.clone());
    cx.update(|_, cx| {
        first.update(cx, |state, cx| state.set_text("Other words", cx));
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    assert_eq!(window_selected_text(cx), "");
}

#[gpui::test]
fn same_size_style_reflow_keeps_finished_selection(cx: &mut TestAppContext) {
    let (chat, cx) = setup(true, cx);
    drag(cx, point(px(0.), px(15.)), point(px(300.), px(15.)));
    assert_eq!(window_selected_text(cx).trim(), "Hello world");

    chat.update(cx, |chat, cx| {
        chat.first_style.heading_base_font_size = px(28.);
        cx.notify();
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    assert_eq!(window_selected_text(cx).trim(), "Hello world");
}

#[gpui::test]
fn selection_follows_content_when_layout_shifts(cx: &mut TestAppContext) {
    let (chat, cx) = setup(true, cx);

    // Open a blank gap between the two views so we can anchor a selection
    // in blank space that sits *below* the first view's text and *above*
    // the second. Layout: first [10,50], gap [50,110], second [110,150].
    chat.update(cx, |chat, cx| {
        chat.mid_gap = px(60.);
        cx.notify();
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    // Anchor in the gap (blank space) and drag down-right into the second
    // view, ending past the end of its text so the whole line is selected.
    // The anchor sits below "Hello world", so only the second view is
    // selected.
    drag_through(
        cx,
        &[
            point(px(0.), px(80.)),
            point(px(20.), px(120.)),
            point(px(300.), px(120.)),
        ],
    );
    let before = window_selected_text(cx);
    assert!(
        before.contains("Second message") && !before.contains("Hello world"),
        "expected only the second view selected, got: {before:?}"
    );

    // Shift the whole content down by 80px — the equivalent of an outer
    // container scrolling. A window-anchored blank endpoint stays at window
    // y=80, which the first view now covers (first moves to ~[90,130]), so
    // the selection drifts to also grab "Hello world". A proxy-anchored
    // endpoint moves with the content and the selection stays stable.
    chat.update(cx, |chat, cx| {
        chat.top_offset = px(90.);
        cx.notify();
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let after = window_selected_text(cx);
    assert_eq!(before, after, "selection drifted after layout shift");
}

#[gpui::test]
fn non_selectable_view_is_excluded(cx: &mut TestAppContext) {
    let (_, cx) = setup(false, cx);

    drag_through(
        cx,
        &[
            point(px(5.), px(2.)),
            point(px(20.), px(15.)),
            point(px(300.), px(15.)),
        ],
    );

    let text = window_selected_text(cx);
    assert!(text.contains("Hello world"), "got: {text:?}");
    assert!(!text.contains("Second message"), "got: {text:?}");
}

#[gpui::test]
fn opening_dialog_clears_base_selection(cx: &mut TestAppContext) {
    let (view, cx) = setup_modal(cx);

    let b = view.read_with(cx, |v, cx| v.base.read(cx).bounds());
    drag(
        cx,
        point(b.origin.x + px(1.), b.center().y),
        point(b.origin.x + b.size.width + px(80.), b.center().y),
    );
    assert!(window_selected_text(cx).contains("Hello world"));

    let _dialog = open_dialog_with_text(cx, "Dialog text");

    let text = window_selected_text(cx);
    assert!(
        !text.contains("Hello world"),
        "base selection was not cleared when the dialog opened: {text:?}"
    );
}

/// Regression guard: with a dialog open, a drag that starts in the
/// dialog's text and leaves it over the overlay must not select the
/// TextView behind the overlay (both Dialog and Drawer once lacked the guard).
#[gpui::test]
fn selection_behind_active_dialog_is_excluded(cx: &mut TestAppContext) {
    let (view, cx) = setup_modal(cx);
    let dialog_state = open_dialog_with_text(cx, "Dialog text");

    // Anchor inside the dialog's text, then drag up onto the base view's
    // glyphs (left side; the base view spans the full window width, so its
    // center is far from its text).
    let from = dialog_state.read_with(cx, |s, _| s.bounds().center());
    let to = view.read_with(cx, |v, cx| {
        let b = v.base.read(cx).bounds();
        point(b.origin.x + px(4.), b.center().y)
    });
    drag(cx, from, to);

    let behind = view.read_with(cx, |v, cx| v.base.read(cx).selected_text());
    assert!(
        behind.trim().is_empty(),
        "view behind the dialog overlay was selected: {behind:?}"
    );
}
