use super::*;

#[gpui::test]
fn horizontal_scroll_area_ignores_vertical_wheel(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_, _| HorizontalScrollAreaTest { scroll_handle }
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
        ..Default::default()
    });

    assert_eq!(scroll_handle.offset().x, px(0.));
}

#[gpui::test]
fn horizontal_scroll_area_in_list_keeps_horizontal_dominant_wheel(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let list_state = ListState::new(10, ListAlignment::Top, px(0.));
    let cx = setup_list_test(cx, &scroll_handle, &list_state, false);

    // A trackpad swipe is rarely axis-pure: horizontal dominant with a
    // small vertical component.
    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-40.), px(-10.))),
        ..Default::default()
    });

    // The area consumes the horizontal delta...
    assert_eq!(scroll_handle.offset().x, px(-40.));
    // ...and the outer list must not scroll vertically.
    let scroll_top = list_state.logical_scroll_top();
    assert_eq!((scroll_top.item_ix, scroll_top.offset_in_item), (0, px(0.)));
}

#[gpui::test]
fn horizontal_scroll_area_in_list_bubbles_vertical_dominant_wheel(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let list_state = ListState::new(10, ListAlignment::Top, px(0.));
    let cx = setup_list_test(cx, &scroll_handle, &list_state, false);

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-10.), px(-40.))),
        ..Default::default()
    });

    // Vertical dominant: the list scrolls, the area does not.
    assert_eq!(scroll_handle.offset().x, px(0.));
    let scroll_top = list_state.logical_scroll_top();
    assert_ne!((scroll_top.item_ix, scroll_top.offset_in_item), (0, px(0.)));
}

#[gpui::test]
fn horizontal_scroll_area_that_fits_bubbles_horizontal_dominant_wheel(cx: &mut TestAppContext) {
    let list_state = ListState::new(10, ListAlignment::Top, px(0.));
    let (_, cx) = cx.add_window_view({
        let list_state = list_state.clone();
        move |_, _| ListWithFittingAreaTest(list_state)
    });
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-40.), px(-10.))),
        ..Default::default()
    });
    // Nothing to scroll sideways: the list takes the swipe.
    let scroll_top = list_state.logical_scroll_top();
    assert_ne!((scroll_top.item_ix, scroll_top.offset_in_item), (0, px(0.)));
}

#[gpui::test]
fn horizontal_scroll_area_covers_viewport_after_scrolled(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let list_state = ListState::new(10, ListAlignment::Top, px(0.));
    let cx = setup_list_test(cx, &scroll_handle, &list_state, false);

    // Scroll the area to the middle, then repaint.
    scroll_handle.set_offset(point(px(-150.), px(0.)));
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });

    // Swipe over the right side of the viewport. The mask must still
    // cover it — it must not slide away with the scrolled content.
    cx.simulate_event(ScrollEvent {
        position: point(px(90.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-40.), px(-10.))),
        ..Default::default()
    });

    assert_eq!(scroll_handle.offset().x, px(-190.));
    let scroll_top = list_state.logical_scroll_top();
    assert_eq!((scroll_top.item_ix, scroll_top.offset_in_item), (0, px(0.)));
}

#[gpui::test]
fn horizontal_scroll_area_traps_wheel_at_edge(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let list_state = ListState::new(10, ListAlignment::Top, px(0.));
    let cx = setup_list_test(cx, &scroll_handle, &list_state, false);

    // Scroll the area to its right edge (300 - 100 = 200).
    scroll_handle.set_offset(point(px(-200.), px(0.)));
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-40.), px(-10.))),
        ..Default::default()
    });

    // A horizontal mask consumes even at the edge: a bubbled horizontal
    // delta would be axis-mapped onto the vertical list.
    let scroll_top = list_state.logical_scroll_top();
    assert_eq!((scroll_top.item_ix, scroll_top.offset_in_item), (0, px(0.)));
}

#[gpui::test]
fn horizontal_scroll_area_ignores_wheel_when_occluded(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let list_state = ListState::new(10, ListAlignment::Top, px(0.));
    let cx = setup_list_test(cx, &scroll_handle, &list_state, true);

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-40.), px(-10.))),
        ..Default::default()
    });

    // An overlay (dialog, context menu) occludes the area: the area
    // must not scroll underneath it.
    assert_eq!(scroll_handle.offset().x, px(0.));
}

#[gpui::test]
fn horizontal_scroll_area_uses_horizontal_wheel(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_, _| HorizontalScrollAreaTest { scroll_handle }
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-40.), px(0.))),
        ..Default::default()
    });

    assert_eq!(scroll_handle.offset().x, px(-40.));
}

