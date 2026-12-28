use super::*;

#[gpui::test]
fn trackpad_release_between_frames_does_not_bounce_in_the_middle(cx: &mut TestAppContext) {
    let handle = gpui::ListState::new(30, gpui::ListAlignment::Top, px(0.)).measure_all();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ListTest(handle)
    });
    draw(cx);
    handle.set_offset(point(px(0.), px(-400.)));
    draw(cx);
    let origin = handle.viewport_bounds().origin.y;
    // Unlike simulate_event (which may draw after each event), dispatch
    // both packets within one update to exercise native input coalescing.
    cx.update(|window, cx| {
        for (delta, phase) in [(-30., TouchPhase::Started), (0., TouchPhase::Ended)] {
            window.dispatch_event(
                gpui::PlatformInput::Scroll(ScrollEvent {
                    position: point(px(100.), px(100.)),
                    delta: ScrollDelta::Pixels(point(px(0.), px(delta))),
                    touch_phase: phase,
                    ..Default::default()
                }),
                cx,
            );
        }
    });
    draw(cx);
    assert_eq!(handle.viewport_bounds().origin.y, origin);
    assert!(handle.offset().y < px(-300.) && handle.offset().y > px(-500.));
}

#[gpui::test]
fn trackpad_direction_change_between_frames_does_not_bounce_in_the_middle(cx: &mut TestAppContext) {
    let handle = gpui::ListState::new(30, gpui::ListAlignment::Top, px(0.)).measure_all();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ListTest(handle)
    });
    draw(cx);
    handle.set_offset(point(px(0.), px(-400.)));
    draw(cx);
    let origin = handle.viewport_bounds().origin.y;
    cx.update(|window, cx| {
        for (delta, phase) in [(-30., TouchPhase::Started), (5., TouchPhase::Moved)] {
            window.dispatch_event(
                gpui::PlatformInput::Scroll(ScrollEvent {
                    position: point(px(100.), px(100.)),
                    delta: ScrollDelta::Pixels(point(px(0.), px(delta))),
                    touch_phase: phase,
                    ..Default::default()
                }),
                cx,
            );
        }
    });
    draw(cx);
    assert!(handle.offset().y < px(-300.) && handle.offset().y > px(-500.));
    assert_eq!(handle.viewport_bounds().origin.y, origin);
}

#[gpui::test]
fn disabled_and_reduced_motion_leave_the_viewport_fixed(cx: &mut TestAppContext) {
    for enabled in [false, true] {
        let mut app = cx.new_app();
        if enabled {
            app.update(|cx| cx.set_reduce_motion(true));
        }
        let handle = ScrollHandle::new();
        let (_, cx) = app.add_window_view({
            let handle = handle.clone();
            move |_, _| ScrollTest { handle, enabled }
        });
        draw(cx);
        let origin = handle.bounds().origin.y;
        scroll(cx, 100., TouchPhase::Started);
        draw(cx);
        assert_eq!(handle.bounds().origin.y, origin);
        scroll(cx, -40., TouchPhase::Moved);
        draw(cx);
        assert_eq!(handle.offset().y, px(-40.));
    }
}

#[test]
fn motion_builder_configures_tracking_and_response() {
    let motion = ScrollBounceMotion::default()
        .with_tracking(0.4)
        .with_response(Duration::from_millis(300))
        .with_max_stretch(24.);
    assert_eq!(motion.tracking(), 0.4);
    assert_eq!(motion.response(), Duration::from_millis(300));
    assert_eq!(motion.max_stretch(), Some(24.));
}

#[test]
fn grabbing_the_spring_does_not_jump() {
    let mut scroll = Physics::default();
    scroll.begin(600.);
    scroll.pull(-150.);
    scroll.release();
    scroll.step(0.08);
    let before = scroll.offset();
    scroll.begin(600.);
    assert!((scroll.offset() - before).abs() < 0.001);
    let held = scroll.offset();
    assert!(!scroll.step(0.1));
    assert_eq!(scroll.offset(), held);
}

#[test]
fn spring_has_the_same_trajectory_at_60_and_120_hz() {
    let at = |hz: usize| {
        let mut scroll = Physics::default();
        scroll.begin(600.);
        scroll.pull(180.);
        scroll.release();
        for _ in 0..hz / 4 {
            scroll.step(1. / hz as f32);
        }
        scroll.offset()
    };
    assert!((at(60) - at(120)).abs() < 0.001);
}

#[test]
fn spring_settles_without_crossing_the_boundary() {
    let mut scroll = Physics::default();
    scroll.begin(600.);
    scroll.pull(-200.);
    scroll.release();
    let mut previous = scroll.offset();
    for _ in 0..120 {
        scroll.step(1. / 120.);
        assert!(scroll.offset() >= previous && scroll.offset() <= 0.);
        previous = scroll.offset();
    }
    assert_eq!(scroll.offset(), 0.);
    assert!(scroll.suppress_momentum);
    scroll.begin(600.);
    assert!(!scroll.suppress_momentum);
}
