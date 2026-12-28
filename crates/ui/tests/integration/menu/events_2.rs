use super::*;

/// The check a menu draws beside an item is its state for assistive
/// technology too, so a screen reader can say which option is chosen. An
/// option left unchecked says so, and a plain command has no check state.
#[isonomic_ui::test]
fn a_checked_menu_item_reports_its_check(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, _) = common::open_window(cx, Some(size(px(640.), px(480.))), |_, cx| {
        cx.new(|_| Placement)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("placement", cx);
        let menu = window.within("popup-menu");
        assert_eq!(menu.find(0usize).checked(), Some(true));
        assert_eq!(menu.find(1usize).checked(), Some(false));
        assert_eq!(menu.find(3usize).checked(), None);
    })
    .unwrap();
}

#[isonomic_ui::test]
fn activating_a_submenu_enters_it_without_dismissing_its_parent(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    for keyboard in [false, true] {
        let (handle, commands) =
            common::open_window(cx, Some(size(px(640.), px(480.))), |window, cx| {
                let view = cx.new(|cx| Commands {
                    saved: false,
                    focus: cx.focus_handle(),
                });
                view.read(cx).focus.clone().focus(window, cx);
                view
            });
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("commands", cx);
            if keyboard {
                let mut menu = window.within("popup-menu");
                menu.press("down", cx);
                menu.press("down", cx);
                assert_eq!(menu.find(2usize).selected(), Some(true));
                menu.press("enter", cx);
            } else {
                window.within("popup-menu").click(2usize, cx);
            }
            assert_eq!(
                window.within("submenu").find("popup-menu").focused(),
                Some(true)
            );
            assert_eq!(window.within("submenu").find(0usize).selected(), Some(true));
            assert_eq!(window.find_all("popup-menu").len(), 2);
            assert!(!commands.read(cx).saved);
        })
        .unwrap();
        press_context_menu_key(handle.into(), "enter", cx);
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(commands.read(cx).saved);
            assert!(window.try_find("popup-menu").is_none());
            assert_eq!(window.find("workspace").focused(), Some(true));

            window.click("commands", cx);
            window.within("popup-menu").hover(3usize, cx);
            window.press("enter", cx);
            assert_eq!(window.find_all("popup-menu").len(), 2);
            assert_eq!(
                window.within("submenu").find("popup-menu").focused(),
                Some(false)
            );
        })
        .unwrap();
        press_context_menu_key(handle.into(), "escape", cx);
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("popup-menu").is_none());
            assert_eq!(window.find("workspace").focused(), Some(true));
        })
        .unwrap();
    }
}

#[isonomic_ui::test]
fn submenu_activation_skips_disabled_items(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, commands) = common::open_window(cx, Some(size(px(640.), px(480.))), |_, cx| {
        cx.new(|cx| Commands {
            saved: false,
            focus: cx.focus_handle(),
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("commands", cx);
        // Hover can select a disabled row, but confirmation must not execute it.
        window.within("popup-menu").hover(0usize, cx);
        window.press("enter", cx);
        assert!(window.try_find("popup-menu").is_some());
        assert!(!commands.read(cx).saved);
        window.within("popup-menu").click(4usize, cx);
        assert_eq!(window.within("submenu").find(1usize).selected(), Some(true));
        window.within("submenu").hover(0usize, cx);
        window.press("enter", cx);
        assert_eq!(window.find_all("popup-menu").len(), 2);
        assert!(!commands.read(cx).saved);
    })
    .unwrap();
}

/// Space chooses the item the keys are on and closes the menu.
#[isonomic_ui::test]
async fn space_chooses_a_menu_item(cx: &mut TestAppContext) {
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
        window.within("popup-menu").press("home", cx);
        window.within("popup-menu").press("space", cx);
        assert_eq!(*chosen.borrow(), [2]);
    })
    .unwrap();
    cx.wait_for(handle.into(), Duration::from_secs(1), |window, _| {
        window.try_find("popup-menu").is_none()
    })
    .await;
    assert_eq!(*chosen.borrow(), [2]);
}

/// Assistive technology hears which items are disabled, and that a separator
/// is not an item.
#[isonomic_ui::test]
fn disabled_items_and_separators_say_what_they_are(cx: &mut TestAppContext) {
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
        let menu = window.within("popup-menu");
        assert_eq!(menu.find(0usize).role(), Some(Role::MenuItem));
        assert_eq!(menu.find(0usize).disabled(), Some(true));
        assert_eq!(menu.find(1usize).role(), Some(Role::Splitter));
        assert_ne!(menu.find(1usize).disabled(), Some(true));
        assert_ne!(menu.find(2usize).disabled(), Some(true));
    })
    .unwrap();
}

/// Pointing at another item closes a submenu the keyboard had entered, so the
/// parent menu must take focus back for its keys to keep working.
#[isonomic_ui::test]
fn hovering_away_from_a_keyboard_entered_submenu_refocuses_its_parent(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, inputs) = common::open_window(cx, Some(size(px(640.), px(480.))), |window, cx| {
        cx.new(|cx| ContextMenuInputs {
            source: cx.new(|cx| TextareaState::new(window, cx).context_menu(false)),
            other: cx.new(|cx| InputState::new(window, cx)),
            action_target: None,
        })
    });
    let source_id = inputs.read_with(cx, |inputs, _| ("input", inputs.source.entity_id()));
    let mut press = Point::default();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        press = window.find(source_id).bounds().center();
        window.right_click(source_id, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        window.press("down", cx);
        // There is room on the right, so the submenu opens there.
        window.press("right", cx);
        window.render_frame(cx);
        assert_eq!(
            window.within("submenu").find("popup-menu").focused(),
            Some(true)
        );

        // The menu opens at the press, so its first item lies just below it.
        let parent = window
            .find_all("popup-menu")
            .into_iter()
            .map(|menu| menu.bounds())
            .find(|bounds| bounds.contains(&(press + point(px(8.), px(8.)))))
            .unwrap();
        let first_item = window
            .find_all(0usize)
            .into_iter()
            .map(|item| item.bounds())
            .find(|bounds| parent.contains(&bounds.center()))
            .unwrap();
        window.dispatch_event(
            MouseMoveEvent {
                position: first_item.center(),
                pressed_button: None,
                modifiers: Default::default(),
            }
            .to_platform_input(),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("submenu").is_none());
        window.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("popup-menu").is_none());
    })
    .unwrap();
}

