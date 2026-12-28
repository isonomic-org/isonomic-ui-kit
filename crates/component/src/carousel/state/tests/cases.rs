use super::*;

#[gpui::test]
fn non_looping_navigation_stops_at_both_boundaries(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(3)));
    let events = Rc::new(RefCell::new(Vec::new()));
    let _subscription = cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &CarouselEvent, _| {
            let CarouselEvent::Change(index) = event;
            events.borrow_mut().push(*index);
        })
    });

    cx.update(|cx| {
        state.update(cx, |state, cx| {
            assert!(!state.select_previous(cx));
            assert!(!state.select_first(cx));
            assert!(state.select_last(cx));
            assert!(!state.select_next(cx));
            assert!(!state.select_last(cx));
        });
    });

    assert_eq!(events.borrow().as_slice(), &[2]);
}

#[gpui::test]
fn user_navigation_invalidates_an_active_trackpad_gesture(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(3)));
    let events = Rc::new(RefCell::new(Vec::new()));
    let _subscription = cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &CarouselEvent, _| {
            let CarouselEvent::Change(index) = event;
            events.borrow_mut().push(*index);
        })
    });

    cx.update(|cx| {
        state.update(cx, |state, cx| {
            state.handle_scroll_delta(Axis::Horizontal, px(-20.), TouchPhase::Started, cx);
            assert!(state.is_interacting());
            assert!(state.select_next(cx));
            assert!(!state.is_interacting());
            assert!(!state.handle_scroll_delta(Axis::Horizontal, px(-20.), TouchPhase::Moved, cx,));
            assert!(!state.is_interacting());
            assert!(state.ignore_scroll_until_quiet);
        });
    });

    cx.run_until_parked();
    cx.executor().advance_clock(SCROLL_EVENT_SEPARATION);
    cx.run_until_parked();

    cx.update(|cx| {
        state.update(cx, |state, cx| {
            assert!(!state.ignore_scroll_until_quiet);
            assert!(!state.handle_scroll_delta(Axis::Horizontal, px(-20.), TouchPhase::Moved, cx,));
            assert!(state.is_interacting());
            assert!(!state.finish_scroll(true, cx));
            assert!(!state.is_interacting());

            assert!(!state.handle_scroll_delta(
                Axis::Horizontal,
                px(-20.),
                TouchPhase::Started,
                cx,
            ));
            assert!(state.is_interacting());
            assert!(!state.finish_scroll(true, cx));
            assert!(!state.is_interacting());
        });
    });

    assert_eq!(events.borrow().as_slice(), &[1]);
}

#[gpui::test]
fn moved_only_trackpad_gesture_settles_after_the_quiet_period(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(2)));
    let events = Rc::new(RefCell::new(Vec::new()));
    let _subscription = cx.update(|cx| {
        let events = events.clone();
        cx.subscribe(&state, move |_, event: &CarouselEvent, _| {
            let CarouselEvent::Change(index) = event;
            events.borrow_mut().push(*index);
        })
    });

    cx.update(|cx| {
        state.update(cx, |state, cx| {
            state.set_geometry(
                Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.))),
                vec![
                    Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.))),
                    Bounds::new(point(px(100.), px(0.)), gpui::size(px(100.), px(40.))),
                ],
            );
            state.handle_scroll_delta(Axis::Horizontal, px(-60.), TouchPhase::Moved, cx);
            state.scroll_handle.set_offset(point(px(-60.), px(0.)));
            assert!(state.is_interacting());
        });
    });

    cx.run_until_parked();
    cx.executor().advance_clock(SCROLL_EVENT_SEPARATION);
    cx.run_until_parked();

    assert_eq!(
        state.read_with(cx, |state, _| state.selected_index()),
        Some(1)
    );
    assert!(!state.read_with(cx, |state, _| state.is_interacting()));
    assert_eq!(events.borrow().as_slice(), &[1]);
}

#[gpui::test]
fn invalid_boundary_navigation_still_cancels_the_active_gesture(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(2)));

    cx.update(|cx| {
        state.update(cx, |state, cx| {
            state.handle_scroll_delta(Axis::Horizontal, px(20.), TouchPhase::Started, cx);
            assert!(state.is_interacting());
            assert!(!state.select_previous(cx));
            assert!(!state.is_interacting());
            assert!(!state.handle_scroll_delta(Axis::Horizontal, px(20.), TouchPhase::Moved, cx,));
            assert!(!state.finish_scroll(false, cx));

            assert!(state.select_last(cx));
            state.handle_scroll_delta(Axis::Horizontal, px(-20.), TouchPhase::Started, cx);
            assert!(state.is_interacting());
            assert!(!state.select_next(cx));
            assert!(!state.is_interacting());
            assert!(!state.finish_scroll(false, cx));
        });
    });
}

