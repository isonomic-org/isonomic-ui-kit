use super::*;

/// The centre and the bottom dock share the centre column, and both get
/// height.
///
/// `DockSkin::center_frame` is a flex column holding the centre's root
/// split and the bottom dock, and the centre's split frame sits between
/// them. This pins that the frame carries a size at all: strip
/// `split_frame` of both `size_full` and `flex_1` and every panel here
/// measures zero. It does not pin *which* of the two does the work —
/// either alone passes.
#[gpui::test]
fn the_centre_and_the_bottom_dock_share_the_column(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
    });
    let centre = Rc::new(Cell::new(px(0.)));
    let bottom = Rc::new(Cell::new(px(0.)));
    let (area, cx) = cx.add_window_view(|window, cx| {
        let skin = DockSkin::new(cx);
        DockArea::new("skin", None, window, cx).with_renderer(skin)
    });

    let (centre_probe, bottom_probe) = (centre.clone(), bottom.clone());
    cx.update(|window, cx| {
        let centre_panel = MeasuredProbe::new(centre_probe, cx);
        let bottom_panel = MeasuredProbe::new(bottom_probe, cx);
        area.update(cx, |area, cx| {
            // A split inside a split, so the *nested* `split_frame` — the
            // one that sits inside a `resizable_panel` — is exercised too,
            // not only the centre's root.
            area.set_center(
                DockLayout::v_split().child(
                    DockLayout::h_split().child(
                        DockLayout::tabs().panel_view(panel_handle(centre_panel), cx),
                        None,
                    ),
                    None,
                ),
                window,
                cx,
            );
            area.set_dock(
                DockPlacement::Bottom,
                DockLayout::tabs().panel_view(panel_handle(bottom_panel), cx),
                window,
                cx,
            );
            area.set_dock_size(DockPlacement::Bottom, px(200.), window, cx);
        });
    });
    cx.run_until_parked();
    cx.update(|window, cx| crate::test_redraw(window, cx));

    let window_height = cx.update(|window, _| window.viewport_size().height);
    assert!(
        centre.get() > px(0.),
        "the centre panel must receive height; it got {:?}",
        centre.get()
    );
    assert!(
        bottom.get() > px(0.),
        "the bottom dock's panel must receive height; it got {:?}",
        bottom.get()
    );
    assert!(
        centre.get() < window_height - px(150.),
        "the centre must give the 200px bottom dock its share; the centre \
             got {:?} of {window_height:?}",
        centre.get()
    );
}

/// The tab group's own frame has to be a flex column.
///
/// gpui's default display is Block, and block layout ignores a child's
/// `flex_grow`. With a plain `div()` frame the content region's `flex_1`
/// does nothing, `#tab-content` sizes to its content, and its only child
/// is the panel view positioned absolutely by `cached` — which
/// contributes no content height. The whole chain resolves to zero and
/// the dock draws a tab bar with nothing under it.
///
/// This asserts a dimension, which the project's testing guidance
/// discourages, because a zero-height content region is not a cosmetic
/// difference: it is the panel not rendering at all, and no behavioral
/// test in this crate can see it. `set_active` still fires, the layout
/// still round-trips, and the window still opens.
#[gpui::test]
fn the_panel_content_region_gets_the_height_below_the_tab_bar(cx: &mut TestAppContext) {
    cx.update(|cx| {
        crate::init(cx);
    });
    let height = Rc::new(Cell::new(px(0.)));
    let (area, cx) = cx.add_window_view(|window, cx| {
        let skin = DockSkin::new(cx);
        DockArea::new("skin", None, window, cx).with_renderer(skin)
    });

    let measured = height.clone();
    cx.update(|window, cx| {
        let panel = MeasuredProbe::new(measured, cx);
        let layout = DockLayout::tabs().panel_view(panel_handle(panel), cx);
        area.update(cx, |area, cx| area.set_center(layout, window, cx));
    });
    cx.run_until_parked();
    cx.update(|window, cx| crate::test_redraw(window, cx));

    let window_height = cx.update(|window, _| window.viewport_size().height);
    let content = height.get();
    assert!(
        content > px(0.),
        "the panel must receive height; it got {content:?} in a {window_height:?} window"
    );
    // The tab bar is 30px and the padded content region adds none for a
    // single tab, so the panel should get nearly the whole window.
    assert!(
        content > window_height - px(60.),
        "the panel should fill what the tab bar leaves; it got {content:?} \
             of {window_height:?}"
    );
}

/// A collapsed group offers no close button, though the same group does
/// while open. Before/after collapse isolates `!collapsed`; nothing else
/// changes.
#[gpui::test]
fn a_collapsed_group_draws_no_close_button(cx: &mut TestAppContext) {
    cx.update(|cx| crate::init(cx));
    let mut skin = None;
    let (area, cx) = cx.add_window_view(|window, cx| {
        let renderer = DockSkin::new(cx);
        skin = Some(renderer.clone());
        DockArea::new("skin", None, window, cx).with_renderer(renderer)
    });
    cx.update(|_, cx| skin.unwrap().set_close_button_visible(true, cx));
    // Two closable panels so the group is draggable (not on its last
    // visible panel) and offers close buttons while open.
    cx.update(|window, cx| {
        let a = TabProbe::new(true, cx);
        let b = TabProbe::new(true, cx);
        let layout = DockLayout::tabs()
            .panel_view(panel_handle(a), cx)
            .panel_view(panel_handle(b), cx);
        area.update(cx, |area, cx| {
            area.set_dock(DockPlacement::Bottom, layout, window, cx);
            if !area.is_dock_open(DockPlacement::Bottom) {
                area.toggle_dock(DockPlacement::Bottom, window, cx);
            }
        });
    });
    cx.run_until_parked();
    cx.update(|window, cx| crate::test_redraw(window, cx));
    assert!(
        cx.debug_bounds(CLOSE_BUTTON_SELECTOR).is_some(),
        "an open group with two closable panels offers a close button"
    );

    // Collapse the bottom dock: its strip stays clickable, but the close
    // buttons on it must not.
    cx.update(|window, cx| {
        area.update(cx, |area, cx| {
            area.toggle_dock(DockPlacement::Bottom, window, cx)
        });
    });
    cx.run_until_parked();
    cx.update(|window, cx| crate::test_redraw(window, cx));
    assert!(
        cx.debug_bounds(CLOSE_BUTTON_SELECTOR).is_none(),
        "a collapsed group must not offer a close button"
    );
}