/// A finger has no right button, so a long press opens the same menu.
#[isonomic_ui::test]
fn long_press_opens_the_context_menu(cx: &mut TestAppContext) {
    let (handle, _) = long_press_menus(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let row = window.find("row").bounds();
        long_press(window, cx, row.center());
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("popup-menu").is_some());
    })
    .unwrap();
}

/// An input inside the trigger keeps its own long press.
#[isonomic_ui::test]
fn long_press_on_an_input_in_a_context_menu_trigger_selects(cx: &mut TestAppContext) {
    let (handle, view) = long_press_menus(cx);
    let input = view.read_with(cx, |view, _| view.input.clone());
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let bounds = window.find("row-input").bounds();
        long_press(
            window,
            cx,
            point(bounds.left() + px(24.), bounds.center().y),
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(input.read(cx).selected_range(), 0..5);
        assert!(window.try_find("popup-menu").is_none());
    })
    .unwrap();
}

/// Window-level text selection takes priority over the trigger's menu.
#[isonomic_ui::test]
fn long_press_on_text_in_a_context_menu_trigger_selects(cx: &mut TestAppContext) {
    let (handle, _) = long_press_menus(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let bounds = window.find("text-row").bounds();
        long_press(
            window,
            cx,
            point(bounds.left() + px(24.), bounds.top() + px(10.)),
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            isonomic_ui::base::TextSelection::selected_text(window, cx).trim(),
            "quick"
        );
        assert!(isonomic_ui::base::TextSelection::touch_selection(window, cx).is_some());
        assert!(window.try_find("popup-menu").is_none());
    })
    .unwrap();
}

/// Blank space in a selectable text row still opens the object's menu.
#[isonomic_ui::test]
fn long_press_on_blank_space_in_a_text_trigger_opens_the_menu(cx: &mut TestAppContext) {
    let (handle, _) = long_press_menus(cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let bounds = window.find("text-row").bounds();
        long_press(
            window,
            cx,
            point(bounds.right() - px(12.), bounds.bottom() - px(12.)),
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(isonomic_ui::base::TextSelection::selected_text(window, cx).is_empty());
        assert!(window.try_find("popup-menu").is_some());
    })
    .unwrap();
}

#[isonomic_ui::test]
fn nested_context_menu_uses_the_innermost_right_click_target(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let inner_chosen = Rc::new(Cell::new(0));
    let outer_chosen = Rc::new(Cell::new(0));
    let (handle, _) = common::open_window(cx, Some(size(px(640.), px(480.))), |_, cx| {
        cx.new(|_| NestedContextMenus {
            inner_chosen: inner_chosen.clone(),
            outer_chosen: outer_chosen.clone(),
        })
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.right_click("share", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let mut menu = window.within("popup-menu");
        assert!(menu.find_by_label("Copy link").visible());
        assert!(menu.try_find_by_label("Remove card").is_none());
        menu.press("down", cx);
        assert_eq!(menu.find_by_label("Copy link").selected(), Some(true));
    })
    .unwrap();
    press_context_menu_key(handle.into(), "enter", cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("popup-menu").is_none());
        assert_eq!(inner_chosen.get(), 1);
        assert_eq!(outer_chosen.get(), 0);
        window.right_click("card-title", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let menu = window.within("popup-menu");
        assert!(menu.find_by_label("Remove card").visible());
        assert!(menu.try_find_by_label("Copy link").is_none());
    })
    .unwrap();
    press_context_menu_key(handle.into(), "escape", cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("popup-menu").is_none());
        assert_eq!(inner_chosen.get(), 1);
        assert_eq!(outer_chosen.get(), 0);
        window.right_click("card-title", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let mut menu = window.within("popup-menu");
        menu.press("down", cx);
        assert_eq!(menu.find_by_label("Remove card").selected(), Some(true));
    })
    .unwrap();
    press_context_menu_key(handle.into(), "enter", cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("popup-menu").is_none());
        assert_eq!(inner_chosen.get(), 1);
        assert_eq!(outer_chosen.get(), 1);
    })
    .unwrap();
}

/// A submenu with room on the right opens there, though its menu is within
/// the 500 px cap on a menu's width of the window's right edge.
#[isonomic_ui::test]
async fn a_submenu_with_room_opens_on_the_right(cx: &mut TestAppContext) {
    let (item, submenu) = open_submenu_at(400., 128., 128., cx).await;
    assert!(
        item.left() + px(500.) > px(800.) && item.right() + submenu.size.width < px(800.),
        "the menu {item:?} is within 500 px of the right edge, with room after it"
    );
    assert!(
        submenu.center().x > item.right(),
        "the submenu {submenu:?} opens right of {item:?}"
    );
}

/// A submenu without room on the right opens on the left.
#[isonomic_ui::test]
async fn a_submenu_by_the_window_s_edge_opens_on_the_left(cx: &mut TestAppContext) {
    let (item, submenu) = open_submenu_at(790., 128., 128., cx).await;
    assert!(
        submenu.center().x < item.left(),
        "the submenu {submenu:?} opens left of {item:?}"
    );
}
