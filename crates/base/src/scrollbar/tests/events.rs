use super::*;

#[test]
fn hover_mode_slides_only_when_the_thumb_is_hovered() {
    let motion = ScrollbarMotion::default()
        .with_entrance(ScrollbarEntrance::Fade)
        .with_thumb_hover_entrance(ScrollbarEntrance::SlideAndFade);

    assert_eq!(
        motion.entrance_for(ScrollbarMode::Hover, false),
        ScrollbarEntrance::Fade
    );
    assert_eq!(
        motion.entrance_for(ScrollbarMode::Hover, true),
        ScrollbarEntrance::SlideAndFade
    );
    assert_eq!(
        motion.entrance_for(ScrollbarMode::Scrolling, true),
        ScrollbarEntrance::Fade
    );
}

#[test]
fn hidden_scrolling_mode_does_not_track_thumb_hover() {
    assert!(!tracks_thumb_hover(ScrollbarMode::Scrolling, false));
    assert!(tracks_thumb_hover(ScrollbarMode::Scrolling, true));
    assert!(tracks_thumb_hover(ScrollbarMode::Hover, false));
}

#[test]
fn visible_scrolling_mode_stays_visible_while_hovered() {
    assert!(!hover_keeps_visible(ScrollbarMode::Scrolling, true, false));
    assert!(hover_keeps_visible(ScrollbarMode::Scrolling, true, true));
    assert!(hover_keeps_visible(ScrollbarMode::Hover, true, false));
}

#[test]
fn visibility_translation_moves_toward_the_nearest_edge() {
    assert_eq!(
        visibility_translation(Axis::Vertical, px(16.), 0.0),
        point(px(16.), px(0.))
    );
    assert_eq!(
        visibility_translation(Axis::Horizontal, px(16.), 0.0),
        point(px(0.), px(16.))
    );
    assert_eq!(
        visibility_translation(Axis::Vertical, px(16.), 1.0),
        Point::default()
    );
}

#[test]
fn always_hover_drag_and_recent_scroll_request_visibility() {
    let now = Instant::now();
    let idle = DEFAULT_IDLE;
    assert!(wants_visible(
        ScrollbarMode::Always,
        false,
        false,
        None,
        idle,
        now
    ));
    assert!(wants_visible(
        ScrollbarMode::Hover,
        true,
        false,
        None,
        idle,
        now
    ));
    assert!(wants_visible(
        ScrollbarMode::Scrolling,
        false,
        true,
        None,
        idle,
        now
    ));
    assert!(wants_visible(
        ScrollbarMode::Scrolling,
        false,
        false,
        Some(now - idle + Duration::from_millis(1)),
        idle,
        now,
    ));
    assert!(!wants_visible(
        ScrollbarMode::Scrolling,
        false,
        false,
        Some(now - idle),
        idle,
        now,
    ));

    let mut settled = VisibilityAnimation::hidden(now - ENTER);
    settled.set_visible(
        true,
        ScrollbarEntrance::SlideAndFade,
        ENTER,
        EXIT,
        now - ENTER,
    );
    assert!(!settled.sample(now).running, "idle hold must not animate");
}

#[test]
fn leaving_hover_starts_a_fresh_idle_hold() {
    let entered_at = Instant::now();
    let left_at = entered_at + Duration::from_secs(5);
    let state = ScrollbarState::default().get();

    let hovered = state.with_hovered(Some(Axis::Vertical), entered_at);
    assert_eq!(hovered.last_scroll_time, Some(entered_at));
    let left = hovered.with_hovered(None, left_at);
    assert_eq!(left.last_scroll_time, Some(left_at));
    assert!(wants_visible(
        ScrollbarMode::Hover,
        false,
        false,
        left.last_scroll_time,
        DEFAULT_IDLE,
        left_at + DEFAULT_IDLE - Duration::from_millis(1),
    ));
}

