use super::*;

#[test]
fn constructors_and_programmatic_setters_clamp_without_events() {
    let state = CarouselState::new(3)
        .with_selected_index(99)
        .with_axis(Axis::Vertical)
        .with_looping(true);
    assert_eq!(state.item_count(), 3);
    assert_eq!(state.selected_index(), Some(2));
    assert_eq!(state.axis(), Axis::Vertical);
    assert!(state.is_looping());
    assert!(state.has_previous());
    assert!(state.has_next());

    let empty = CarouselState::new(0);
    assert_eq!(empty.selected_index(), None);
    assert!(!empty.has_previous());
    assert!(!empty.has_next());
}

#[gpui::test]
fn user_navigation_emits_once_and_programmatic_changes_stay_silent(cx: &mut TestAppContext) {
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
            assert!(state.select_next(cx));
            assert!(!state.select_index(1, cx));
            assert!(!state.select_index(99, cx));
            state.set_selected_index(2, cx);
            state.set_axis(Axis::Vertical, cx);
            state.set_looping(true, cx);
        });
    });

    assert_eq!(events.borrow().as_slice(), &[1]);
    assert_eq!(
        state.read_with(cx, |state, _| state.selected_index()),
        Some(2)
    );
    assert_eq!(state.read_with(cx, |state, _| state.axis()), Axis::Vertical);
    assert!(state.read_with(cx, |state, _| state.is_looping()));

    let empty = cx.update(|cx| cx.new(|_| CarouselState::new(0)));
    cx.update(|cx| {
        empty.update(cx, |state, cx| {
            state.set_item_count(2, cx);
            state.set_selected_index(99, cx);
        });
    });
    assert_eq!(
        empty.read_with(cx, |state, _| state.selected_index()),
        Some(1)
    );
}

#[gpui::test]
fn pointer_drag_locks_to_the_primary_axis(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(3)));

    cx.update(|cx| {
        state.update(cx, |state, cx| {
            assert!(state.begin_drag(point(px(0.), px(0.)), cx));
            assert!(!state.update_drag(point(px(1.), px(1.)), cx));
            assert!(state.is_interacting());
            assert!(!state.is_pointer_drag_locked());
            assert!(!state.update_drag(point(px(4.), px(20.)), cx));
            assert!(!state.is_interacting());
            assert!(state.should_suppress_pointer_click());
            assert!(!state.finish_drag(cx));
            assert!(!state.should_suppress_pointer_click());

            assert!(state.begin_drag(point(px(0.), px(0.)), cx));
            assert!(state.update_drag(point(px(20.), px(4.)), cx));
            assert!(state.is_interacting());
            assert!(state.is_pointer_drag_locked());
            state.finish_drag(cx);
            assert!(!state.is_interacting());
        });
    });
}

#[gpui::test]
fn finishing_a_drag_keeps_the_offset_as_the_snap_animation_origin(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(2)));

    cx.update(|cx| {
        state.update(cx, |state, cx| {
            state.set_geometry(
                Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.))),
                vec![
                    Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.))),
                    Bounds::new(point(px(100.), px(0.)), gpui::size(px(100.), px(40.))),
                ],
            );
            assert!(state.begin_drag(point(px(0.), px(0.)), cx));
            state.scroll_handle.set_offset(point(px(-60.), px(0.)));
            assert!(state.finish_drag(cx));
            assert_eq!(state.selected_index(), Some(1));
            assert_eq!(state.scroll_handle.offset(), point(px(-60.), px(0.)));
        });
    });
}

#[gpui::test]
fn looping_boundaries_emit_one_event_and_advance_motion_revision(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(2).with_looping(true)));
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
            assert!(state.select_previous(cx));
            assert_eq!(state.selected_index(), Some(1));
            assert_eq!(state.motion_revision(), 1);
            assert!(state.select_next(cx));
            assert_eq!(state.selected_index(), Some(0));
            assert_eq!(state.motion_revision(), 2);
        });
    });
    assert_eq!(events.borrow().as_slice(), &[1, 0]);
}

#[gpui::test]
fn looping_uses_adjacent_cycle_targets_and_rebases_without_an_extra_event(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(2).with_looping(true)));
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
            let viewport = Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.)));
            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.))),
                    Bounds::new(point(px(100.), px(0.)), gpui::size(px(100.), px(40.))),
                ],
            );
            assert_eq!(state.loop_runway(), Some(px(200.)));

            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(200.), px(0.)), gpui::size(px(100.), px(40.))),
                    Bounds::new(point(px(300.), px(0.)), gpui::size(px(100.), px(40.))),
                ],
            );
            assert_eq!(state.scroll_handle.offset(), point(px(-200.), px(0.)));

            assert!(state.select_previous(cx));
            assert_eq!(state.selected_index(), Some(1));
            let previous_target = state.motion_target_for(1).unwrap();
            assert_eq!(previous_target, point(px(-100.), px(0.)));
            assert_eq!(previous_target.x - state.scroll_handle.offset().x, px(100.));
            assert_eq!(
                state.settle_loop_motion(previous_target, cx),
                Some(point(px(-300.), px(0.)))
            );

            assert!(state.select_next(cx));
            assert_eq!(state.selected_index(), Some(0));
            let next_target = state.motion_target_for(0).unwrap();
            assert_eq!(next_target, point(px(-400.), px(0.)));
            assert_eq!(next_target.x - state.scroll_handle.offset().x, px(-100.));
            assert_eq!(
                state.settle_loop_motion(next_target, cx),
                Some(point(px(-200.), px(0.)))
            );
        });
    });

    assert_eq!(events.borrow().as_slice(), &[1, 0]);
}

#[gpui::test]
fn programmatic_loop_wrap_uses_the_adjacent_cycle_without_emitting(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(2).with_looping(true)));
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

            state.set_selected_index(1, cx);
            state
                .scroll_handle
                .set_offset(state.snap_target_for(1).unwrap());
            state.set_selected_index(0, cx);

            assert_eq!(state.selected_index(), Some(0));
            assert_eq!(state.motion_target_for(0), Some(point(px(-400.), px(0.))));
            assert_eq!(
                state.settle_loop_motion(point(px(-400.), px(0.)), cx),
                Some(point(px(-200.), px(0.)))
            );
        });
    });

    assert!(events.borrow().is_empty());
}

#[gpui::test]
fn laying_out_the_runway_normalizes_an_active_drag_snapshot(cx: &mut TestAppContext) {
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
            assert!(state.begin_drag(point(px(0.), px(0.)), cx));
            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(200.), px(0.)), gpui::size(px(100.), px(40.))),
                    Bounds::new(point(px(300.), px(0.)), gpui::size(px(100.), px(40.))),
                ],
            );

            assert_eq!(state.scroll_handle.offset(), point(px(-200.), px(0.)));
            assert_eq!(
                state.pointer_gesture.map(|gesture| gesture.start_offset),
                Some(point(px(-200.), px(0.)))
            );
        });
    });
}
