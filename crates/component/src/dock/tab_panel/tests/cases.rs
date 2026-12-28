use super::*;

/// The two halves of the old `zoomable()` can now disagree, and base is
/// the one that decides. A control drawn against base's refusal is dead:
/// pressing it does nothing.
#[gpui::test]
fn a_panel_base_will_not_zoom_gets_no_zoom_control(cx: &mut TestAppContext) {
    let drew = drew_zoom_control(cx, |cx| {
        panel_handle(cx.new(|cx| UnzoomableProbe {
            focus_handle: cx.focus_handle(),
        }))
    });

    assert!(
        !drew,
        "the panel names a place for the control, but base refuses the zoom"
    );
}

/// The other half: a panel that allows zoom and asks for a toolbar control
/// gets one drawn. Without this the test above would also pass a skin that
/// never draws a zoom control at all.
#[gpui::test]
fn a_zoomable_panel_gets_its_zoom_control(cx: &mut TestAppContext) {
    let drew = drew_zoom_control(cx, |cx| panel_handle(ToolbarZoomProbe::new(cx)));

    assert!(
        drew,
        "a zoomable panel asking for a toolbar control gets one"
    );
}

/// Whichever slots of a split are hidden, the drawn ones fill it.
///
/// `render_node` pins every slot but one to a fixed size and lets the
/// remaining one absorb whatever the container has spare. Picking that
/// slot by tree position alone picks a hidden one whenever the trailing
/// container's panels are all hidden — nothing draws there, nothing
/// grows, and the split stops short of its frame, showing a band of the
/// frame's own background under the last visible panel. Hiding a slot is
/// an everyday event: a panel that is only meaningful for some symbols
/// answers `visible` with `false` for the rest.
///
/// Every subset is covered because the defect is positional: only the
/// cases that hide the trailing slot fail, and a test that hid one fixed
/// slot would pass against a fix that only special-cased that slot.
#[gpui::test]
fn a_split_fills_its_container_whichever_slots_are_hidden(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
    });
    let heights: Vec<Rc<Cell<Pixels>>> = (0..3).map(|_| Rc::new(Cell::new(px(0.)))).collect();
    let (area, cx) = cx.add_window_view(|window, cx| {
        let skin = DockSkin::new(cx);
        DockArea::new("skin", None, window, cx).with_renderer(skin)
    });

    let slots = heights.clone();
    let probes = cx.update(|window, cx| {
        let probes: Vec<_> = slots
            .iter()
            .map(|height| HideableProbe::new(height.clone(), cx))
            .collect();
        area.update(cx, |area, cx| {
            area.set_dock(
                DockPlacement::Right,
                probes.iter().zip([260., 320., 200.]).fold(
                    DockLayout::v_split(),
                    |split, (probe, size)| {
                        split.child(
                            DockLayout::tabs().panel_view(panel_handle(probe.clone()), cx),
                            Some(px(size)),
                        )
                    },
                ),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Right, px(380.), window, cx);
        });
        probes
    });
    cx.run_until_parked();
    let draw = |cx: &mut VisualTestContext| {
        cx.update(|window, _| window.refresh());
        cx.update(|window, cx| crate::test_redraw(window, cx));
        cx.update(|window, cx| crate::test_redraw(window, cx));
    };
    draw(cx);

    let dock_height = cx.update(|window, _| window.viewport_size().height);
    // Each slot spends a tab bar out of its height and the probe under it
    // measures the rest, so the drawn slots account for the whole dock
    // once one tab bar per drawn slot is added back.
    let drawn: Pixels = heights.iter().map(|height| height.get()).sum();
    let bar = (dock_height - drawn) / 3.;
    assert!(
        bar > px(0.) && bar < px(60.),
        "the three slots fill the dock to begin with, one tab bar each; \
             that leaves {bar:?} per slot of {dock_height:?}"
    );

    // Every subset except "all three hidden", which gives the whole node
    // up to *its* parent and so has no container of its own to fill.
    for hidden in 1..0b111u8 {
        let shown = (0..3).filter(|slot| hidden & (1 << slot) == 0);
        cx.update(|_, cx| {
            for (slot, probe) in probes.iter().enumerate() {
                // A sentinel, so a slot that stopped drawing is not read
                // as one that kept the height it had.
                heights[slot].set(px(-1.));
                probe.update(cx, |probe, cx| {
                    probe.set_visible(hidden & (1 << slot) == 0, cx)
                });
            }
        });
        cx.run_until_parked();
        draw(cx);

        let mut count = 0;
        let mut total = px(0.);
        for slot in shown {
            assert_ne!(
                heights[slot].get(),
                px(-1.),
                "hiding {hidden:03b}: slot {slot} is shown and must draw"
            );
            count += 1;
            total += heights[slot].get();
        }
        let empty = dock_height - total - bar * count as f32;
        assert!(
            empty.abs() < px(1.),
            "hiding {hidden:03b}: the drawn slots must take the hidden \
                 ones' space between them; they left {empty:?} of \
                 {dock_height:?} empty"
        );
    }
}

