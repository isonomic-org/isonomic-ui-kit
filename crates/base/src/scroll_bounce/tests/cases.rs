use super::*;

#[gpui::test]
fn fractional_wheel_input_keeps_scrolling_deep_in_a_long_list(cx: &mut TestAppContext) {
    for delta in [-0.09_f32, 0.09] {
        let mut app = cx.new_app();
        let handle = ScrollHandle::new();
        let (_, cx) = app.add_window_view({
            let handle = handle.clone();
            move |_, _| WheelViewport(handle, px(2_000_000.))
        });
        draw(cx);
        handle.set_offset(point(px(0.), px(-1_000_000.)));
        draw(cx);
        let origin = handle.bounds().origin;
        scroll(cx, delta, TouchPhase::Started);
        scroll(cx, delta.signum() * 20., TouchPhase::Moved);
        scroll(cx, 0., TouchPhase::Ended);
        cx.executor().advance_clock(Duration::from_millis(16));
        draw(cx);
        scroll(cx, delta, TouchPhase::Moved);
        scroll(cx, 0., TouchPhase::Started);
        scroll(cx, delta.signum() * 20., TouchPhase::Moved);
        draw(cx);
        // Here each 0.09px delta rounds to 0.0625px in the stored offset.
        let expected = -1_000_000. + delta.signum() * 40.125;
        assert!((handle.offset().y.as_f32() - expected).abs() < 0.001);
        assert_eq!(handle.bounds().origin, origin);
    }
}

#[gpui::test]
fn ordinary_mouse_wheel_keeps_the_shared_viewport_undisplaced(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| WheelViewport(handle, px(600.))
    });
    draw(cx);
    let origin = handle.bounds().origin;
    cx.simulate_event(ScrollEvent {
        position: point(px(100.), px(100.)),
        delta: ScrollDelta::Lines(point(0., -100.)),
        ..Default::default()
    });
    draw(cx);
    cx.executor().advance_clock(Duration::from_millis(16));
    draw(cx);
    assert_eq!(handle.offset().y, -handle.max_offset().y);
    assert_eq!(handle.bounds().origin, origin);
}

#[gpui::test]
fn wheel_scrolling_interrupts_the_shared_return(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| WheelViewport(handle, px(600.))
    });
    draw(cx);
    let wheel = |cx: &mut VisualTestContext, dy| {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.), px(100.)),
            delta: ScrollDelta::Lines(point(0., dy)),
            ..Default::default()
        });
    };
    scroll(cx, -1000., TouchPhase::Started);
    scroll(cx, 0., TouchPhase::Ended);
    draw(cx);
    assert_eq!(handle.offset().y, -handle.max_offset().y);
    cx.executor().advance_clock(Duration::from_millis(200));
    draw(cx);
    let end = handle.offset().y;
    wheel(cx, 2.);
    assert!(
        handle.offset().y > end,
        "the new wheel input scrolls before the next frame"
    );
    draw(cx);
}

#[gpui::test]
fn the_innermost_area_takes_the_whole_gesture(cx: &mut TestAppContext) {
    let (areas, cx) = nested(cx, true);
    let inner_origin = areas.inner.bounds().origin.y;
    scroll_at(cx, 150., 0., TouchPhase::Started);
    scroll_at(cx, 150., -200., TouchPhase::Moved);
    assert_eq!(areas.inner.offset().y, px(-200.), "the inner area scrolls");
    assert_eq!(areas.outer.offset().y, px(0.), "the outer one does not");
    // At its end the inner area stretches instead of handing over.
    scroll_at(cx, 150., -200., TouchPhase::Moved);
    assert_eq!(areas.inner.offset().y, px(-300.));
    assert_eq!(areas.outer.offset().y, px(0.));
    assert!(areas.inner.bounds().origin.y < inner_origin);
    // Outside the inner area, the outer one scrolls.
    scroll_at(cx, 150., 0., TouchPhase::Ended);
    scroll_at(cx, 20., -50., TouchPhase::Moved);
    assert_eq!(areas.outer.offset().y, px(-50.));
}

