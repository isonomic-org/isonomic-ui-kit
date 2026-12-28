use super::*;

#[gpui::test]
fn group_callback_overrides_child_callback(cx: &mut TestAppContext) {
    let (cx, child_clicks, group_clicks) = harness(cx, true, false);
    let position = cx.debug_bounds("first-tab").unwrap().center();
    cx.simulate_click(position, Modifiers::default());
    assert_eq!(child_clicks.get(), 0);
    assert_eq!(group_clicks.get(), 1);
}

#[gpui::test]
fn child_callback_is_preserved_without_group_callback(cx: &mut TestAppContext) {
    let (cx, child_clicks, group_clicks) = harness(cx, false, false);
    let position = cx.debug_bounds("first-tab").unwrap().center();
    cx.simulate_click(position, Modifiers::default());
    assert_eq!(child_clicks.get(), 1);
    assert_eq!(group_clicks.get(), 0);
}

#[gpui::test]
fn overflow_menu_runs_the_tab_callback_without_a_bar_callback(cx: &mut TestAppContext) {
    assert_eq!(
        choose_first_menu_item(false, |cx| cx.simulate_keystrokes("down enter"), cx).0,
        vec!["tab First".to_string()]
    );
}

#[gpui::test]
fn overflow_menu_prefers_the_bar_callback(cx: &mut TestAppContext) {
    assert_eq!(
        choose_first_menu_item(true, |cx| cx.simulate_keystrokes("down enter"), cx).0,
        vec!["bar 0".to_string()]
    );
}

#[gpui::test]
fn prefix_content_and_suffix_keep_their_order(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let (_, cx) = cx.add_window_view(|_, _| ContentHarness);
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let prefix = cx.debug_bounds("tab-prefix").unwrap();
    let child = cx.debug_bounds("tab-child").unwrap();
    let suffix = cx.debug_bounds("tab-suffix").unwrap();
    assert!(prefix.origin.x < child.origin.x);
    assert!(child.origin.x < suffix.origin.x);
    assert!(prefix.size.width > px(0.));
    assert!(child.size.width > px(0.));
    assert!(suffix.size.width > px(0.));
}

#[gpui::test]
fn tabs_start_from_the_right_in_rtl(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::theme::init(cx);
        isonomic_ui_base::LayoutDirection::Rtl.set_global(cx);
    });
    for suffix in [false, true] {
        let (_, cx) = cx.add_window_view(|_, _| DirectionHarness { suffix });
        cx.update(|window, cx| window.draw(cx).clear(cx));

        let first = cx.debug_bounds("rtl-tab-0").unwrap();
        let second = cx.debug_bounds("rtl-tab-1").unwrap();
        assert!(second.right() < first.left(), "suffix: {suffix}");
        // The first tab sits against the start (right) edge of the bar.
        assert!(first.right() > px(360.), "suffix: {suffix}");
        if suffix {
            let suffix = cx.debug_bounds("rtl-suffix").unwrap();
            assert!(suffix.right() < second.left());
        }
    }
}

#[gpui::test]
fn scrolling_to_a_tab_uses_logical_tab_indices(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let scroll_handle = ScrollHandle::new();
    let (_, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_, _| ScrollHarness { scroll_handle }
    });

    draw(cx);
    draw(cx);
    assert_eq!(scroll_handle.offset().x, px(0.));
    scroll_handle.scroll_to_item(4);
    draw(cx);
    draw(cx);

    let viewport = scroll_handle.bounds();
    let last_tab = cx.debug_bounds("tab-4").unwrap();
    assert!(
        last_tab.left() >= viewport.left(),
        "last tab {last_tab:?} is left of viewport {viewport:?}, offset {:?}",
        scroll_handle.offset()
    );
    assert!(
        last_tab.right() <= viewport.right(),
        "last tab {last_tab:?} is right of viewport {viewport:?}, offset {:?}",
        scroll_handle.offset()
    );
    assert_eq!(scroll_handle.children_count(), 6);
}

#[gpui::test]
fn scrolling_to_a_new_tab_preserves_the_explicit_target(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let scroll_handle = ScrollHandle::new();
    let (view, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_, _| DynamicScrollHarness {
            scroll_handle,
            menu: true,
            size: Size::default(),
            tabs: 4,
            selected_index: 3,
        }
    });

    draw(cx);
    draw(cx);

    view.update(cx, |view, cx| {
        view.tabs = 5;
        view.selected_index = 4;
        view.scroll_handle.scroll_to_item(4);
        cx.notify();
    });
    draw(cx);

    let viewport = scroll_handle.bounds();
    let last_tab = cx.debug_bounds("dynamic-tab-4").unwrap();
    assert!(last_tab.left() >= viewport.left());
    assert!(last_tab.right() <= viewport.right());
    assert_eq!(scroll_handle.children_count(), 6);
}