/// A panel that carries its own chrome declines the one-panel title bar
/// and gets the whole group.
#[gpui::test]
fn a_panel_without_a_title_bar_gets_the_whole_group(cx: &mut TestAppContext) {
    struct Chromeless {
        focus_handle: FocusHandle,
        height: Rc<Cell<Pixels>>,
    }

    impl isonomic_ui_base::dock::Panel for Chromeless {
        fn panel_name(&self) -> &'static str {
            "Chromeless"
        }
    }

    impl Panel for Chromeless {
        fn title_bar(&self, _: &App) -> bool {
            false
        }
    }

    impl EventEmitter<PanelEvent> for Chromeless {}

    impl Focusable for Chromeless {
        fn focus_handle(&self, _: &App) -> FocusHandle {
            self.focus_handle.clone()
        }
    }

    impl Render for Chromeless {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let height = self.height.clone();
            div()
                .size_full()
                .on_prepaint(move |bounds, _, _| height.set(bounds.size.height))
        }
    }

    cx.update(|cx| crate::init(cx));

    let measure = |cx: &mut TestAppContext, chromeless: bool| -> Pixels {
        let height = Rc::new(Cell::new(px(0.)));
        let (area, cx) = cx.add_window_view(|window, cx| {
            let skin = DockSkin::new(cx);
            DockArea::new("skin", None, window, cx).with_renderer(skin)
        });
        let measured = height.clone();
        cx.update(|window, cx| {
            let panel: Arc<dyn isonomic_ui_base::dock::PanelView> = if chromeless {
                panel_handle(cx.new(|cx| Chromeless {
                    focus_handle: cx.focus_handle(),
                    height: measured,
                }))
            } else {
                panel_handle(MeasuredProbe::new(measured, cx))
            };
            let layout = DockLayout::tabs().panel_view(panel, cx);
            area.update(cx, |area, cx| area.set_center(layout, window, cx));
        });
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));
        height.get()
    };

    let with_title = measure(cx, false);
    let without = measure(cx, true);
    assert!(with_title > px(0.), "the probe must have been drawn");
    assert_eq!(
        without,
        with_title + px(30.),
        "the 30px the title bar took go to the panel instead"
    );
}

/// A closable panel's tab carries a close (X) button.
#[gpui::test]
fn a_closable_panel_gets_a_close_button(cx: &mut TestAppContext) {
    assert!(
        drew_close_button(cx, true, true),
        "a closable panel's tab must draw a close button"
    );
}

/// A non-closable panel draws no close button (the gate is real).
#[gpui::test]
fn a_non_closable_panel_gets_no_close_button(cx: &mut TestAppContext) {
    assert!(
        !drew_close_button(cx, false, true),
        "a panel that reports itself non-closable must draw no close button"
    );
}

#[gpui::test]
fn close_buttons_are_off_by_default(cx: &mut TestAppContext) {
    assert!(!drew_close_button(cx, true, false));
}

#[gpui::test]
fn close_button_visibility_updates_after_the_skin_setting_changes(cx: &mut TestAppContext) {
    cx.update(|cx| crate::init(cx));
    let mut skin = None;
    let (area, cx) = cx.add_window_view(|window, cx| {
        let renderer = DockSkin::new(cx);
        skin = Some(renderer.clone());
        DockArea::new("skin", None, window, cx).with_renderer(renderer)
    });
    let skin = skin.expect("skin constructed with the area");
    cx.update(|window, cx| {
        let panel = TabProbe::new(true, cx);
        let filler = TabProbe::new(false, cx);
        area.update(cx, |area, cx| {
            area.set_center(
                DockLayout::tabs()
                    .panel_view(panel_handle(panel), cx)
                    .panel_view(panel_handle(filler), cx),
                window,
                cx,
            )
        });
    });

    for (visible, expected) in [(false, false), (true, true), (false, false)] {
        cx.update(|_, cx| skin.set_close_button_visible(visible, cx));
        cx.run_until_parked();
        cx.update(|window, cx| crate::test_redraw(window, cx));
        assert_eq!(cx.debug_bounds(CLOSE_BUTTON_SELECTOR).is_some(), expected);
    }
}