#[gpui::test]
fn a_disabled_inner_area_still_keeps_its_scroll(cx: &mut TestAppContext) {
    let (areas, cx) = nested(cx, false);
    let inner_origin = areas.inner.bounds().origin.y;
    scroll_at(cx, 150., -50., TouchPhase::Moved);
    assert_eq!(areas.inner.offset().y, px(-50.), "the inner area scrolls");
    assert_eq!(areas.outer.offset().y, px(0.), "the outer one does not");
    // At its end it stops without stretching.
    scroll_at(cx, 150., -500., TouchPhase::Moved);
    assert_eq!(areas.inner.offset().y, px(-300.));
    assert_eq!(areas.inner.bounds().origin.y, inner_origin);
    assert_eq!(areas.outer.offset().y, px(0.));
}

#[gpui::test]
fn list_reverse_drag_preserves_events_before_the_next_frame(cx: &mut TestAppContext) {
    let handle = gpui::ListState::new(30, gpui::ListAlignment::Top, px(0.)).measure_all();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ListTest(handle)
    });
    draw(cx);
    scroll(cx, 100., TouchPhase::Started);
    scroll(cx, -140., TouchPhase::Moved);
    assert_eq!(handle.offset().y, px(-40.));
    scroll(cx, -10., TouchPhase::Moved);
    draw(cx);
    assert_eq!(handle.offset().y, px(-50.));
}

#[gpui::test]
fn list_stretches_only_the_distance_past_either_edge(cx: &mut TestAppContext) {
    for (start, delta, end) in [(-30., 50., 0.), (-970., -50., -1000.)] {
        let mut app = cx.new_app();
        let handle = gpui::ListState::new(30, gpui::ListAlignment::Top, px(0.)).measure_all();
        let (_, cx) = app.add_window_view({
            let handle = handle.clone();
            move |_, _| ListTest(handle)
        });
        draw(cx);
        handle.set_offset(point(px(0.), px(start)));
        draw(cx);
        let origin = handle.viewport_bounds().origin.y;
        scroll(cx, delta, TouchPhase::Started);
        draw(cx);
        assert_eq!(handle.offset().y, px(end));
        let stretch = (handle.viewport_bounds().origin.y - origin).as_f32();
        assert_eq!(stretch.signum(), delta.signum());
        // Of the 50 px input, 30 px is ordinary scrolling. Only the
        // remaining 20 px may be rubber-banded (resistance reduces it).
        assert!(stretch.abs() > 0. && stretch.abs() < 20.);
    }
}

#[gpui::test]
fn reverse_drag_consumes_stretch_before_scrolling_content(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ScrollTest {
            handle,
            enabled: true,
        }
    });
    draw(cx);
    let origin = handle.bounds().origin.y;
    assert_eq!(origin, px(20.));
    scroll(cx, 100., TouchPhase::Started);
    draw(cx);
    assert_eq!(handle.offset().y, px(0.));
    assert!(handle.bounds().origin.y > origin);
    scroll(cx, -140., TouchPhase::Moved);
    draw(cx);
    assert_eq!(handle.offset().y, px(-40.));
    assert_eq!(handle.bounds().origin.y, origin);
}

#[gpui::test]
fn touch_release_ignores_momentum_until_a_new_touch_takes_over(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ScrollTest {
            handle,
            enabled: true,
        }
    });
    draw(cx);
    let origin = handle.bounds().origin.y;
    scroll(cx, 100., TouchPhase::Started);
    draw(cx);
    assert!(handle.bounds().origin.y > origin);
    scroll(cx, 0., TouchPhase::Ended);
    draw(cx);
    let released = handle.bounds().origin.y;
    // The iOS backend emits Moved packets for momentum after finger-up.
    // Even a large inward packet must not move the logical list while
    // the returning edge owns this gesture.
    scroll(cx, -400., TouchPhase::Moved);
    draw(cx);
    assert_eq!(handle.offset().y, px(0.));
    assert!(handle.bounds().origin.y <= released);
    // A new finger-down must end suppression and take over immediately.
    scroll(cx, 0., TouchPhase::Started);
    scroll(cx, -250., TouchPhase::Moved);
    draw(cx);
    assert!(handle.offset().y < px(0.));
    assert_eq!(handle.bounds().origin.y, origin);
}

