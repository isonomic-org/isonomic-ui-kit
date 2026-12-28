use super::*;

/// The gate carried forward from the old `TabPanel::render`, which wrapped
/// `on_drag` in `.when(state.draggable, ..)`. Base does not enforce it:
/// `TabGroupContext::drag_panel` answers for any tab in range.
#[gpui::test]
fn the_last_group_in_a_dock_offers_no_drag(cx: &mut TestAppContext) {
    let (area, log, cx) = recording_area(cx);

    cx.update(|window, cx| {
        let layout = DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx);
        area.update(cx, |area, cx| area.set_center(layout, window, cx));
    });
    cx.run_until_parked();
    log.borrow_mut().draggable.clear();
    cx.update(|window, cx| crate::test_redraw(window, cx));

    assert_eq!(
        log.borrow().draggable,
        vec![false],
        "the only visible panel in the dock has nowhere to go, so its tab \
             must not start a drag"
    );
}

#[gpui::test]
fn a_group_beside_another_offers_a_drag(cx: &mut TestAppContext) {
    let (area, log, cx) = recording_area(cx);

    cx.update(|window, cx| {
        let layout = DockLayout::h_split()
            .child(
                DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx),
                None,
            )
            .child(
                DockLayout::tabs().panel_view(panel_handle(Probe::new(cx)), cx),
                None,
            );
        area.update(cx, |area, cx| area.set_center(layout, window, cx));
    });
    cx.run_until_parked();
    log.borrow_mut().draggable.clear();
    cx.update(|window, cx| crate::test_redraw(window, cx));

    assert_eq!(
        log.borrow().draggable,
        vec![true, true],
        "each group has somewhere to go, so both tabs start a drag"
    );
}

/// The old dock installed `ToggleZoom` and `ClosePanel` on the tab panel
/// itself; base installs neither, so the skin's `frame` is the only place
/// the keybindings reach.
#[gpui::test]
fn the_zoom_action_reaches_the_group_through_the_skin(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
    });
    let (area, cx) = cx.add_window_view(|window, cx| {
        let skin = DockSkin::new(cx);
        DockArea::new("skin", None, window, cx).with_renderer(skin)
    });

    let panel = cx.update(|window, cx| {
        let panel = Probe::new(cx);
        let layout = DockLayout::tabs().panel_view(panel_handle(panel.clone()), cx);
        area.update(cx, |area, cx| area.set_center(layout, window, cx));
        panel
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        panel.read(cx).focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();

    assert_eq!(cx.read(|cx| area.read(cx).is_zoomed()), false);
    cx.dispatch_action(ToggleZoom);
    cx.run_until_parked();
    assert_eq!(
        cx.read(|cx| area.read(cx).is_zoomed()),
        true,
        "the skin's frame is what carries the ToggleZoom handler"
    );

    cx.dispatch_action(ToggleZoom);
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| area.read(cx).is_zoomed()), false);
}