#[gpui::test]
fn scrolling_to_a_new_tab_preserves_bar_padding(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    for (size, padding) in [
        (Size::XSmall, px(2.)),
        (Size::Small, px(3.)),
        (Size::Medium, px(4.)),
        (Size::Large, px(4.)),
    ] {
        let scroll_handle = ScrollHandle::new();
        let (view, cx) = cx.add_window_view({
            let scroll_handle = scroll_handle.clone();
            move |_, _| DynamicScrollHarness {
                scroll_handle,
                menu: false,
                size,
                tabs: 4,
                selected_index: 0,
            }
        });
        draw(cx);
        draw(cx);
        view.update(cx, |view, cx| {
            view.tabs = 5;
            view.scroll_handle.scroll_to_item(4);
            cx.notify();
        });
        draw(cx);
        draw(cx);
        let bar = cx.debug_bounds("dynamic-bar").unwrap();
        let last_tab = cx.debug_bounds("dynamic-tab-4").unwrap();
        assert_eq!(
            bar.right() - last_tab.right(),
            padding,
            "right padding for {size:?}"
        );
        scroll_handle.scroll_to_item(0);
        draw(cx);
        draw(cx);
        let first_tab = cx.debug_bounds("dynamic-tab-0").unwrap();
        assert_eq!(
            first_tab.left() - bar.left(),
            padding,
            "left padding for {size:?}"
        );
        assert_eq!(scroll_handle.children_count(), 5);
    }
}

#[gpui::test]
fn closing_an_unselected_trailing_tab_preserves_manual_scrolling(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let scroll_handle = ScrollHandle::new();
    let (view, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_, _| ManualScrollHarness {
            scroll_handle,
            tabs: 6,
            selected_index: 0,
            label: "old",
            top: px(0.),
        }
    });

    draw(cx);
    scroll_handle.set_offset(gpui::point(px(-100.), px(0.)));
    draw(cx);
    assert_eq!(scroll_handle.offset().x, px(-100.));

    view.update(cx, |view, cx| {
        view.tabs = 5;
        cx.notify();
    });
    draw(cx);

    assert_eq!(scroll_handle.offset().x, px(-100.));
}

#[gpui::test]
fn changing_selection_does_not_move_manual_scrolling(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let scroll_handle = ScrollHandle::new();
    let (view, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_, _| ManualScrollHarness {
            scroll_handle,
            tabs: 6,
            selected_index: 0,
            label: "old",
            top: px(0.),
        }
    });

    draw(cx);
    scroll_handle.set_offset(gpui::point(px(-100.), px(0.)));
    draw(cx);

    view.update(cx, |view, cx| {
        view.selected_index = 5;
        cx.notify();
    });
    draw(cx);

    assert_eq!(scroll_handle.offset().x, px(-100.));
}

#[gpui::test]
fn changing_tab_labels_does_not_move_manual_scrolling(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let scroll_handle = ScrollHandle::new();
    let (view, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_, _| ManualScrollHarness {
            scroll_handle,
            tabs: 6,
            selected_index: 0,
            label: "old",
            top: px(0.),
        }
    });

    draw(cx);
    scroll_handle.set_offset(gpui::point(px(-100.), px(0.)));
    draw(cx);

    view.update(cx, |view, cx| {
        view.label = "new";
        cx.notify();
    });
    draw(cx);

    assert_eq!(scroll_handle.offset().x, px(-100.));
}

#[gpui::test]
fn moving_the_tab_bar_preserves_manual_scrolling(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let scroll_handle = ScrollHandle::new();
    let (view, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_, _| ManualScrollHarness {
            scroll_handle,
            tabs: 6,
            selected_index: 0,
            label: "old",
            top: px(0.),
        }
    });

    draw(cx);
    scroll_handle.set_offset(gpui::point(px(-100.), px(0.)));
    draw(cx);
    assert_eq!(scroll_handle.offset().x, px(-100.));
    let viewport_size = scroll_handle.bounds().size;

    view.update(cx, |view, cx| {
        view.top = px(20.);
        cx.notify();
    });
    draw(cx);

    assert_eq!(scroll_handle.bounds().size, viewport_size);
    assert_eq!(scroll_handle.offset().x, px(-100.));
}