#[gpui::test]
fn horizontal_scroll_area_claims_only_steps_that_move(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_, _| HorizontalScrollAreaTest { scroll_handle }
    });
    let cx: &mut VisualTestContext = cx;
    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });

    // At the left edge, a swipe toward the start has no room: no claim.
    LAST_HORIZONTAL_SCROLL_CLAIM.set(None);
    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(40.), px(0.))),
        ..Default::default()
    });
    assert!(last_horizontal_scroll_claim().is_none());

    // The overscroll only lasts until the next prepaint clamps it, and
    // `simulate_event` draws after each event, so dispatch these steps
    // within one update.
    cx.update(|window, cx| {
        let mut dispatch = |delta_x: f32| {
            window.dispatch_event(
                gpui::PlatformInput::Scroll(ScrollEvent {
                    position: point(px(10.), px(10.)),
                    delta: ScrollDelta::Pixels(point(px(delta_x), px(0.))),
                    ..Default::default()
                }),
                cx,
            );
        };

        // Reversing an overscroll without re-entering the range does not
        // move content.
        scroll_handle.set_offset(point(px(40.), px(0.)));
        dispatch(-10.);
        assert!(last_horizontal_scroll_claim().is_none());
        assert_eq!(scroll_handle.offset().x, px(30.));

        // Only the part of a step that re-enters the range counts as movement.
        dispatch(-40.);
    });
    let claim = last_horizontal_scroll_claim().expect("a moving step claims");
    assert_eq!(claim.delta_x(), px(-10.));
    assert_eq!(scroll_handle.offset().x, px(-10.));

    // Ignored input keeps the last meaningful claim intact.
    for delta in [point(px(0.), px(-40.)), point(px(-0.25), px(0.))] {
        cx.simulate_event(ScrollEvent {
            position: point(px(10.), px(10.)),
            delta: ScrollDelta::Pixels(delta),
            ..Default::default()
        });
        assert_eq!(last_horizontal_scroll_claim(), Some(claim));
    }
}

#[gpui::test]
fn vertical_mask_consumes_wheel_when_scrollable(cx: &mut TestAppContext) {
    let outer_handle = ScrollHandle::new();
    let inner_handle = ScrollHandle::new();
    let cx = setup_nested_vertical_test(cx, &outer_handle, &inner_handle, px(300.));

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
        ..Default::default()
    });

    // The inner scroller consumes the event; the outer one must not move.
    assert_eq!(inner_handle.offset().y, px(-40.));
    assert_eq!(outer_handle.offset().y, px(0.));
}

#[gpui::test]
fn vertical_mask_ignores_transient_overscroll(cx: &mut TestAppContext) {
    let outer_handle = ScrollHandle::new();
    let inner_handle = ScrollHandle::new();
    let cx = setup_nested_vertical_test(cx, &outer_handle, &inner_handle, px(300.));

    inner_handle.set_offset(point(px(0.), px(-240.)));
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });

    // Two wheel events at the edge with no redraw in between: the first
    // one leaves the inner offset beyond the edge unclamped, which must
    // not read as "room to scroll" and swallow the second event.
    for _ in 0..2 {
        cx.simulate_event(ScrollEvent {
            position: point(px(10.), px(10.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
            ..Default::default()
        });
    }

    assert_eq!(outer_handle.offset().y, px(-80.));
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
    assert_eq!(inner_handle.offset().y, px(-240.));
}

#[gpui::test]
fn vertical_mask_in_list_consumes_wheel_when_scrollable(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let list_state = ListState::new(10, ListAlignment::Top, px(0.));
    let (_, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        let list_state = list_state.clone();
        move |_, _| ListWithVerticalAreaTest {
            scroll_handle: scroll_handle.clone(),
            list_state,
        }
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
        ..Default::default()
    });

    // The inner scroller consumes the event; the list must not scroll.
    assert_eq!(scroll_handle.offset().y, px(-40.));
    let scroll_top = list_state.logical_scroll_top();
    assert_eq!((scroll_top.item_ix, scroll_top.offset_in_item), (0, px(0.)));
}

#[gpui::test]
fn vertical_wheel_scrolls_the_strip_and_then_the_parent(cx: &mut TestAppContext) {
    let (cx, strip, page) = vertical_wheel_test(cx);
    let line_height = cx.update(|window, _| window.line_height());

    wheel(cx, ScrollDelta::Lines(point(0., -1.)));
    assert_eq!(strip.offset().x, -line_height);
    assert_eq!(page.offset().y, px(0.));

    // Past the strip's end, the wheel scrolls the page.
    wheel(cx, ScrollDelta::Lines(point(0., -100.)));
    assert_eq!(strip.offset().x, px(-200.));
    assert_eq!(page.offset().y, px(0.));
    wheel(cx, ScrollDelta::Lines(point(0., -1.)));
    assert_eq!(strip.offset().x, px(-200.));
    assert!(page.offset().y < px(0.));

    // A delta that is no number does not move the strip.
    wheel(cx, ScrollDelta::Lines(point(0., f32::NAN)));
    assert_eq!(strip.offset().x, px(-200.));
}

#[gpui::test]
fn vertical_wheel_leaves_trackpads_and_horizontal_wheels_to_the_scroller(cx: &mut TestAppContext) {
    let (cx, strip, page) = vertical_wheel_test(cx);
    let line_height = cx.update(|window, _| window.line_height());

    // A vertical trackpad swipe keeps the strip's axis lock.
    wheel(cx, ScrollDelta::Pixels(point(px(0.), px(-20.))));
    assert_eq!(strip.offset().x, px(0.));
    assert_eq!(page.offset().y, px(-20.));

    // A horizontal wheel reaches the strip's own listener.
    wheel(cx, ScrollDelta::Lines(point(-1., 0.)));
    assert_eq!(strip.offset().x, -line_height);
}