#[gpui::test]
fn phaseless_wheel_scrolls_back_right_after_bouncing(cx: &mut TestAppContext) {
    let handle = gpui::ListState::new(30, gpui::ListAlignment::Top, px(0.)).measure_all();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ListTest(handle)
    });
    draw(cx);
    handle.set_offset(point(px(0.), px(-1000.)));
    draw(cx);
    let origin = handle.viewport_bounds().origin.y;
    // Smooth-scrolling mouse drivers on macOS: precise deltas, no phase.
    scroll(cx, -50., TouchPhase::Moved);
    draw(cx);
    assert!(handle.viewport_bounds().origin.y < origin);
    scroll(cx, 200., TouchPhase::Moved);
    draw(cx);
    assert!(handle.offset().y > px(-1000.));
    assert_eq!(handle.viewport_bounds().origin.y, origin);
}

#[gpui::test]
fn phaseless_wheel_bounces_again_only_after_a_pause(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ScrollTest {
            handle,
            enabled: true,
        }
    });
    draw(cx);
    scroll(cx, 50., TouchPhase::Moved);
    draw(cx);
    let bounced = handle.bounds().origin.y;
    // Momentum after an edge hit keeps pushing outward; it must not
    // stretch further.
    scroll(cx, 50., TouchPhase::Moved);
    draw(cx);
    assert!(handle.bounds().origin.y <= bounced);
    cx.executor().advance_clock(MOMENTUM_GAP);
    scroll(cx, 50., TouchPhase::Moved);
    draw(cx);
    assert!(handle.bounds().origin.y > bounced);
    assert_eq!(handle.offset().y, px(0.));
}

#[gpui::test]
fn tiny_drag_catching_momentum_does_not_start_a_reverse_fling(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ScrollTest {
            handle,
            enabled: true,
        }
    });
    draw(cx);
    handle.set_offset(point(px(0.), px(-200.)));
    draw(cx);

    // GPUI ends the old momentum stream, then starts a drag at zero
    // displacement when a finger catches the moving content.
    scroll(cx, -60., TouchPhase::Started);
    scroll(cx, 0., TouchPhase::Ended);
    draw(cx);
    scroll(cx, -100., TouchPhase::Moved);
    draw(cx);
    scroll(cx, 0., TouchPhase::Ended);
    draw(cx);
    let before_catch = handle.offset().y;
    assert!(before_catch < px(0.));
    scroll(cx, 0., TouchPhase::Started);
    scroll(cx, 8., TouchPhase::Moved);
    scroll(cx, 0., TouchPhase::Ended);
    draw(cx);
    let stopped = handle.offset().y;
    assert_eq!(stopped, before_catch + px(8.));

    // The recognizer can synthesize a large reverse momentum packet from
    // that 8 px movement. It must not move the logical viewport.
    scroll(cx, 100., TouchPhase::Moved);
    draw(cx);
    assert_eq!(handle.offset().y, stopped);

    // A fresh gesture restores ordinary scrolling and momentum.
    scroll(cx, -20., TouchPhase::Started);
    scroll(cx, 0., TouchPhase::Ended);
    scroll(cx, -10., TouchPhase::Moved);
    draw(cx);
    assert_eq!(handle.offset().y, stopped - px(30.));
}

#[gpui::test]
fn deliberate_drag_after_catching_momentum_can_fling(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ScrollTest {
            handle,
            enabled: true,
        }
    });
    draw(cx);
    handle.set_offset(point(px(0.), px(-200.)));
    draw(cx);

    scroll(cx, 0., TouchPhase::Started);
    scroll(cx, 24., TouchPhase::Moved);
    scroll(cx, 0., TouchPhase::Ended);
    draw(cx);
    assert_eq!(handle.offset().y, px(-176.));
    scroll(cx, 40., TouchPhase::Moved);
    draw(cx);
    assert_eq!(handle.offset().y, px(-136.));
}

#[gpui::test]
fn short_catch_release_still_stretches_past_the_edge(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ScrollTest {
            handle,
            enabled: true,
        }
    });
    draw(cx);
    handle.set_offset(point(px(0.), px(-4.)));
    draw(cx);
    let origin = handle.bounds().origin.y;

    scroll(cx, 0., TouchPhase::Started);
    scroll(cx, 8., TouchPhase::Ended);
    draw(cx);
    assert_eq!(handle.offset().y, px(0.));
    assert!(handle.bounds().origin.y > origin);
}

