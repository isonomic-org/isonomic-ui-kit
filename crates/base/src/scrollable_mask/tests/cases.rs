use super::*;

#[test]
fn corner_notch_paths_stay_inside_their_corner_squares() {
    let width = px(200.);
    let height = px(100.);
    let radius = px(8.);
    let cases = [
        ("top left", point(px(0.), px(0.)), 1., 1.),
        ("top right", point(width, px(0.)), -1., 1.),
        ("bottom right", point(width, height), -1., -1.),
        ("bottom left", point(px(0.), height), 1., -1.),
    ];
    for (name, corner, x_dir, y_dir) in cases {
        let path = corner_notch_path(corner, x_dir, y_dir, radius).expect("the notch tessellates");
        let bounds = path.bounds;
        // Curve tessellation may inset fractionally; one pixel of slack.
        let tolerance = 1.0;
        assert!(
            (f32::from(bounds.size.width) - f32::from(radius)).abs() <= tolerance
                && (f32::from(bounds.size.height) - f32::from(radius)).abs() <= tolerance,
            "{name}: notch size {:?} must stay a {radius:?} square",
            bounds.size,
        );
        let expected_origin = point(
            if x_dir > 0. {
                corner.x
            } else {
                corner.x - radius
            },
            if y_dir > 0. {
                corner.y
            } else {
                corner.y - radius
            },
        );
        assert!(
            (f32::from(bounds.origin.x) - f32::from(expected_origin.x)).abs() <= tolerance
                && (f32::from(bounds.origin.y) - f32::from(expected_origin.y)).abs() <= tolerance,
            "{name}: notch bounds {bounds:?} must anchor at the frame corner",
        );
    }
}

#[gpui::test]
fn vertical_mask_contains_wheel_inside_the_list(cx: &mut TestAppContext) {
    let outer_handle = ScrollHandle::new();
    // A large overdraw measures every row up front, so the mask sees the
    // full content height.
    let list_state = ListState::new(10, ListAlignment::Top, px(1000.));
    let cx = setup_vertical_mask_test(cx, &outer_handle, &list_state);

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
        ..Default::default()
    });

    // The inner list consumes the wheel; the ancestor must not move.
    assert_eq!(list_state.scroll_px_offset_for_scrollbar().y, px(-40.));
    assert_eq!(outer_handle.offset().y, px(0.));
}

#[gpui::test]
fn vertical_mask_chains_to_the_ancestor_at_the_edge(cx: &mut TestAppContext) {
    let outer_handle = ScrollHandle::new();
    let list_state = ListState::new(10, ListAlignment::Top, px(1000.));
    // Start the inner list at its bottom edge (400 - 80 = 320).
    list_state.scroll_to(gpui::ListOffset {
        item_ix: 8,
        offset_in_item: px(0.),
    });
    let cx = setup_vertical_mask_test(cx, &outer_handle, &list_state);

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
        ..Default::default()
    });

    // At the edge the mask lets the event bubble to the ancestor.
    assert_eq!(list_state.scroll_px_offset_for_scrollbar().y, px(-320.));
    assert_eq!(outer_handle.offset().y, px(-40.));
}

#[gpui::test]
fn horizontal_mask_keeps_axis_lock_within_a_gesture(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let cx = setup_horizontal_area_test(cx, &scroll_handle);

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-40.), px(-10.))),
        ..Default::default()
    });
    assert_eq!(scroll_handle.offset().x, px(-40.));

    // Same gesture, now leaning vertical but under the unlock ratio: the
    // lock holds and the horizontal offset keeps moving. Comparing this
    // event alone would zero `delta.x` and stall the scroller at -40.
    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-10.), px(-15.))),
        ..Default::default()
    });
    assert_eq!(scroll_handle.offset().x, px(-50.));
}

#[gpui::test]
fn horizontal_mask_releases_axis_lock_on_a_strong_turn(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let cx = setup_horizontal_area_test(cx, &scroll_handle);

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-40.), px(-10.))),
        ..Default::default()
    });
    assert_eq!(scroll_handle.offset().x, px(-40.));

    // Past the unlock ratio the gesture is no longer horizontal, so the
    // event stops driving this scroller.
    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(-10.), px(-25.))),
        ..Default::default()
    });
    assert_eq!(scroll_handle.offset().x, px(-40.));
}

#[gpui::test]
fn vertical_mask_hands_off_to_parent_at_edge(cx: &mut TestAppContext) {
    let outer_handle = ScrollHandle::new();
    let inner_handle = ScrollHandle::new();
    let cx = setup_nested_vertical_test(cx, &outer_handle, &inner_handle, px(300.));

    // Scroll the inner element to its bottom edge (300 - 60 = 240).
    inner_handle.set_offset(point(px(0.), px(-240.)));
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
        ..Default::default()
    });

    // At the edge the event bubbles: the outer scroller takes over.
    assert_eq!(outer_handle.offset().y, px(-40.));
    // The inner offset is clamped back to the edge on the next prepaint.
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
    assert_eq!(inner_handle.offset().y, px(-240.));
}

#[gpui::test]
fn vertical_mask_bubbles_when_no_overflow(cx: &mut TestAppContext) {
    let outer_handle = ScrollHandle::new();
    let inner_handle = ScrollHandle::new();
    // Inner content (40) fits its 60px viewport: nothing to scroll.
    let cx = setup_nested_vertical_test(cx, &outer_handle, &inner_handle, px(40.));

    cx.simulate_event(ScrollEvent {
        position: point(px(10.), px(10.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-40.))),
        ..Default::default()
    });

    assert_eq!(outer_handle.offset().y, px(-40.));
    cx.update(|window, cx| {
        _ = window.draw(cx);
    });
    assert_eq!(inner_handle.offset().y, px(0.));
}