#[gpui::test]
fn flex_tabs_share_the_available_width(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    for variant in [
        TabVariant::Tab,
        TabVariant::Outline,
        TabVariant::Segmented,
        TabVariant::Pill,
        TabVariant::Underline,
    ] {
        let (_, cx) = cx.add_window_view(move |_, _| FlexHarness { variant });
        draw(cx);
        draw(cx);

        let bar = cx.debug_bounds("flex-bar").unwrap();
        let first = cx.debug_bounds("flex-tab-0").unwrap();
        let second = cx.debug_bounds("flex-tab-1").unwrap();
        assert_eq!(first.size.width, second.size.width, "{variant:?}");
        // Only the bar's own padding may remain on either side.
        assert_eq!(
            first.left() - bar.left(),
            bar.right() - second.right(),
            "{variant:?}"
        );
        assert!(
            bar.right() - second.right() <= px(4.),
            "{variant:?}: tabs end at {:?} but the bar ends at {:?}",
            second.right(),
            bar.right()
        );
    }
}

#[gpui::test]
fn reveal_animates_and_yields_to_manual_scrolling(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let cx = click_reveal_harness(cx, true, Some(scroll_handle.clone()), false);

    let tab = cx.debug_bounds("click-tab-1").unwrap();
    cx.simulate_click(tab.center(), Modifiers::default());
    draw(cx);
    next_frame(cx);
    let moving = scroll_handle.offset().x;
    assert!(
        moving < px(0.) && moving > px(-52.),
        "mid-flight at {moving:?}"
    );

    // The user scrolls while the reveal is still travelling.
    wheel(
        cx,
        scroll_handle.bounds().center(),
        gpui::ScrollDelta::Lines(point(0., 1.)),
        gpui::TouchPhase::Moved,
    );
    let manual = scroll_handle.offset().x;
    assert!(manual > moving);
    let after_wheel = cx.debug_bounds("click-tab-1").unwrap();
    for _ in 0..30 {
        next_frame(cx);
    }
    assert_eq!(scroll_handle.offset().x, manual);
    assert_eq!(cx.debug_bounds("click-tab-1").unwrap(), after_wheel);

    // A new click travels all the way.
    cx.simulate_click(
        tab.center() - gpui::point(px(10.), px(0.)),
        Modifiers::default(),
    );
    for _ in 0..60 {
        next_frame(cx);
    }
    assert_eq!(scroll_handle.offset().x, px(-52.));
}

/// The frame after a bar's first, which measured its tabs, draws the
/// indicator under the selected tab, though nothing the view holding
/// the bar renders from changed. Then the bar asks for no more frames.
#[gpui::test]
fn a_bar_shown_later_draws_its_indicator_on_the_next_frame(cx: &mut TestAppContext) {
    let cx = show_late_bar(cx, px(300.));
    next_frame(cx);
    let indicators = painted_indicators(cx);
    assert_eq!(indicators.len(), 1, "{indicators:?}");
    assert!(indicators[0].size.width > px(0.), "{indicators:?}");
    assert!(indicators[0].right() <= px(150.), "{indicators:?}");
    assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
}

/// A bar squeezed to no width asks for no frames to place its indicator.
#[gpui::test]
fn a_bar_with_no_width_asks_for_no_frames(cx: &mut TestAppContext) {
    let cx = show_late_bar(cx, px(0.));
    next_frame(cx);
    assert_eq!(cx.update(|window, cx| window.simulate_next_frame(cx)), 0);
}

/// The selected segment stays the one raised chip; the bar fades as a
/// whole rather than filling the other segments grey.
#[gpui::test]
fn a_disabled_segmented_bar_fades_and_keeps_the_chip(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let (_, cx) = cx.add_window_view(|_, _| DisabledSegments);
    draw(cx);
    next_frame(cx);
    let (track, chip, quads) = cx.update(|window, cx| {
        let fade = |color: gpui::Hsla| -> Background {
            color
                .opacity(super::super::super::tab::DISABLED_SEGMENT_OPACITY)
                .into()
        };
        let quads = window
            .painted_quads()
            .into_iter()
            .map(|quad| quad.background)
            .collect::<Vec<_>>();
        (
            fade(*cx.theme().tokens.tab_bar_segmented),
            fade(cx.theme().popover),
            quads,
        )
    });
    assert_eq!(quads.iter().filter(|bg| **bg == track).count(), 1);
    assert_eq!(quads.iter().filter(|bg| **bg == chip).count(), 1);
}