#[test]
fn resistance_and_reverse_preserve_unconsumed_distance() {
    let mut scroll = Physics::default();
    scroll.begin(600.);
    assert_eq!(scroll.pull(100.), 0.);
    assert!(scroll.offset() > 0. && scroll.offset() < 55.);
    assert_eq!(scroll.pull(-130.), -30.);
    assert_eq!(scroll.offset(), 0.);
}

#[gpui::test]
fn diagonal_wobble_stays_with_the_stretch(cx: &mut TestAppContext) {
    let handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let handle = handle.clone();
        move |_, _| ScrollTest {
            handle,
            enabled: true,
        }
    });
    draw(cx);
    let origin = handle.bounds().origin.y;
    scroll(cx, 100., TouchPhase::Started);
    draw(cx);
    let stretched = handle.bounds().origin.y;
    assert!(stretched > origin);
    // A trackpad swipe that started vertical wobbles horizontal-dominant
    // for a packet. Dispatch within one update so the packets stay within
    // the axis lock's gesture separation.
    cx.update(|window, cx| {
        for delta in [point(px(30.), px(-20.)), point(px(0.), px(-20.))] {
            window.dispatch_event(
                gpui::PlatformInput::Scroll(ScrollEvent {
                    position: point(px(100.), px(100.)),
                    delta: ScrollDelta::Pixels(delta),
                    touch_phase: TouchPhase::Moved,
                    ..Default::default()
                }),
                cx,
            );
        }
    });
    draw(cx);
    // Both packets shrink the stretch; neither scrolls the list.
    assert!(handle.bounds().origin.y < stretched);
    assert!(handle.bounds().origin.y > origin);
    assert_eq!(handle.offset(), point(px(0.), px(0.)));
}

#[test]
fn tracking_scales_the_first_stretch() {
    let stretch = |tracking: f32| {
        let mut scroll = Physics {
            motion: ScrollBounceMotion::default().with_tracking(tracking),
            ..Physics::default()
        };
        scroll.begin(600.);
        scroll.pull(100.);
        scroll.offset()
    };
    assert!(stretch(0.3) < stretch(0.55));
    assert!(stretch(0.55) < stretch(0.8));
}

#[test]
fn response_scales_the_return_and_zero_snaps() {
    let remaining = |response: Duration| {
        let mut scroll = Physics {
            motion: ScrollBounceMotion::default().with_response(response),
            ..Physics::default()
        };
        scroll.begin(600.);
        scroll.pull(180.);
        scroll.release();
        scroll.step(0.25);
        scroll.offset()
    };
    assert!(remaining(Duration::from_secs(1)) > remaining(Duration::from_millis(524)));
    assert!(remaining(Duration::from_millis(524)) > remaining(Duration::from_millis(200)));
    assert_eq!(remaining(Duration::ZERO), 0.);
}

#[test]
fn regrabbing_a_displaced_edge_keeps_its_extent() {
    let mut scroll = Physics::default();
    scroll.begin(600.);
    scroll.pull(-150.);
    scroll.release();
    scroll.step(0.08);
    let before = scroll.offset();
    // The viewport shrank below the displacement while the edge was
    // returning. The finger still lands on the edge where it is.
    scroll.begin(40.);
    assert!((scroll.offset() - before).abs() < 0.001);
    // And a short pull inward moves the edge right away.
    scroll.pull(10.);
    assert!(scroll.offset() > before);
    assert!(scroll.offset() < before + 10.);
}

#[test]
fn a_gesture_from_rest_adopts_the_current_extent() {
    let mut scroll = Physics::default();
    scroll.begin(600.);
    scroll.begin(40.);
    scroll.pull(-100.);
    // The stretch saturates below the 40 px viewport, not the 600 px one.
    assert!(scroll.offset() > -40.);
}

#[test]
fn return_keeps_a_visible_tail_after_a_quarter_second() {
    let mut scroll = Physics {
        position: 100.,
        ..Physics::default()
    };
    assert!(scroll.step(0.25));
    // A 100 px release should still have a visible, decelerating tail
    // after 250 ms instead of snapping almost completely back by then.
    assert!(scroll.offset() > 10. && scroll.offset() < 30.);
    assert!(scroll.velocity < 0.);
}
