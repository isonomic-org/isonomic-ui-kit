use super::*;

/// The submenu is painted as a deferred draw outside the items container, so
/// the container's `overflow_y_scroll` clip must not hide it and its items
/// must still be hit-testable.
#[isonomic_ui::test]
async fn submenu_opens_unclipped_from_a_scrollable_menu(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, _) = common::open_window(cx, Some(size(px(640.), px(480.))), |window, cx| {
        let view = cx.new(|cx| ScrollableCommands {
            focus: cx.focus_handle(),
        });
        view.read(cx).focus.clone().focus(window, cx);
        view
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("commands", cx);
        let mut menu = window.within("popup-menu");
        // `up` wraps to the last item and scrolls it into view, where the
        // pointer can reach it.
        menu.press("up", cx);
        assert!(menu.find(30usize).visible(), "{:?}", menu.find(30usize));
        menu.hover(30usize, cx);
        assert_eq!(menu.find(30usize).selected(), Some(true));
    })
    .unwrap();
    cx.wait_for(handle.into(), Duration::from_secs(1), |window, _| {
        window.try_find("submenu").is_some()
    })
    .await;
    cx.update_window(handle.into(), |_, window, cx| {
        let submenu = window.find("submenu");
        let viewport = isonomic_ui::Bounds::new(Default::default(), window.viewport_size());
        assert!(submenu.visible(), "submenu is clipped: {submenu:?}");
        assert!(
            viewport.contains(&submenu.bounds().origin)
                && viewport.contains(&submenu.bounds().bottom_right()),
            "submenu {:?} is outside the window {viewport:?}",
            submenu.bounds()
        );
        let mut submenu = window.within("submenu");
        assert_eq!(submenu.find(0usize).label(), Some("Save copy"));
        submenu.click(0usize, cx);
    })
    .unwrap();
    cx.wait_for(handle.into(), Duration::from_secs(1), |window, _| {
        window.try_find("popup-menu").is_none()
    })
    .await;
}

/// A scrollable menu opens scrolled so its checked item is the first one in
/// view, as a native picker opens on its current value, and leaves scrolling
/// to the user after that. A menu with nothing checked opens on its first item.
#[isonomic_ui::test]
fn a_scrollable_menu_opens_on_its_checked_item(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);

    let handle = open_scrollable_options(None, cx);
    let first_item_top = cx
        .update_window(handle, |_, window, cx| {
            let top = menu_item_top(window, 0);
            window.render_frame(cx);
            window.render_frame(cx);
            assert!(window.within("popup-menu").find(0usize).visible());
            assert_eq!(menu_item_top(window, 0), top);
            top
        })
        .unwrap();

    let handle = open_scrollable_options(Some(30), cx);
    cx.update_window(handle, |_, window, cx| {
        // The items are measured on the menu's first frame, and it scrolls on
        // the next one.
        window.render_frame(cx);
        let menu = window.within("popup-menu");
        assert!(menu.find(30usize).visible(), "{:?}", menu.find(30usize));
        assert!(!menu.find(0usize).visible());
        assert_eq!(menu_item_top(window, 30), first_item_top);

        // It does not scroll back once the user scrolls it.
        window.within("popup-menu").scroll(
            30usize,
            ScrollDelta::Pixels(point(px(0.), px(60.))),
            cx,
        );
        window.render_frame(cx);
        assert_eq!(menu_item_top(window, 30), first_item_top + px(60.));
    })
    .unwrap();
}

/// A list of commands with a state ticked opens at its top when asked to.
#[isonomic_ui::test]
fn a_scrollable_menu_can_open_at_its_first_item(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, _) = common::open_window(cx, Some(size(px(640.), px(480.))), |_, cx| {
        cx.new(|_| CommandsWithState {
            chosen: Default::default(),
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sort", cx);
        window.render_frame(cx);
        window.render_frame(cx);
        let menu = window.within("popup-menu");
        assert!(menu.find(0usize).visible(), "{:?}", menu.find(0usize));
        assert!(!menu.find(LAST_COMMAND).visible());
    })
    .unwrap();
}

/// Home and End go to the first and last items that can be chosen, and a
/// space in a name being typed does not choose.
#[isonomic_ui::test]
fn home_and_end_move_in_a_menu(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let chosen = Rc::<RefCell<Vec<usize>>>::default();
    let (handle, _) = common::open_window(cx, Some(size(px(640.), px(480.))), {
        let chosen = chosen.clone();
        |_, cx| cx.new(|_| CommandsWithState { chosen })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("sort", cx);
        window.render_frame(cx);
        let mut menu = window.within("popup-menu");

        menu.press("end", cx);
        assert_eq!(menu.find(LAST_COMMAND - 1).selected(), Some(true));
        assert!(menu.find(LAST_COMMAND - 1).visible());
        menu.press("home", cx);
        assert_eq!(menu.find(2usize).selected(), Some(true));
        assert!(menu.find(2usize).visible());

        // "item 1" is typed whole: the space does not choose "Item 2".
        for key in ["i", "t", "e", "m", "space", "1"] {
            menu.press(key, cx);
        }
        assert!(chosen.borrow().is_empty());
        assert_eq!(menu.find(10usize).selected(), Some(true));
    })
    .unwrap();
}

/// The first layout must use the measured submenu width, not its parent's width.
#[isonomic_ui::test]
async fn submenus_with_different_widths_choose_the_side_that_fits(cx: &mut TestAppContext) {
    let (item, submenu) = open_submenu_at(420., 128., 320., cx).await;
    assert!(
        submenu.right() <= item.left(),
        "wide submenu {submenu:?} should open left of {item:?}"
    );

    let (item, submenu) = open_submenu_at(330., 300., 128., cx).await;
    assert!(
        submenu.center().x > item.right(),
        "narrow submenu {submenu:?} should open right of {item:?}"
    );
}
