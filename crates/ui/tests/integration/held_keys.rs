// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A key held down repeats. Only its first press counts, in a menu and on the
//! button that opened it.

use std::time::Duration;

use crate::common;
use isonomic_ui::component::{button::Button, menu::DropdownMenu};
use isonomic_ui::test::{TestEventExt, TestSupportExt, TestWindowExt};
use isonomic_ui::{
    AnyWindowHandle, Context, FocusHandle, TestAppContext, Window, actions, div, prelude::*, px,
    size,
};

actions!(held_keys_test, [Choose]);

struct Opener {
    chosen: usize,
    button: FocusHandle,
}

impl Render for Opener {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("workspace")
            .test_support()
            .size_full()
            .p_4()
            .on_action(cx.listener(|this, _: &Choose, _, cx| {
                this.chosen += 1;
                cx.notify();
            }))
            .child(
                Button::new("opener")
                    .label("Open")
                    .track_focus(&self.button)
                    .dropdown_menu(|menu, window, cx| {
                        menu.menu("Choose", Box::new(Choose)).submenu(
                            "More",
                            window,
                            cx,
                            |menu, _, _| menu.menu("Choose again", Box::new(Choose)),
                        )
                    }),
            )
    }
}

fn open(cx: &mut TestAppContext) -> (AnyWindowHandle, isonomic_ui::Entity<Opener>) {
    cx.update(isonomic_ui::init);
    let (handle, view) = common::open_window(cx, Some(size(px(480.), px(360.))), |window, cx| {
        let view = cx.new(|cx| Opener {
            chosen: 0,
            button: cx.focus_handle(),
        });
        view.read(cx).button.clone().focus(window, cx);
        view
    });
    (handle.into(), view)
}

/// Down and up in two app updates, as a real key arrives.
fn tap(handle: AnyWindowHandle, key: &str, cx: &mut TestAppContext) {
    key_down(handle, key, false, cx);
    key_up(handle, key, cx);
}

/// A held key repeats a while after it went down, as on every platform.
fn key_down(handle: AnyWindowHandle, key: &str, is_held: bool, cx: &mut TestAppContext) {
    if is_held {
        cx.executor().advance_clock(Duration::from_millis(300));
    }
    cx.update_window(handle, |_, window, cx| window.key_down(key, is_held, cx))
        .unwrap();
    cx.run_until_parked();
}

fn key_up(handle: AnyWindowHandle, key: &str, cx: &mut TestAppContext) {
    cx.update_window(handle, |_, window, cx| window.key_up(key, cx))
        .unwrap();
    cx.run_until_parked();
}

fn menu_open(handle: AnyWindowHandle, cx: &mut TestAppContext) -> bool {
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        !window.find_all("popup-menu").is_empty()
    })
    .unwrap()
}

#[isonomic_ui::test]
fn holding_the_key_that_chose_does_not_open_the_menu_again(cx: &mut TestAppContext) {
    for key in ["enter", "space"] {
        let (handle, view) = open(cx);
        tap(handle, "space", cx);
        assert!(menu_open(handle, cx), "{key}: the button opens its menu");
        tap(handle, "down", cx);

        key_down(handle, key, false, cx);
        assert_eq!(view.read_with(cx, |view, _| view.chosen), 1, "{key}");
        assert!(!menu_open(handle, cx), "{key}: choosing closes the menu");
        let refocused = cx
            .update_window(handle, |_, window, cx| {
                view.read(cx).button.is_focused(window)
            })
            .unwrap();
        assert!(refocused, "{key}: focus goes back to the button");

        for _ in 0..3 {
            key_down(handle, key, true, cx);
        }
        key_up(handle, key, cx);
        assert!(
            !menu_open(handle, cx),
            "{key}: the held key does not reopen it"
        );
        assert_eq!(view.read_with(cx, |view, _| view.chosen), 1, "{key}");

        // A new press still works.
        tap(handle, key, cx);
        assert!(menu_open(handle, cx), "{key}: a new press opens it");
    }
}

#[isonomic_ui::test]
fn holding_enter_on_a_submenu_does_not_choose_in_it(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    tap(handle, "enter", cx);
    assert!(menu_open(handle, cx));
    tap(handle, "down", cx);
    tap(handle, "down", cx);

    key_down(handle, "enter", false, cx);
    for _ in 0..3 {
        key_down(handle, "enter", true, cx);
    }
    key_up(handle, "enter", cx);
    assert_eq!(view.read_with(cx, |view, _| view.chosen), 0);
    assert!(menu_open(handle, cx));
}

/// Key downs sent at once with no key up between, as tests send them, are
/// each a new press.
#[isonomic_ui::test]
fn a_second_press_without_a_key_up_still_counts(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    tap(handle, "enter", cx);
    tap(handle, "down", cx);
    key_down(handle, "enter", false, cx);
    assert_eq!(view.read_with(cx, |view, _| view.chosen), 1);
    key_down(handle, "enter", false, cx);
    assert!(menu_open(handle, cx), "the second press opens the menu");
}

/// A different key going down while the first is held is a new press.
#[isonomic_ui::test]
fn rolling_from_enter_to_space_presses_space(cx: &mut TestAppContext) {
    let (handle, view) = open(cx);
    tap(handle, "space", cx);
    tap(handle, "down", cx);
    key_down(handle, "enter", false, cx);
    assert_eq!(view.read_with(cx, |view, _| view.chosen), 1);
    cx.executor().advance_clock(Duration::from_millis(300));
    key_down(handle, "space", false, cx);
    assert!(menu_open(handle, cx), "space opens the menu");
}