/// The collapse button reports the user's toggle; a toggle made by code
/// does not.
#[gpui::test]
fn the_collapse_button_reports_the_toggle(cx: &mut TestAppContext) {
    cx.update(|cx| crate::init(cx));
    let (area, cx) = cx.add_window_view(|window, cx| {
        DockArea::new("toggle", None, window, cx).with_renderer(DockSkin::new(cx))
    });
    cx.simulate_resize(gpui::size(px(800.), px(600.)));
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|window, cx| {
        let center = DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx);
        let left = DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx);
        area.update(cx, |area, cx| {
            area.set_center(center, window, cx);
            area.set_dock(DockPlacement::Left, left, window, cx);
        });
        let events = events.clone();
        cx.subscribe(&area, move |_, event: &crate::dock::DockToggleEvent, _| {
            events
                .borrow_mut()
                .push((event.placement(), event.is_open()));
        })
        .detach();
    });
    cx.run_until_parked();
    cx.update(|window, cx| crate::test_redraw(window, cx));

    let selector = format!("{DOCK_TOGGLE_SELECTOR}-{:?}", DockPlacement::Left).leak();
    let button = cx
        .debug_bounds(selector)
        .expect("the left dock offers a toggle");
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(!cx.read(|cx| area.read(cx).is_dock_open(DockPlacement::Left)));
    assert_eq!(*events.borrow(), vec![(DockPlacement::Left, false)]);

    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.toggle_dock(DockPlacement::Left, window, cx)
        });
    });
    cx.run_until_parked();
    assert_eq!(
        events.borrow().len(),
        1,
        "a toggle made by code is not reported"
    );
}

/// Clicking a tab on a collapsed bottom dock's strip opens the dock and
/// reports it.
#[gpui::test]
fn opening_the_bottom_strip_reports_the_toggle(cx: &mut TestAppContext) {
    cx.update(|cx| crate::init(cx));
    let (area, cx) = cx.add_window_view(|window, cx| {
        DockArea::new("strip", None, window, cx).with_renderer(DockSkin::new(cx))
    });
    cx.simulate_resize(gpui::size(px(800.), px(600.)));
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|window, cx| {
        // Two panels: a group with one panel draws its title, not a tab bar.
        let layout = DockLayout::tabs()
            .panel_view(panel_handle(Probe::new(cx)), cx)
            .panel_view(panel_handle(Probe::new(cx)), cx);
        area.update(cx, |area, cx| {
            area.set_dock(DockPlacement::Bottom, layout, window, cx);
            area.toggle_dock(DockPlacement::Bottom, window, cx);
        });
        let events = events.clone();
        cx.subscribe(&area, move |_, event: &crate::dock::DockToggleEvent, _| {
            events
                .borrow_mut()
                .push((event.placement(), event.is_open()));
        })
        .detach();
    });
    cx.run_until_parked();
    cx.update(|window, cx| crate::test_redraw(window, cx));
    assert!(!cx.read(|cx| area.read(cx).is_dock_open(DockPlacement::Bottom)));

    let tab = cx
        .debug_bounds(format!("{TAB_SELECTOR}-0").leak())
        .expect("the collapsed strip still draws its tab");
    cx.simulate_click(tab.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(*events.borrow(), vec![(DockPlacement::Bottom, true)]);
}

/// A dock that refuses to close is not reported as toggled.
#[gpui::test]
fn a_refused_toggle_is_not_reported(cx: &mut TestAppContext) {
    cx.update(|cx| crate::init(cx));
    let (area, cx) = cx.add_window_view(|window, cx| {
        DockArea::new("refuse", None, window, cx).with_renderer(DockSkin::new(cx))
    });
    let events = Rc::new(RefCell::new(Vec::new()));
    cx.update(|window, cx| {
        let layout = DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx);
        area.update(cx, |area, cx| {
            area.set_dock(DockPlacement::Left, layout, window, cx);
            area.set_dock_collapsible(DockPlacement::Left, false, window, cx);
        });
        let events = events.clone();
        cx.subscribe(&area, move |_, event: &crate::dock::DockToggleEvent, _| {
            events
                .borrow_mut()
                .push((event.placement(), event.is_open()));
        })
        .detach();
    });
    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            toggle_dock_by_user(area, DockPlacement::Left, window, cx)
        });
    });
    cx.run_until_parked();
    assert!(cx.read(|cx| area.read(cx).is_dock_open(DockPlacement::Left)));
    assert!(events.borrow().is_empty());
}
