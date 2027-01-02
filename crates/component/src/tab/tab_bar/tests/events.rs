use super::*;

#[test]
fn only_a_key_press_counts_as_a_keyboard_switch() {
    assert!(is_keyboard_click(&ClickEvent::Keyboard(Default::default())));
    assert!(!is_keyboard_click(&ClickEvent::Mouse(Default::default())));
}

#[gpui::test]
fn window_tabs_close_from_the_selected_or_hovered_tab(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let selected = Rc::new(Cell::new(None));
    let closed = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let selected = selected.clone();
        let closed = closed.clone();
        move |_, _| WindowTabs { selected, closed }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // Each tab is a 28 px pill set straight on the bar.
    assert_eq!(
        cx.debug_bounds("window-tab-1").unwrap().size.height,
        px(28.)
    );
    // The close button sits inside its tab.
    let tab = cx.debug_bounds("window-tab-0").unwrap();
    let close = cx.debug_bounds("tab-close-0").unwrap();
    assert!(close.right() <= tab.right() && close.left() >= tab.left());
    // A hairline splits the two idle tabs only, in the gap between them.
    assert!(cx.debug_bounds("tab-separator-0").is_none());
    let line = cx.debug_bounds("tab-separator-1").unwrap();
    let left = cx.debug_bounds("window-tab-1").unwrap();
    let next = cx.debug_bounds("window-tab-2").unwrap();
    assert!(line.left() >= left.right() && line.right() <= next.left());
    // An idle tab keeps the close button's room, so hover never resizes it.
    let shown = cx.debug_bounds("tab-close-0").unwrap();
    let hidden = cx.debug_bounds("tab-close-1").unwrap();
    assert_eq!(shown.size, hidden.size);
    assert_eq!(
        cx.debug_bounds("window-tab-0").unwrap().size,
        cx.debug_bounds("window-tab-1").unwrap().size
    );

    // Closing the selected tab doesn't also select it.
    cx.simulate_click(shown.center(), Modifiers::default());
    assert_eq!(closed.borrow().as_slice(), &[0]);
    assert_eq!(selected.get(), None);

    // An idle tab's hidden button takes no click: the tab gets it.
    let idle = cx.debug_bounds("tab-close-2").unwrap().center();
    let first = cx.debug_bounds("window-tab-0").unwrap().center();
    cx.simulate_mouse_move(first, None, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_mouse_down(idle, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(idle, MouseButton::Left, Modifiers::default());
    assert_eq!(selected.get(), Some(2));
    assert_eq!(closed.borrow().as_slice(), &[0]);

    // Under the pointer, it shows and closes its tab.
    let hovered = cx.debug_bounds("tab-close-1").unwrap().center();
    cx.simulate_mouse_move(hovered, None, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_click(hovered, Modifiers::default());
    assert_eq!(closed.borrow().as_slice(), &[0, 1]);
}

#[gpui::test]
fn disabled_tab_suppresses_child_and_group_callbacks(cx: &mut TestAppContext) {
    let (cx, child_clicks, group_clicks) = harness(cx, true, true);
    let position = cx.debug_bounds("first-tab").unwrap().center();
    cx.simulate_click(position, Modifiers::default());
    assert_eq!(child_clicks.get(), 0);
    assert_eq!(group_clicks.get(), 0);
}

#[cfg(feature = "test-support")]
#[gpui::test]
fn overflow_menu_preserves_pointer_events_and_keyboard_activation(cx: &mut TestAppContext) {
    let position = Cell::new(point(px(0.), px(0.)));
    let (clicks, events) = choose_first_menu_item(
        false,
        |cx| {
            let item = cx.update(|window, _| {
                isonomic_ui_base::test_support::find_all(window, &[], &ElementId::from(0usize))
                    .into_iter()
                    .find(|item| item.role() == Some(gpui::Role::MenuItem))
                    .expect("first overflow menu item")
            });
            position.set(item.bounds().center());
            cx.simulate_click(
                position.get(),
                Modifiers {
                    shift: true,
                    ..Modifiers::default()
                },
            );
        },
        cx,
    );
    assert_eq!(clicks, vec!["tab First"]);
    assert_eq!(events.len(), 1);
    assert!(matches!(events[0], ClickEvent::Mouse(_)));
    assert!(events[0].modifiers().shift);
    assert_eq!(events[0].mouse_position(), Some(position.get()));

    let (clicks, events) =
        choose_first_menu_item(false, |cx| cx.simulate_keystrokes("down enter"), cx);
    assert_eq!(clicks, vec!["tab First"]);
    assert_eq!(events.len(), 1);
    assert!(matches!(events[0], ClickEvent::Keyboard(_)));
}

#[gpui::test]
fn clicking_a_clipped_tab_reveals_it_and_part_of_the_next(cx: &mut TestAppContext) {
    for group_handler in [false, true] {
        let cx = click_reveal_harness(cx, group_handler, None, true);
        let bar = cx.debug_bounds("click-bar").unwrap();
        let tab = cx.debug_bounds("click-tab-1").unwrap();
        assert!(tab.right() > bar.right(), "tab 1 starts clipped");

        cx.simulate_click(tab.center(), Modifiers::default());
        draw(cx);

        let tab = cx.debug_bounds("click-tab-1").unwrap();
        let next = cx.debug_bounds("click-tab-2").unwrap();
        assert!(tab.left() >= bar.left() && tab.right() <= bar.right());
        assert_eq!(bar.right() - next.left(), px(32.), "group: {group_handler}");
    }
}

#[gpui::test]
fn clicking_the_last_tab_reveals_the_end_of_the_bar(cx: &mut TestAppContext) {
    let scroll_handle = ScrollHandle::new();
    let cx = click_reveal_harness(cx, true, Some(scroll_handle.clone()), true);
    scroll_handle.set_offset(gpui::point(px(-160.), px(0.)));
    draw(cx);

    let tab = cx.debug_bounds("click-tab-4").unwrap();
    cx.simulate_click(
        tab.origin + gpui::point(px(10.), px(10.)),
        Modifiers::default(),
    );
    draw(cx);

    assert_eq!(scroll_handle.offset().x, -scroll_handle.max_offset().x);
}

#[gpui::test]
fn vertical_mouse_wheel_scrolls_each_variant_with_and_without_a_tracked_handle(
    cx: &mut TestAppContext,
) {
    cx.update(crate::theme::init);
    for variant in [
        TabVariant::Tab,
        TabVariant::Outline,
        TabVariant::Segmented,
        TabVariant::Pill,
        TabVariant::Underline,
        TabVariant::Folder,
    ] {
        for tracked in [false, true] {
            let scroll_handle = tracked.then(ScrollHandle::new);
            let (_, cx) = cx.add_window_view({
                let scroll_handle = scroll_handle.clone();
                move |_, _| WheelHarness {
                    scroll_handle,
                    variant,
                }
            });
            draw(cx);
            draw(cx);
            let bar = cx.debug_bounds("wheel-bar").unwrap();
            let first_before = cx.debug_bounds("wheel-tab-0").unwrap();
            let last_before = cx.debug_bounds("wheel-tab-5").unwrap();
            assert!(
                last_before.left() > bar.right(),
                "{variant:?}, tracked: {tracked}"
            );

            wheel(
                cx,
                first_before.center(),
                gpui::ScrollDelta::Lines(point(0., -100.)),
                gpui::TouchPhase::Moved,
            );
            let first_after = cx.debug_bounds("wheel-tab-0").unwrap();
            let last_after = cx.debug_bounds("wheel-tab-5").unwrap();
            assert!(
                first_after.left() < first_before.left(),
                "{variant:?}, tracked: {tracked}, bar {bar:?}, first {first_before:?}, after {first_after:?}"
            );
            assert!(last_after.left() >= bar.left() && last_after.right() <= bar.right());
            if let Some(handle) = &scroll_handle {
                assert_eq!(handle.offset().x, -handle.max_offset().x);
                assert_eq!(handle.offset().y, px(0.));
            }

            wheel(
                cx,
                first_before.center(),
                gpui::ScrollDelta::Lines(point(0., 100.)),
                gpui::TouchPhase::Moved,
            );
            assert_eq!(cx.debug_bounds("wheel-tab-0").unwrap(), first_before);
            if let Some(handle) = &scroll_handle {
                assert_eq!(handle.offset(), point(px(0.), px(0.)));
            }
        }
    }
}

#[gpui::test]
fn vertical_mouse_wheel_uses_tabs_before_scrolling_ancestors(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    for parent_kind in 0..3 {
        for (tabs, at_end) in [(6, false), (6, true), (1, false)] {
            let scroll_handle = ScrollHandle::new();
            let parent = match parent_kind {
                0 => WheelParent::Div(ScrollHandle::new()),
                1 => WheelParent::List(
                    gpui::ListState::new(10, gpui::ListAlignment::Top, px(0.)).measure_all(),
                ),
                _ => WheelParent::Scrollable,
            };
            let (_, cx) = cx.add_window_view({
                let scroll_handle = scroll_handle.clone();
                let parent = parent.clone();
                move |_, _| NestedWheelHarness {
                    parent,
                    scroll_handle,
                    tabs,
                }
            });
            draw(cx);
            draw(cx);
            if let WheelParent::List(state) = &parent {
                assert!(state.max_offset_for_scrollbar().y > px(0.));
            }
            if at_end {
                scroll_handle.set_offset(point(-scroll_handle.max_offset().x, px(0.)));
                draw(cx);
            }
            let before_x = scroll_handle.offset().x;
            let first_before = cx.debug_bounds("wheel-tab-0").unwrap();
            let position = scroll_handle.bounds().center();
            assert_eq!(parent.offset().unwrap_or_default(), (0, px(0.)));
            wheel(
                cx,
                position,
                gpui::ScrollDelta::Lines(point(0., -1.)),
                gpui::TouchPhase::Moved,
            );
            let first_after = cx.debug_bounds("wheel-tab-0").unwrap();
            if tabs > 1 && !at_end {
                assert!(scroll_handle.offset().x < before_x);
                assert!(first_after.left() < first_before.left());
                assert_eq!(parent.offset().unwrap_or_default(), (0, px(0.)));
                assert_eq!(first_after.top(), first_before.top());
            } else {
                assert_eq!(scroll_handle.offset().x, before_x);
                if let Some(offset) = parent.offset() {
                    assert_ne!(
                        offset,
                        (0, px(0.)),
                        "parent {parent_kind}, tabs {tabs}, at_end {at_end}, before_x {before_x:?}, first_before {first_before:?}, after {first_after:?}"
                    );
                }
                assert!(first_after.top() < first_before.top());
            }
        }
    }
}

#[gpui::test]
fn vertical_mouse_wheel_uses_the_scroll_viewports_inherited_line_height(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    for (font_size, line_height) in [(px(12.), px(18.)), (px(24.), px(48.))] {
        let scroll_handle = ScrollHandle::new();
        let (_, cx) = cx.add_window_view({
            let scroll_handle = scroll_handle.clone();
            move |_, _| WheelLineHeightHarness {
                scroll_handle,
                font_size,
                line_height,
            }
        });
        draw(cx);
        draw(cx);
        let first_before = cx.debug_bounds("wheel-tab-0").unwrap();
        assert!(scroll_handle.max_offset().x > line_height);
        assert_eq!(scroll_handle.offset(), point(px(0.), px(0.)));

        // Use actual tab geometry: a wrapping div can have zero auto height
        // while its overflowing children still paint and accept input.
        let position = first_before.center();
        wheel(
            cx,
            position,
            gpui::ScrollDelta::Lines(point(0., -1.)),
            gpui::TouchPhase::Moved,
        );
        assert_eq!(
            scroll_handle.offset(),
            point(-line_height, px(0.)),
            "font {font_size:?}, line height {line_height:?}"
        );
        let first_after = cx.debug_bounds("wheel-tab-0").unwrap();
        assert_eq!(first_after.left() - first_before.left(), -line_height);
        assert_eq!(first_after.top(), first_before.top());

        wheel(
            cx,
            position,
            gpui::ScrollDelta::Lines(point(0., 1.)),
            gpui::TouchPhase::Moved,
        );
        assert_eq!(scroll_handle.offset(), point(px(0.), px(0.)));
        assert_eq!(cx.debug_bounds("wheel-tab-0").unwrap(), first_before);
    }
}

#[gpui::test]
fn vertical_mouse_wheel_respects_the_viewport_and_occluding_surfaces(cx: &mut TestAppContext) {
    cx.update(crate::theme::init);
    let scroll_handle = ScrollHandle::new();
    let (view, cx) = cx.add_window_view({
        let scroll_handle = scroll_handle.clone();
        move |_, _| WheelHitboxHarness {
            scroll_handle,
            occluded: false,
        }
    });
    draw(cx);
    draw(cx);
    let first_before = cx.debug_bounds("wheel-tab-0").unwrap();
    assert!(scroll_handle.max_offset().x > px(0.));
    assert_eq!(scroll_handle.offset(), point(px(0.), px(0.)));

    for selector in ["wheel-prefix", "wheel-suffix"] {
        let position = cx.debug_bounds(selector).unwrap().center();
        assert!(!scroll_handle.bounds().contains(&position));
        wheel(
            cx,
            position,
            gpui::ScrollDelta::Lines(point(0., -1.)),
            gpui::TouchPhase::Moved,
        );
        assert_eq!(scroll_handle.offset(), point(px(0.), px(0.)));
        assert_eq!(cx.debug_bounds("wheel-tab-0").unwrap(), first_before);
    }

    view.update(cx, |view, cx| {
        view.occluded = true;
        cx.notify();
    });
    draw(cx);
    let position = scroll_handle.bounds().center();
    let occluder = cx.debug_bounds("wheel-occluder").unwrap();
    assert!(occluder.size.width > px(0.) && occluder.size.height > px(0.));
    assert!(occluder.contains(&position));
    wheel(
        cx,
        position,
        gpui::ScrollDelta::Lines(point(0., -1.)),
        gpui::TouchPhase::Moved,
    );
    assert_eq!(scroll_handle.offset(), point(px(0.), px(0.)));
    assert_eq!(cx.debug_bounds("wheel-tab-0").unwrap(), first_before);

    view.update(cx, |view, cx| {
        view.occluded = false;
        cx.notify();
    });
    draw(cx);
    wheel(
        cx,
        position,
        gpui::ScrollDelta::Lines(point(0., -1.)),
        gpui::TouchPhase::Moved,
    );
    assert!(scroll_handle.offset().x < px(0.));
    let first_after = cx.debug_bounds("wheel-tab-0").unwrap();
    assert!(first_after.left() < first_before.left());
    assert_eq!(first_after.top(), first_before.top());
}

#[gpui::test]
fn switcher_tray_is_opt_in_and_keeps_pointer_and_arrow_navigation(cx: &mut TestAppContext) {
    struct Row {
        size: Size,
        tray: SwitcherLayout,
        picked: Rc<Cell<Option<usize>>>,
    }

    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let picked = self.picked.clone();
            let bar = TabBar::new("segments")
                .segmented()
                .map(|bar| match self.tray {
                    SwitcherLayout::Track => bar,
                    SwitcherLayout::Joined => bar.switcher_tray(),
                    SwitcherLayout::Spaced => bar.spaced_switcher_tray(),
                })
                .with_size(self.size)
                .activate_on_focus(true)
                .selected_index(0)
                .on_click(move |ix, _, _| picked.set(Some(*ix)))
                .child(
                    Tab::new()
                        .label("List")
                        .debug_selector(|| "row-first".into()),
                )
                .child(
                    Tab::new()
                        .label("Board")
                        .debug_selector(|| "row-next".into()),
                )
                .child(Tab::new().label("Map").disabled(true))
                .child(Tab::new().label("Calendar"));
            div()
                .size_full()
                .child(h_flex().debug_selector(|| "row-bar".into()).child(bar))
        }
    }

    cx.update(crate::init);
    let picked = Rc::new(Cell::new(None));
    let (row, cx) = cx.add_window_view(|_, _| Row {
        size: Size::Medium,
        tray: SwitcherLayout::Track,
        picked: picked.clone(),
    });
    for (size, tray, outer, target, gap) in [
        (Size::Small, SwitcherLayout::Track, 24., 24., 2.),
        (Size::Small, SwitcherLayout::Joined, 30., 26., 0.),
        (Size::Medium, SwitcherLayout::Joined, 36., 30., 0.),
        (Size::Medium, SwitcherLayout::Spaced, 32., 26., 2.),
        (Size::Small, SwitcherLayout::Spaced, 24., 24., 2.),
        (Size::Medium, SwitcherLayout::Track, 28., 28., 2.),
    ] {
        row.update(cx, |row, cx| {
            row.size = size;
            row.tray = tray;
            cx.notify();
        });
        draw(cx);
        draw(cx);
        let first = cx.debug_bounds("row-first").unwrap();
        let second = cx.debug_bounds("row-next").unwrap();
        assert_eq!(cx.debug_bounds("row-bar").unwrap().size.height, px(outer));
        if tray == SwitcherLayout::Spaced && size == Size::Medium {
            let bar = cx.debug_bounds("row-bar").unwrap();
            assert_eq!(first.top() - bar.top(), px(3.));
            assert_eq!(bar.bottom() - first.bottom(), px(3.));
        }
        assert_eq!(first.size.height, px(target));
        assert_eq!(second.left() - first.right(), px(gap));

        // The leading edge of the second target owns the next click.
        cx.simulate_click(
            point(second.left() + px(1.), second.center().y),
            Modifiers::default(),
        );
        assert_eq!(picked.take(), Some(1));
        draw(cx);
        cx.simulate_keystrokes("right");
        assert_eq!(picked.take(), Some(3), "skip the disabled segment");
        draw(cx);
        cx.simulate_keystrokes("home");
        assert_eq!(picked.take(), Some(0));
    }
}