#[gpui::test]
fn thumb_drag_reaches_content_end_when_track_includes_padding(cx: &mut TestAppContext) {
    let handle = TestHandle::new(size(px(100.), px(160.)));
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ScrollbarHarness {
            handle,
            axis: ScrollbarAxis::Vertical,
            mode: ScrollbarMode::Always,
            scroll_viewport_size: Some(size(px(100.), px(80.))),
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    cx.simulate_mouse_down(
        point(px(95.), px(20.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_move(
        point(px(95.), px(99.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_up(
        point(px(95.), px(99.)),
        MouseButton::Left,
        Modifiers::default(),
    );

    assert_eq!(handle.offset().y, px(-80.));
}

#[test]
fn explicit_viewport_bounds_override_handle_bounds() {
    let expected = Bounds::new(point(px(12.), px(24.)), size(px(240.), px(96.)));
    let scrollbar =
        Scrollbar::vertical(&TestHandle::new(size(px(240.), px(480.)))).viewport_bounds(expected);

    assert_eq!(
        scrollbar.resolved_viewport_bounds(Bounds::default()),
        expected
    );
}

#[gpui::test]
fn every_mode_expands_only_for_thumb_hover(cx: &mut TestAppContext) {
    cx.update(|cx| {
        let handle = TestHandle::new(Size::default());
        for mode in [
            ScrollbarMode::Scrolling,
            ScrollbarMode::Hover,
            ScrollbarMode::Always,
        ] {
            let scrollbar = Scrollbar::new(&handle).mode(mode);
            assert_eq!(scrollbar.style_for_normal(cx).3, px(6.));
            assert_eq!(scrollbar.style_for_hovered_bar(cx).3, px(6.));
            assert_eq!(scrollbar.style_for_hovered_thumb(cx).3, px(8.));
        }
    });
}

#[gpui::test]
fn vertical_track_click_updates_vertical_offset(cx: &mut TestAppContext) {
    let (cx, vertical) = harness(
        cx,
        ScrollbarAxis::Vertical,
        ScrollbarMode::Always,
        size(px(100.), px(500.)),
    );
    cx.simulate_click(point(px(95.), px(80.)), Modifiers::default());
    assert!(vertical.offset().y < px(0.));
    assert_eq!(vertical.offset().x, px(0.));
}

#[gpui::test]
fn horizontal_track_click_updates_horizontal_offset(cx: &mut TestAppContext) {
    let (cx, horizontal) = harness(
        cx,
        ScrollbarAxis::Horizontal,
        ScrollbarMode::Always,
        size(px(500.), px(100.)),
    );
    cx.simulate_click(point(px(80.), px(95.)), Modifiers::default());
    assert!(horizontal.offset().x < px(0.));
    assert_eq!(horizontal.offset().y, px(0.));
}

#[gpui::test]
fn hidden_hover_scrollbar_ignores_track_click(cx: &mut TestAppContext) {
    let (cx, handle) = harness(
        cx,
        ScrollbarAxis::Vertical,
        ScrollbarMode::Hover,
        size(px(100.), px(500.)),
    );
    cx.simulate_click(point(px(95.), px(80.)), Modifiers::default());
    assert_eq!(handle.offset(), Point::default());
}

#[gpui::test]
fn hidden_hover_scrollbar_ignores_thumb_drag(cx: &mut TestAppContext) {
    let (cx, handle) = harness(
        cx,
        ScrollbarAxis::Vertical,
        ScrollbarMode::Hover,
        size(px(100.), px(500.)),
    );
    cx.simulate_mouse_down(
        point(px(95.), px(20.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(
        point(px(95.), px(70.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(95.), px(70.)),
        MouseButton::Left,
        Modifiers::default(),
    );

    assert_eq!(handle.drag_starts.get(), 0);
    assert_eq!(handle.drag_ends.get(), 0);
    assert_eq!(handle.offset(), Point::default());
}

#[gpui::test]
fn hovering_reveals_scrollbar_for_track_interaction(cx: &mut TestAppContext) {
    let (cx, handle) = harness(
        cx,
        ScrollbarAxis::Vertical,
        ScrollbarMode::Hover,
        size(px(100.), px(500.)),
    );
    // Base ships no motion, so the reveal is immediate.
    cx.simulate_mouse_move(point(px(95.), px(50.)), None, Modifiers::default());
    cx.run_until_parked();

    cx.simulate_click(point(px(95.), px(80.)), Modifiers::default());
    assert!(handle.offset().y < px(0.));
}

#[gpui::test]
fn drag_notifications_are_throttled_and_deliver_the_latest_offset(cx: &mut TestAppContext) {
    let handle = TestHandle::new(size(px(100.), px(1000.)));
    let (view, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ScrollbarHarness {
            handle,
            axis: ScrollbarAxis::Vertical,
            mode: ScrollbarMode::Always,
            scroll_viewport_size: None,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let observed = Rc::new(RefCell::new(Vec::new()));
    let _subscription = cx.update(|_, cx| {
        let observed = observed.clone();
        let handle = handle.clone();
        cx.observe(&view, move |_, _| {
            observed.borrow_mut().push(handle.offset().y)
        })
    });
    let state = ScrollbarState::default();
    let now = Instant::now();
    let interval = Duration::from_secs_f64(1. / 30.);
    let mut inner = state.get().with_drag_pos(Axis::Vertical, Point::default());
    inner.last_update = now;
    state.set(inner);
    let update = |offset, elapsed, cx: &mut VisualTestContext| {
        handle.set_offset(point(px(0.), px(offset)));
        cx.update(|window, cx| {
            state.notify_drag(now + elapsed, interval, view.entity_id(), window, cx)
        });
        cx.run_until_parked();
    };
    update(-10., Duration::ZERO, cx);
    cx.executor().advance_clock(Duration::from_millis(16));
    update(-20., Duration::from_millis(16), cx);
    update(-30., Duration::from_millis(16), cx);
    // Rendering at 120 Hz must not bypass the configured 30 Hz timer.
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
    });
    cx.run_until_parked();
    assert!(observed.borrow().is_empty());
    cx.executor().advance_clock(Duration::from_millis(16));
    cx.run_until_parked();
    assert!(observed.borrow().is_empty());
    cx.executor().advance_clock(Duration::from_millis(2));
    cx.run_until_parked();
    assert_eq!(
        *observed.borrow(),
        vec![px(-30.)],
        "one trailing notification must see the newest offset even when movement stops"
    );

    // A second burst gets its own interval, and release invalidates its timer.
    let next = state.get().last_update;
    handle.set_offset(point(px(0.), px(-40.)));
    cx.update(|window, cx| state.notify_drag(next, interval, view.entity_id(), window, cx));
    cx.run_until_parked();
    state.set(state.get().with_unset_drag_pos(Instant::now()));
    handle.set_offset(point(px(0.), px(-50.)));
    cx.update(|_, cx| cx.notify(view.entity_id()));
    assert_eq!(*observed.borrow(), vec![px(-30.), px(-50.)]);
    cx.executor().advance_clock(interval);
    cx.run_until_parked();
    assert_eq!(
        *observed.borrow(),
        vec![px(-30.), px(-50.)],
        "release must not leave a stale trailing notification"
    );
}

#[gpui::test]
fn touch_thumb_drag_moves_down_and_cancel_releases_handle(cx: &mut TestAppContext) {
    let (cx, handle) = harness(
        cx,
        ScrollbarAxis::Vertical,
        ScrollbarMode::Always,
        size(px(100.), px(500.)),
    );
    let start_position = point(px(95.), px(20.));
    for (phase, position) in [
        (TouchPhase::Started, start_position),
        (TouchPhase::Moved, point(px(95.), px(45.))),
        (TouchPhase::Cancelled, point(px(95.), px(45.))),
    ] {
        cx.simulate_event(TouchDragEvent {
            phase,
            start_position,
            position,
        });
    }
    assert!(
        handle.offset().y < px(0.),
        "thumb down must scroll toward later content"
    );
    assert_eq!(handle.offset().x, px(0.));
    assert_eq!(handle.drag_starts.get(), 1);
    assert_eq!(handle.drag_ends.get(), 1);
}

#[gpui::test]
fn thumb_drag_notifies_handle_start_and_end(cx: &mut TestAppContext) {
    let (cx, handle) = harness(
        cx,
        ScrollbarAxis::Vertical,
        ScrollbarMode::Always,
        size(px(100.), px(500.)),
    );
    cx.simulate_mouse_down(
        point(px(95.), px(20.)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(
        point(px(95.), px(70.)),
        Some(MouseButton::Left),
        Modifiers::default(),
    );
    cx.simulate_mouse_up(
        point(px(95.), px(70.)),
        MouseButton::Left,
        Modifiers::default(),
    );

    assert_eq!(handle.drag_starts.get(), 1);
    assert_eq!(handle.drag_ends.get(), 1);
}
