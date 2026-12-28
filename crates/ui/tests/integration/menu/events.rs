use super::*;

#[isonomic_ui::test]
async fn menu_skips_disabled_commands_confirms_and_restores_focus(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, _) = common::open_window(cx, Some(size(px(640.), px(480.))), |window, cx| {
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
        assert_eq!(window.find("popup-menu").focused(), Some(true));
        window.within("popup-menu").click(0usize, cx);
        assert!(window.find("unsaved").visible());
        window.within("popup-menu").press("down", cx);
        assert_eq!(
            window.within("popup-menu").find(1usize).selected(),
            Some(true)
        );
        window.within("popup-menu").press("enter", cx);
    })
    .unwrap();
    cx.wait_for(handle.into(), Duration::from_secs(1), |window, _| {
        window.try_find("popup-menu").is_none() && window.try_find("saved").is_some()
    })
    .await;
    cx.update_window(handle.into(), |_, window, cx| {
        assert_eq!(window.find("workspace").focused(), Some(true));
        window.click("commands", cx);
        window.press("escape", cx);
    })
    .unwrap();
    cx.wait_for(handle.into(), Duration::from_secs(1), |window, _| {
        window.try_find("popup-menu").is_none()
    })
    .await;
}

#[isonomic_ui::test]
async fn hovering_submenu_opens_and_clicking_item_dismisses_the_chain(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, _) = common::open_window(cx, Some(size(px(640.), px(480.))), |window, cx| {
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
        let mut menu = window.within("popup-menu");
        menu.hover(2usize, cx);
        assert_eq!(menu.find(2usize).selected(), Some(true));
    })
    .unwrap();
    // Submenus already own a native "submenu" identity scope.
    cx.wait_for(handle.into(), Duration::from_secs(1), |window, _| {
        window.try_find("submenu").is_some()
    })
    .await;
    cx.update_window(handle.into(), |_, window, cx| {
        assert_eq!(
            window.within("submenu").find(0usize).label(),
            Some("Save copy")
        );
        window.within("submenu").click(0usize, cx);
    })
    .unwrap();
    cx.wait_for(handle.into(), Duration::from_secs(1), |window, _| {
        window.try_find("saved").is_some()
    })
    .await;
    cx.update_window(handle.into(), |_, window, _| {
        assert!(window.try_find("submenu").is_none());
        assert!(window.try_find("popup-menu").is_none());
    })
    .unwrap();
}

/// A focused control inside a menu gets Home, End and Space, and the menu
/// neither moves nor chooses.
#[isonomic_ui::test]
fn a_control_inside_a_menu_keeps_its_keys(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let heard = Rc::<RefCell<Vec<String>>>::default();
    let (handle, view) = common::open_window(cx, Some(size(px(640.), px(480.))), {
        let heard = heard.clone();
        |_, cx| {
            cx.new(|cx| MenuWithControl {
                control: cx.focus_handle(),
                heard,
            })
        }
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("view", cx);
        window.render_frame(cx);
        view.read(cx).control.clone().focus(window, cx);
        window.render_frame(cx);
        for key in ["home", "end", "space"] {
            window.press(key, cx);
        }
        assert_eq!(*heard.borrow(), ["home", "end", "space"]);
        let menu = window.within("popup-menu");
        assert_ne!(menu.find(0usize).selected(), Some(true));
        assert_ne!(menu.find(1usize).selected(), Some(true));
    })
    .unwrap();
}

#[isonomic_ui::test]
fn context_menu_preserves_only_its_inputs_selection_and_keyboard_actions(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, inputs) = common::open_window(cx, Some(size(px(640.), px(480.))), |window, cx| {
        cx.new(|cx| ContextMenuInputs {
            source: cx.new(|cx| TextareaState::new(window, cx).context_menu(false)),
            other: cx.new(|cx| InputState::new(window, cx)),
            action_target: None,
        })
    });
    let (source, other) = inputs.read_with(cx, |inputs, _| {
        (inputs.source.clone(), inputs.other.clone())
    });
    let source_id = ("input", source.entity_id());
    cx.update_window(handle.into(), |_, window, cx| {
        window.activate_window();
        window.click("other-input", cx);
        window.input("other", cx);
        window.press("secondary-a", cx);
        window.click(source_id, cx);
        window.input("alpha\ncopy", cx);
        for _ in 0..4 {
            window.press("shift-left", cx);
        }
    })
    .unwrap();
    cx.run_until_parked();

    // First use automatic ownership, then an explicit action target for Copy.
    for explicit_target in [false, true] {
        inputs.update(cx, |inputs, cx| {
            inputs.action_target = explicit_target.then(|| source.focus_handle(cx));
            cx.notify();
        });
        cx.update_window(handle.into(), |_, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string("stale".into()));
            window.right_click(source_id, cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            assert_selection_menu(&source, &other, window, cx);
            if !explicit_target {
                // Replace the menu at a point inside the same input, outside
                // the old menu's bounds.
                let position = source.read(cx).input_bounds().origin + point(px(4.), px(4.));
                window.dispatch_event(
                    MouseDownEvent {
                        button: MouseButton::Right,
                        position,
                        click_count: 1,
                        first_mouse: false,
                        modifiers: Default::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
                window.dispatch_event(
                    MouseUpEvent {
                        button: MouseButton::Right,
                        position,
                        click_count: 1,
                        modifiers: Default::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
            }
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            assert_selection_menu(&source, &other, window, cx);
            window.press("down", cx);
            assert_eq!(
                window.within("popup-menu").find(0usize).selected(),
                Some(true)
            );
            if !explicit_target {
                window.press("down", cx);
                window.press("right", cx);
                assert_eq!(
                    window.within("submenu").find("popup-menu").focused(),
                    Some(true)
                );
                assert!(source.read(cx).has_selection_focus(window, cx));
            }
        })
        .unwrap();
        press_context_menu_key(
            handle.into(),
            if explicit_target { "enter" } else { "escape" },
            cx,
        );
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            assert!(window.try_find("popup-menu").is_none());
            assert!(
                source.focus_handle(cx).is_focused(window),
                "focus must return to the source after explicit_target={explicit_target}: focused={:?}, source={:?}",
                window.focused(cx),
                source.focus_handle(cx),
            );
            assert_eq!(source.read(cx).selected_range(), 6..10);
            assert_eq!(
                cx.read_from_clipboard().unwrap().text().as_deref(),
                Some(if explicit_target { "copy" } else { "stale" })
            );
        })
        .unwrap();
    }

    cx.update_window(handle.into(), |_, window, cx| {
        window.right_click("unrelated-menu", cx)
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("popup-menu").focused(), Some(true));
        assert!(!source.read(cx).has_selection_focus(window, cx));
        assert!(!other.read(cx).has_selection_focus(window, cx));
    })
    .unwrap();
    press_context_menu_key(handle.into(), "escape", cx);
    cx.update_window(handle.into(), |_, window, cx| {
        window.right_click(source_id, cx)
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        assert_selection_menu(&source, &other, window, cx);
        window.hover("other-input", cx);
        let position = window.find("other-input").bounds().center();
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                first_mouse: false,
                modifiers: Default::default(),
            }
            .to_platform_input(),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        let position = window.find("other-input").bounds().center();
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                modifiers: Default::default(),
            }
            .to_platform_input(),
            cx,
        );
        window.press("secondary-a", cx);
        window.input("destination", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("popup-menu").is_none());
        assert_eq!(window.find("other-input").focused(), Some(true));
        assert_eq!(other.read(cx).value().as_ref(), "destination");
        assert_eq!(source.read(cx).value().as_ref(), "alpha\ncopy");
        assert!(!source.read(cx).has_selection_focus(window, cx));
    })
    .unwrap();
}