#[gpui::test]
fn unequal_items_keep_the_requested_direction_across_a_loop_boundary(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(2).with_looping(true)));

    cx.update(|cx| {
        state.update(cx, |state, cx| {
            let viewport = Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.)));
            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(0.), px(0.)), gpui::size(px(80.), px(40.))),
                    Bounds::new(point(px(96.), px(0.)), gpui::size(px(200.), px(40.))),
                ],
            );
            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(328.), px(0.)), gpui::size(px(80.), px(40.))),
                    Bounds::new(point(px(424.), px(0.)), gpui::size(px(200.), px(40.))),
                ],
            );

            state.set_selected_index(1, cx);
            state.scroll_handle.set_offset(point(px(-424.), px(0.)));
            assert!(state.select_next(cx));
            assert_eq!(state.motion_target_for(0), Some(point(px(-640.), px(0.))));
            assert_eq!(
                state.settle_loop_motion(point(px(-640.), px(0.)), cx),
                Some(point(px(-328.), px(0.)))
            );

            assert!(state.select_previous(cx));
            assert_eq!(state.motion_target_for(1), Some(point(px(-112.), px(0.))));
        });
    });
}

#[gpui::test]
fn active_loop_gesture_rebases_before_reaching_a_runway_edge(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(2).with_looping(true)));

    cx.update(|cx| {
        state.update(cx, |state, cx| {
            let viewport = Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.)));
            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.))),
                    Bounds::new(point(px(100.), px(0.)), gpui::size(px(100.), px(40.))),
                ],
            );
            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(200.), px(0.)), gpui::size(px(100.), px(40.))),
                    Bounds::new(point(px(300.), px(0.)), gpui::size(px(100.), px(40.))),
                ],
            );

            assert!(state.begin_drag(point(px(0.), px(0.)), cx));
            state.scroll_handle.set_offset(point(px(-420.), px(0.)));
            assert!(state.normalize_loop_coordinate());
            assert_eq!(state.scroll_handle.offset(), point(px(-220.), px(0.)));
            assert_eq!(
                state.pointer_gesture.map(|gesture| gesture.start_offset),
                Some(point(px(0.), px(0.)))
            );

            assert_eq!(state.nearest_index(point(px(-110.), px(0.))), Some(1));
            assert_eq!(state.nearest_index(point(px(-390.), px(0.))), Some(0));
        });
    });
}

#[test]
fn looping_falls_back_when_one_cycle_cannot_cover_the_viewport() {
    let mut state = CarouselState::new(2).with_looping(true);
    state.set_geometry(
        Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.))),
        vec![
            Bounds::new(point(px(0.), px(0.)), gpui::size(px(40.), px(40.))),
            Bounds::new(point(px(40.), px(0.)), gpui::size(px(40.), px(40.))),
        ],
    );

    assert_eq!(state.loop_runway(), None);
    assert_eq!(state.loop_item_offset(0), Point::default());
    assert!(!state.has_previous());
    assert!(!state.has_next());

    state.selected_index = Some(1);
    assert!(!state.has_previous());
    assert!(!state.has_next());
}

#[test]
fn loop_runway_accounts_for_the_track_gap_and_content_inset() {
    let mut state = CarouselState::new(2).with_looping(true);
    let viewport = Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.)));
    state.set_geometry(
        viewport,
        vec![
            Bounds::new(point(px(16.), px(0.)), gpui::size(px(100.), px(40.))),
            Bounds::new(point(px(132.), px(0.)), gpui::size(px(100.), px(40.))),
        ],
    );

    assert_eq!(state.loop_runway(), Some(px(232.)));
    state.set_geometry(
        viewport,
        vec![
            Bounds::new(point(px(264.), px(0.)), gpui::size(px(100.), px(40.))),
            Bounds::new(point(px(380.), px(0.)), gpui::size(px(100.), px(40.))),
        ],
    );
    assert_eq!(state.scroll_handle.offset(), point(px(-248.), px(0.)));
    assert_eq!(state.snap_target_for(0), Some(point(px(-248.), px(0.))));
    assert_eq!(state.snap_target_for(1), Some(point(px(-364.), px(0.))));
}
