// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::common;
use isonomic_ui::component::{
    button::Button,
    input::{Copy, Input, InputState, SelectAll, Textarea, TextareaState},
    menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem},
    text::{TextView, TextViewState},
};
use isonomic_ui::test::{ClickOptions, TestAppContextExt, TestSupportExt, TestWindowExt};
use isonomic_ui::{
    AnyWindowHandle, App, AppContext, ClipboardItem, Context, Entity, FocusHandle, Focusable as _,
    InputEvent, KeyDownEvent, KeyUpEvent, Keystroke, LongPressEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Role, ScrollDelta, TestAppContext, TouchPhase,
    Window, WindowHandle, actions, base::Root, div, point, prelude::*, px, size,
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

actions!(menu_test, [Save, Unavailable]);
struct Commands {
    saved: bool,
    focus: isonomic_ui::FocusHandle,
}

struct Placement;

/// A scrollable menu whose only submenu item is the last of 31 rows, so it
/// starts scrolled out of the 160px viewport.
struct ScrollableCommands {
    focus: isonomic_ui::FocusHandle,
}

/// 48 options in a menu that shows about five at a time, like a time picker,
/// with `checked` as the current one.
struct ScrollableOptions {
    checked: Option<usize>,
}

fn open_scrollable_options(checked: Option<usize>, cx: &mut TestAppContext) -> AnyWindowHandle {
    let (handle, _) = common::open_window(cx, Some(size(px(640.), px(480.))), |_, cx| {
        cx.new(|_| ScrollableOptions { checked })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("options", cx);
    })
    .unwrap();
    handle.into()
}

/// How far the item `ix` of the open menu sits below the top of the menu.
fn menu_item_top(window: &mut Window, ix: usize) -> Pixels {
    let menu_top = window.find("popup-menu").bounds().top();
    window.within("popup-menu").find(ix).bounds().top() - menu_top
}

const LAST_COMMAND: usize = 32;

/// Commands 0 to 32: 0 and 32 are disabled, 1 is a separator, 30 is ticked.
struct CommandsWithState {
    chosen: Rc<RefCell<Vec<usize>>>,
}

/// A menu with a control of its own that answers Home and End.
struct MenuWithControl {
    control: FocusHandle,
    heard: Rc<RefCell<Vec<String>>>,
}

struct ContextMenuInputs {
    source: Entity<TextareaState>,
    other: Entity<InputState>,
    action_target: Option<FocusHandle>,
}

fn assert_selection_menu(
    source: &Entity<TextareaState>,
    other: &Entity<InputState>,
    window: &mut Window,
    cx: &mut App,
) {
    // The first opening frame can still have laid out the input before the
    // menu takes focus. Always check a subsequent frame as well.
    window.render_frame(cx);
    assert_eq!(window.find("popup-menu").focused(), Some(true));
    assert!(!source.focus_handle(cx).is_focused(window));
    assert!(source.read(cx).has_selection_focus(window, cx));
    assert_eq!(source.read(cx).selected_range(), 6..10);
    assert!(!other.read(cx).has_selection_focus(window, cx));
    assert_eq!(other.read(cx).selected_range(), 0..5);
}

fn press_context_menu_key(handle: AnyWindowHandle, key: &str, cx: &mut TestAppContext) {
    let keystroke = cx.update(|cx| Keystroke::parse_with_os(key, cx.platform_info().os).unwrap());
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(
            KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            }
            .to_platform_input(),
            cx,
        );
    })
    .unwrap();
    // Native key-down and key-up arrive in separate app updates. Process the
    // dismissal subscription before key-up can redraw and refocus the menu.
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    })
    .unwrap();
    cx.run_until_parked();
}

struct LongPressMenus {
    input: Entity<InputState>,
    text: Entity<TextViewState>,
}

fn long_press(window: &mut Window, cx: &mut App, position: Point<Pixels>) {
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        window.dispatch_event(
            LongPressEvent {
                phase,
                start_position: position,
                position,
            }
            .to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    }
}

fn long_press_menus(cx: &mut TestAppContext) -> (WindowHandle<Root>, Entity<LongPressMenus>) {
    cx.update(isonomic_ui::init);
    common::open_window(cx, Some(size(px(640.), px(480.))), |window, cx| {
        cx.new(|cx| LongPressMenus {
            input: cx.new(|cx| InputState::new(window, cx).default_value("quick select")),
            text: cx.new(|cx| TextViewState::markdown("quick select", cx)),
        })
    })
}

struct NestedContextMenus {
    inner_chosen: Rc<Cell<usize>>,
    outer_chosen: Rc<Cell<usize>>,
}

/// A context menu over the whole window, with one submenu.
struct WindowMenu {
    parent_width: f32,
    submenu_width: f32,
}

/// Opens [`WindowMenu`]'s menu at the window's `x` and its submenu, and
/// gives back the submenu item's bounds and the submenu's.
async fn open_submenu_at(
    x: f32,
    parent_width: f32,
    submenu_width: f32,
    cx: &mut TestAppContext,
) -> (isonomic_ui::Bounds<Pixels>, isonomic_ui::Bounds<Pixels>) {
    cx.update(isonomic_ui::init);
    let (handle, _) = common::open_window(cx, Some(size(px(800.), px(480.))), |_, cx| {
        cx.new(|_| WindowMenu {
            parent_width,
            submenu_width,
        })
    });
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        let options = ClickOptions::new()
            .with_offset(point(px(x), px(40.)))
            .with_button(MouseButton::Right);
        window.click_with_options("window-menu", options, cx);
    })
    .unwrap();
    cx.run_until_parked();
    // The pointer rests on the first item, which opens its submenu; the
    // parent is the menu that isn't inside another.
    let parent_menu = |window: &mut Window| {
        window
            .find_all("popup-menu")
            .into_iter()
            .min_by_key(|menu| menu.path().len())
            .expect("the menu")
            .bounds()
    };
    let item = cx
        .update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            let parent = parent_menu(window);
            let item = window
                .find_all(0usize)
                .into_iter()
                .map(|item| item.bounds())
                .find(|bounds| parent.contains(&bounds.center()))
                .expect("the submenu's item");
            if window.try_find("submenu").is_none() {
                window.dispatch_event(
                    MouseMoveEvent {
                        position: item.center(),
                        pressed_button: None,
                        modifiers: Default::default(),
                    }
                    .to_platform_input(),
                    cx,
                );
            }
            item
        })
        .unwrap();
    cx.wait_for(handle.into(), Duration::from_secs(1), |window, _| {
        window.try_find("submenu").is_some()
    })
    .await;
    let submenu = cx
        .update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.find("submenu").bounds()
        })
        .unwrap();
    (item, submenu)
}

mod events;
mod events_2;
mod render;
mod scroll;