#[isonomic_ui::test]
fn right_click_on_unfocused_input_keeps_selection(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, inputs) = common::open_window(cx, Some(size(px(640.), px(480.))), |window, cx| {
        cx.new(|cx| ContextMenuInputs {
            source: cx.new(|cx| TextareaState::new(window, cx).context_menu(false)),
            other: cx.new(|cx| InputState::new(window, cx)),
            action_target: None,
        })
    });
    let source = inputs.read_with(cx, |inputs, _| inputs.source.clone());
    let source_id = ("input", source.entity_id());
    cx.update_window(handle.into(), |_, window, cx| {
        source.update(cx, |state, cx| {
            state.set_value("alpha\ncopy", window, cx);
            state.set_selected_range(6..10, cx);
        });
        window.click("other-input", cx);
        window.render_frame(cx);
        assert!(!source.focus_handle(cx).is_focused(window));
        window.right_click(source_id, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("popup-menu").focused(), Some(true));
        assert_eq!(source.read(cx).selected_range(), 6..10);
        assert!(
            source.read(cx).has_selection_focus(window, cx),
            "the newly focused input was missed by ContextMenu ownership lookup"
        );
    })
    .unwrap();
}

#[isonomic_ui::test]
fn submenu_select_all_uses_the_parent_input_action_target(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (handle, inputs) = common::open_window(cx, Some(size(px(640.), px(480.))), |window, cx| {
        cx.new(|cx| ContextMenuInputs {
            source: cx.new(|cx| TextareaState::new(window, cx).context_menu(false)),
            other: cx.new(|cx| InputState::new(window, cx)),
            action_target: None,
        })
    });
    let (source, other) = inputs.read_with(cx, |inputs, _| {
        (inputs.source.clone(), inputs.other.clone())
    });
    let source_id = ("input", source.entity_id());
    inputs.update(cx, |inputs, cx| {
        inputs.action_target = Some(source.focus_handle(cx));
        cx.notify();
    });
    cx.update_window(handle.into(), |_, window, cx| {
        source.update(cx, |state, cx| {
            state.set_value("alpha\ncopy", window, cx);
            state.set_selected_range(6..10, cx);
        });
        window.click("other-input", cx);
        window.input("other", cx);
        window.right_click(source_id, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.press("down", cx);
        window.press("down", cx);
        window.press("right", cx);
        window
            .within("submenu")
            .within("popup-menu")
            .hover(1usize, cx);
    })
    .unwrap();
    cx.run_until_parked();
    // Native pointer events run in separate app updates. Let dismissal
    // subscriptions run before another frame can refocus the open menu.
    cx.update_window(handle.into(), |_, window, cx| {
        let position = window
            .within("submenu")
            .within("popup-menu")
            .find(1usize)
            .bounds()
            .center();
        window.dispatch_event(
            MouseDownEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                first_mouse: false,
                modifiers: Default::default(),
            }
            .to_platform_input(),
            cx,
        );
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        let position = window
            .within("submenu")
            .within("popup-menu")
            .find(1usize)
            .bounds()
            .center();
        window.dispatch_event(
            MouseUpEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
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
        assert!(window.try_find("popup-menu").is_none());
        assert_eq!(source.read(cx).selected_range(), 0..10);
        assert_eq!(source.read(cx).value().as_ref(), "alpha\ncopy");
        assert_eq!(other.read(cx).value().as_ref(), "other");
        assert!(source.focus_handle(cx).is_focused(window));
    })
    .unwrap();
}
