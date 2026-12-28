use super::*;

#[test]
fn geometry_produces_axis_specific_snap_points() {
    let mut state = CarouselState::new(2).with_axis(Axis::Horizontal);
    state.set_geometry(
        Bounds::new(point(px(10.), px(20.)), gpui::size(px(100.), px(40.))),
        vec![
            Bounds::new(point(px(10.), px(20.)), gpui::size(px(100.), px(40.))),
            Bounds::new(point(px(110.), px(20.)), gpui::size(px(100.), px(40.))),
        ],
    );
    assert_eq!(state.snap_target_for(0), Some(point(px(0.), px(0.))));
    assert_eq!(state.snap_target_for(1), Some(point(px(-100.), px(0.))));
    let mut vertical = CarouselState::new(2).with_axis(Axis::Vertical);
    vertical.set_geometry(
        Bounds::new(point(px(10.), px(20.)), gpui::size(px(40.), px(100.))),
        vec![
            Bounds::new(point(px(10.), px(20.)), gpui::size(px(40.), px(100.))),
            Bounds::new(point(px(10.), px(120.)), gpui::size(px(40.), px(100.))),
        ],
    );
    assert_eq!(vertical.snap_target_for(1), Some(point(px(0.), px(-100.))));

    let mut narrow = CarouselState::new(3);
    narrow.set_geometry(
        Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.))),
        vec![
            Bounds::new(point(px(0.), px(0.)), gpui::size(px(50.), px(40.))),
            Bounds::new(point(px(50.), px(0.)), gpui::size(px(50.), px(40.))),
            Bounds::new(point(px(100.), px(0.)), gpui::size(px(50.), px(40.))),
        ],
    );
    assert_eq!(narrow.snap_target_for(2), Some(point(px(-50.), px(0.))));
}

#[test]
fn nearest_index_keeps_the_first_trailing_duplicate_as_canonical() {
    let mut state = CarouselState::new(3);
    state.set_geometry(
        Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.))),
        vec![
            Bounds::new(point(px(0.), px(0.)), gpui::size(px(50.), px(40.))),
            Bounds::new(point(px(50.), px(0.)), gpui::size(px(50.), px(40.))),
            Bounds::new(point(px(100.), px(0.)), gpui::size(px(50.), px(40.))),
        ],
    );

    assert_eq!(state.snap_target_for(1), Some(point(px(-50.), px(0.))));
    assert_eq!(state.snap_target_for(2), Some(point(px(-50.), px(0.))));
    assert_eq!(state.nearest_index(point(px(-50.), px(0.))), Some(1));
}

#[gpui::test]
fn geometry_navigation_skips_duplicate_snap_points(cx: &mut TestAppContext) {
    let state = cx.update(|cx| cx.new(|_| CarouselState::new(3)));

    cx.update(|cx| {
        state.update(cx, |state, cx| {
            state.set_geometry(
                Bounds::new(point(px(0.), px(0.)), gpui::size(px(100.), px(40.))),
                vec![
                    Bounds::new(point(px(0.), px(0.)), gpui::size(px(50.), px(40.))),
                    Bounds::new(point(px(50.), px(0.)), gpui::size(px(50.), px(40.))),
                    Bounds::new(point(px(100.), px(0.)), gpui::size(px(50.), px(40.))),
                ],
            );
            state.set_selected_index(1, cx);
            assert!(!state.has_next());
            assert!(state.has_previous());

            assert!(state.select_previous(cx));
            assert_eq!(state.selected_index(), Some(0));
            assert!(state.select_next(cx));
            assert_eq!(state.selected_index(), Some(1));

            state.set_selected_index(2, cx);
            assert!(!state.has_next());
            assert!(state.select_previous(cx));
            assert_eq!(state.selected_index(), Some(0));
        });
    });
}

#[gpui::test]
fn vertical_loop_wrap_uses_the_adjacent_cycle(cx: &mut TestAppContext) {
    let state = cx.update(|cx| {
        cx.new(|_| {
            CarouselState::new(2)
                .with_axis(Axis::Vertical)
                .with_looping(true)
        })
    });

    cx.update(|cx| {
        state.update(cx, |state, cx| {
            let viewport = Bounds::new(point(px(0.), px(0.)), gpui::size(px(40.), px(100.)));
            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(0.), px(0.)), gpui::size(px(40.), px(100.))),
                    Bounds::new(point(px(0.), px(100.)), gpui::size(px(40.), px(100.))),
                ],
            );
            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(0.), px(200.)), gpui::size(px(40.), px(100.))),
                    Bounds::new(point(px(0.), px(300.)), gpui::size(px(40.), px(100.))),
                ],
            );

            assert!(state.select_previous(cx));
            assert_eq!(state.motion_target_for(1), Some(point(px(0.), px(-100.))));
            assert_eq!(
                state.settle_loop_motion(point(px(0.), px(-100.)), cx),
                Some(point(px(0.), px(-300.)))
            );
        });
    });
}

#[gpui::test]
fn loop_runway_resize_and_removal_preserve_the_visible_coordinate(cx: &mut TestAppContext) {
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

            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(200.), px(0.)), gpui::size(px(150.), px(40.))),
                    Bounds::new(point(px(350.), px(0.)), gpui::size(px(150.), px(40.))),
                ],
            );
            assert_eq!(state.loop_runway(), Some(px(300.)));
            assert!(state.is_loop_layout_transitioning());
            assert_eq!(state.scroll_handle.offset(), point(px(0.), px(0.)));

            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(300.), px(0.)), gpui::size(px(150.), px(40.))),
                    Bounds::new(point(px(450.), px(0.)), gpui::size(px(150.), px(40.))),
                ],
            );
            assert!(!state.is_loop_layout_transitioning());
            assert_eq!(state.scroll_handle.offset(), point(px(-300.), px(0.)));

            state.set_looping(false, cx);
            assert_eq!(state.loop_runway(), None);
            assert!(state.is_loop_layout_transitioning());
            assert_eq!(state.scroll_handle.offset(), point(px(0.), px(0.)));
            state.set_geometry(
                viewport,
                vec![
                    Bounds::new(point(px(0.), px(0.)), gpui::size(px(150.), px(40.))),
                    Bounds::new(point(px(150.), px(0.)), gpui::size(px(150.), px(40.))),
                ],
            );
            assert!(!state.is_loop_layout_transitioning());
        });
    });
}
