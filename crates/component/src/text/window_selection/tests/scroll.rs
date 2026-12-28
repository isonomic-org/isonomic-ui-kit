use super::*;

#[gpui::test]
fn padded_reader_text_view_auto_scrolls_at_the_clipping_edge(cx: &mut TestAppContext) {
    let source = (0..100)
        .map(|ix| format!("Paragraph {ix} with enough text to select"))
        .collect::<Vec<_>>()
        .join("\n\n");
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| PaddedReaderAutoScrollTest {
            text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
        });
        Root::new(view, window, cx)
    });
    let view = root.read_with(cx, |root, _| {
        root.view()
            .clone()
            .downcast::<PaddedReaderAutoScrollTest>()
            .unwrap()
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let reader = cx.debug_bounds("reader").expect("reader bounds");
    let text_view = view.read_with(cx, |view, _| view.text_view.clone());
    let list_bounds = text_view.read_with(cx, |state, _| state.list_state().viewport_bounds());
    assert!(
        list_bounds.bottom() < reader.bottom() - px(2.),
        "the list must end inside the padding: list {list_bounds:?}, reader {reader:?}"
    );

    // Below the list but inside the clipping ancestor: the synthetic wheel
    // is clamped to this band and misses the list hitbox.
    let start = point(reader.center().x, reader.top() + px(40.));
    let edge = point(reader.center().x, reader.bottom() - px(2.));
    let moved = drag_and_hold(&text_view, start, edge, 4, cx);
    assert!(
        moved > px(0.),
        "dragging to the clipping edge must scroll the padded list, moved {moved:?}"
    );
}

#[gpui::test]
fn clipped_reader_text_view_auto_scrolls_at_the_visible_edge(cx: &mut TestAppContext) {
    let source = (0..100)
        .map(|ix| format!("Paragraph {ix} with enough text to select"))
        .collect::<Vec<_>>()
        .join("\n\n");
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| ClippedReaderAutoScrollTest {
            text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
        });
        Root::new(view, window, cx)
    });
    let view = root.read_with(cx, |root, _| {
        root.view()
            .clone()
            .downcast::<ClippedReaderAutoScrollTest>()
            .unwrap()
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let reader = cx.debug_bounds("reader").expect("reader bounds");
    let text_view = view.read_with(cx, |view, _| view.text_view.clone());
    let list_bounds = text_view.read_with(cx, |state, _| state.list_state().viewport_bounds());
    assert!(list_bounds.bottom() > reader.bottom() + px(100.));

    // The visible edge is well above the TextView's own bottom.
    let start = point(reader.center().x, reader.top() + px(40.));
    let edge = point(reader.center().x, reader.bottom() - px(2.));
    let moved = drag_and_hold(&text_view, start, edge, 4, cx);
    assert!(
        moved > px(0.),
        "dragging to the clipping edge must scroll the clipped list, moved {moved:?}"
    );
}

#[gpui::test]
fn padded_scrollable_text_view_uses_content_origin_for_virtual_blocks(cx: &mut TestAppContext) {
    use gpui::ListOffset;

    const BLOCKS: usize = 20;
    let source = (0..BLOCKS)
        .map(|ix| format!("Paragraph{ix}"))
        .collect::<Vec<_>>()
        .join("\n\n");
    cx.update(crate::init);
    let (root, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| PaddedScrollableTextViewTest {
            text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
        });
        Root::new(view, window, cx)
    });
    let view = root.read_with(cx, |root, _| {
        root.view()
            .clone()
            .downcast::<PaddedScrollableTextViewTest>()
            .unwrap()
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    let (text_view, bounds) = view.read_with(cx, |view, cx| {
        let state = view.text_view.read(cx);
        (view.text_view.clone(), state.bounds())
    });

    cx.simulate_mouse_down(
        bounds.origin + point(px(1.), px(1.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    let list_state = text_view.read_with(cx, |state, _| state.list_state().clone());
    list_state.scroll_to(ListOffset {
        item_ix: BLOCKS - 1,
        offset_in_item: px(0.),
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_move(
        point(bounds.right() - px(1.), bounds.bottom() - px(1.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(bounds.right() - px(1.), bounds.bottom() - px(1.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let text = window_selected_text(cx);
    assert!(
        text.contains("Paragraph0"),
        "first block was skipped: {text:?}"
    );
    assert!(
        text.contains("Paragraph18"),
        "drag did not reach the tail: {text:?}"
    );
}

#[gpui::test]
fn selection_spans_blocks_scrolled_past(cx: &mut TestAppContext) {
    use gpui::{ScrollDelta, ScrollEvent};

    const BLOCKS: usize = 20;

    cx.update(crate::init);
    let source = (0..BLOCKS)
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

    // Press inside the first block, then wheel-scroll to the end. The
    // blocks scrolled past are never painted while the drag is active.
    cx.simulate_mouse_down(
        point(px(0.), px(1.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    for _ in 0..BLOCKS {
        cx.simulate_event(ScrollEvent {
            position: point(px(10.), px(30.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
            ..Default::default()
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
    }

    // Release over the last visible block.
    cx.simulate_mouse_move(
        point(px(150.), px(58.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_up(
        point(px(150.), px(58.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let text = window_selected_text(cx);
    let missing = (0..BLOCKS)
        .filter(|ix| !text.contains(&format!("Paragraph{ix}")))
        .collect::<Vec<_>>();
    assert!(
        missing.is_empty(),
        "blocks scrolled past were dropped: {missing:?} in {text:?}"
    );
}

/// Source mode has the same gap to bridge as plain text: a block the
/// selection spans but that scrolled past without painting reports no
/// selection of its own, and must still be copied — with its markup.
#[gpui::test]
fn source_selection_spans_blocks_scrolled_past(cx: &mut TestAppContext) {
    use gpui::{ScrollDelta, ScrollEvent};

    const BLOCKS: usize = 20;

    cx.update(crate::init);
    let source = (0..BLOCKS)
        .map(|ix| format!("**Paragraph{ix}**"))
        .collect::<Vec<_>>()
        .join("\n\n");
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| SourceTextViewTest {
            text_view: cx.new(|cx| TextViewState::markdown(&source, cx)),
        });
        Root::new(view, window, cx)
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
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    // Jump the whole document in one go, so the blocks in between never
    // paint at all and cannot leave a stale selection behind.
    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(30.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.) * BLOCKS as f32)),
        ..Default::default()
    });
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    cx.simulate_mouse_move(
        point(px(150.), px(58.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_up(
        point(px(150.), px(58.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let text = window_selected_text(cx);
    let missing = (0..BLOCKS)
        .filter(|ix| !text.contains(&format!("**Paragraph{ix}**")))
        .collect::<Vec<_>>();
    assert!(
        missing.is_empty(),
        "blocks scrolled past were dropped or lost their markup: {missing:?} in {text:?}"
    );
}

#[gpui::test]
fn drag_back_into_anchor_view_clears_other_views(cx: &mut TestAppContext) {
    let (chat, cx) = setup(true, cx);
    let second = chat.read_with(cx, |chat, _| chat.second.clone());

    // Drag from view A down into view B: this is a cross-view selection, so
    // B paints a highlight and `selected_text` reports it.
    cx.simulate_mouse_down(
        point(px(0.), px(15.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    cx.simulate_mouse_move(
        point(px(300.), px(70.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });

    let text = second.read_with(cx, |state, _| state.selected_text());
    assert!(
        text.contains("Second message"),
        "precondition: B should be selected, got {text:?}"
    );

    // Observe B's re-render requests. A view only drops a stale highlight
    // when it is notified and repaints; this asserts the controller does
    // notify B, independently of whether the test harness happens to
    // repaint B for unrelated reasons.
    let b_notified = Rc::new(Cell::new(false));
    let _subscription = cx.update({
        let b_notified = b_notified.clone();
        move |_, cx| cx.observe(&second, move |_, _| b_notified.set(true))
    });
    b_notified.set(false);

    // Drag back up inside view A. The drag now lives entirely in A, so
    // `single_view` is Some(A) and the fast path runs. It must still notify
    // B (whose old band crossed B) so B can clear its now-stale highlight.
    //
    // We check this on the in-drag frame, not after mouse-up:
    // `TextSelection::end` notifies every selectable view, which would
    // notify B for an unrelated reason and mask the bug.
    cx.simulate_mouse_move(
        point(px(60.), px(15.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.run_until_parked();

    assert!(
        b_notified.get(),
        "view B was not notified when the drag returned to the anchor view, \
             so its stale highlight would never be repainted away",
    );
}

#[gpui::test]
fn drag_inside_dialog_still_selects_its_text(cx: &mut TestAppContext) {
    let (_, cx) = setup_modal(cx);
    let dialog_state = open_dialog_with_text(cx, "Dialog text");

    // A drag entirely within the dialog's TextView must still select (the
    // scope filter must not break in-dialog selection).
    let b = dialog_state.read_with(cx, |s, _| s.bounds());
    drag(
        cx,
        point(b.origin.x + px(1.), b.center().y),
        point(b.origin.x + b.size.width + px(80.), b.center().y),
    );

    let text = window_selected_text(cx);
    assert!(
        text.contains("Dialog text"),
        "dialog text was not selectable: {text:?}"
    );
}