/// Withholding the control withholds the whole affordance, keybinding
/// included. The two halves of the zoom question are asked in one place —
/// the skin's `frame` — so a doc claiming the action gets through anyway
/// would send a panel author looking for a second switch that does not
/// exist.
#[gpui::test]
fn the_zoom_action_refuses_a_panel_that_offers_no_control(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
    });
    let (area, cx) = cx.add_window_view(|window, cx| {
        let skin = DockSkin::new(cx);
        DockArea::new("skin", None, window, cx).with_renderer(skin)
    });

    let panel = cx.update(|window, cx| {
        let panel = NoControlProbe::new(cx);
        let layout = DockLayout::tabs().panel_view(panel_handle(panel.clone()), cx);
        area.update(cx, |area, cx| area.set_center(layout, window, cx));
        panel
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        panel.read(cx).focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();

    cx.dispatch_action(ToggleZoom);
    cx.run_until_parked();
    assert_eq!(
        cx.read(|cx| area.read(cx).is_zoomed()),
        false,
        "no control means no zoom, however the zoom was asked for"
    );
}

/// A collapsed group is a strip of tabs with no content, and the actions
/// act on content. The old `TabPanel::bind_actions` gated them the same
/// way.
///
/// The bottom dock, not a side one: a closed left or right dock draws
/// nothing at all, so it would pass this whether or not the gate exists.
#[gpui::test]
fn a_collapsed_dock_ignores_the_zoom_action(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
    });
    let (area, cx) = cx.add_window_view(|window, cx| {
        let skin = DockSkin::new(cx);
        DockArea::new("skin", None, window, cx).with_renderer(skin)
    });

    let panel = cx.update(|window, cx| {
        let panel = Probe::new(cx);
        let layout = DockLayout::tabs().panel_view(panel_handle(panel.clone()), cx);
        area.update(cx, |area, cx| {
            area.set_dock(DockPlacement::Bottom, layout, window, cx);
            area.toggle_dock(DockPlacement::Bottom, window, cx);
        });
        panel
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        panel.read(cx).focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();

    cx.dispatch_action(ToggleZoom);
    cx.run_until_parked();
    assert_eq!(
        cx.read(|cx| area.read(cx).is_zoomed()),
        false,
        "a collapsed group installs no action handler"
    );
}

/// Clicking a non-active tab's close button removes that panel by id and
/// does not select it (`stop_propagation`). The displayed tab is a
/// non-closable filler, so the only close button is the one under test.
#[gpui::test]
fn clicking_a_close_button_removes_only_that_tab(cx: &mut TestAppContext) {
    cx.update(|cx| crate::init(cx));
    let mut skin = None;
    let (area, cx) = cx.add_window_view(|window, cx| {
        let renderer = DockSkin::new(cx);
        skin = Some(renderer.clone());
        DockArea::new("skin", None, window, cx).with_renderer(renderer)
    });
    cx.update(|_, cx| skin.unwrap().set_close_button_visible(true, cx));

    let (closable_id, filler_id, activated) = cx.update(|window, cx| {
        let filler = TabProbe::new(false, cx);
        let closable = TabProbe::new(true, cx);
        let activated = closable.read(cx).activated.clone();
        let filler_handle = panel_handle(filler);
        let closable_handle = panel_handle(closable);
        let ids = (closable_handle.panel_id(cx), filler_handle.panel_id(cx));
        // Filler at ix 0 is the displayed tab; the closable tab at ix 1 is
        // never active, so its close button is the only one drawn.
        let layout = DockLayout::tabs()
            .panel_view(filler_handle, cx)
            .panel_view(closable_handle, cx);
        area.update(cx, |area, cx| area.set_center(layout, window, cx));
        (ids.0, ids.1, activated)
    });
    cx.run_until_parked();
    cx.update(|window, cx| crate::test_redraw(window, cx));

    assert!(
        cx.update(|_, cx| area.read(cx).panel(closable_id).is_some()),
        "the closable tab starts owned by the area"
    );

    let button = cx
        .debug_bounds(CLOSE_BUTTON_SELECTOR)
        .expect("the non-active closable tab draws a close button");
    cx.simulate_mouse_down(button.center(), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(button.center(), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();

    assert!(
        cx.update(|_, cx| area.read(cx).panel(closable_id).is_none()),
        "the close click removes exactly the tab it belongs to"
    );
    assert!(
        cx.update(|_, cx| area.read(cx).panel(filler_id).is_some()),
        "the displayed filler tab is untouched"
    );
    assert!(
        !activated.get(),
        "stop_propagation keeps the close click from also selecting the tab"
    );
}

/// A click is left to the tab bar's animated reveal: the skin's own snap
/// for a changed tab would land the strip on the first frame and cut the
/// animation short.
#[gpui::test]
fn a_clicked_tab_is_revealed_by_the_tab_bar_not_snapped(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
        cx.set_reduce_motion(false);
    });
    let (area, cx) = cx.add_window_view(|window, cx| {
        DockArea::new("skin", None, window, cx).with_renderer(DockSkin::new(cx))
    });
    cx.simulate_resize(gpui::size(px(300.), px(300.)));
    cx.update(|window, cx| {
        let layout = (0..8).fold(DockLayout::tabs(), |layout, _| {
            layout.panel_view(panel_handle(Probe::new(cx)), cx)
        });
        area.update(cx, |area, cx| area.set_center(layout, window, cx));
    });
    cx.run_until_parked();
    cx.update(|window, cx| crate::test_redraw(window, cx));

    // `debug_bounds` takes a `'static` selector.
    let tab = |cx: &mut VisualTestContext, ix: usize| {
        cx.debug_bounds(format!("{TAB_SELECTOR}-{ix}").leak())
            .unwrap()
    };
    let first_left = |cx: &mut VisualTestContext| tab(cx, 0).left();
    let start = first_left(cx);
    // The tab that runs off the 300px window: only its first few pixels
    // show before the bar's toolbar.
    let clipped = (0..8)
        .map(|ix| tab(cx, ix))
        .find(|tab| tab.right() > px(300.))
        .unwrap();

    cx.simulate_click(
        clipped.origin + gpui::point(px(4.), px(16.)),
        Modifiers::none(),
    );
    cx.update(|window, cx| crate::test_redraw(window, cx));
    assert_eq!(first_left(cx), start, "the first frame has not snapped");

    let mut lefts = Vec::new();
    for _ in 0..60 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            crate::test_redraw(window, cx);
        });
        lefts.push(first_left(cx));
    }
    let end = *lefts.last().unwrap();
    assert!(end < start, "the strip scrolled");
    assert!(
        lefts.iter().any(|left| *left < start && *left > end),
        "the strip slid rather than jumped: {lefts:?}"
    );
}
