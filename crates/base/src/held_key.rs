// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A key held down repeats, and an action bound to it runs again on each
//! repeat. A control that acts on Enter or Space marks the press, and a
//! repeat before the key comes up is then left alone, wherever focus has
//! gone meanwhile: choosing in a menu gives focus back to the button that
//! opened it, and the held key must not open the menu again.
//!
//! GPUI runs key bindings before any key listener, and gives an action no
//! event, so the press is remembered here. It is forgotten when
//! [`Root`](crate::Root) sees the key come up, when another key or a mouse
//! button goes down, or after a while. A window without a `Root` never
//! hears keys come up, so presses there are not remembered, and every key
//! down acts as it did before.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{App, Global, KeyUpEvent, KeystrokeEvent, Window, WindowId};

/// Longer than any wait between repeats, so a window that never sees the key
/// come up takes presses again after it.
const LONGEST_REPEAT_GAP: Duration = Duration::from_secs(3);

/// A press a control acted on.
#[derive(Clone)]
struct Press {
    /// When it acted, or last repeated.
    at: Instant,
    /// The key, once the keystroke that acted has been seen.
    key: Option<String>,
}

/// Each window whose `Root` listens for keys coming up, and the press that
/// acted there, while it may still be held.
#[derive(Default)]
struct Pressed(HashMap<WindowId, Option<Press>>);

impl Global for Pressed {}

fn window_id(window: &Window) -> WindowId {
    window.window_handle().window_id()
}

fn press(window: &Window, cx: &App) -> Option<Press> {
    let pressed = cx.try_global::<Pressed>()?;
    pressed.0.get(&window_id(window)).cloned().flatten()
}

fn set(window: &Window, cx: &mut App, press: Option<Press>) {
    if let Some(at) = cx.global_mut::<Pressed>().0.get_mut(&window_id(window)) {
        *at = press;
    }
}

/// Whether Enter or Space is still down from a press a control already
/// acted on, so this run of an action bound to it is a repeat.
pub fn key_down_is_held(window: &Window, cx: &mut App) -> bool {
    let Some(mut press) = press(window, cx) else {
        return false;
    };
    let now = Instant::now();
    let held = now.duration_since(press.at) < LONGEST_REPEAT_GAP;
    press.at = now;
    set(window, cx, held.then_some(press));
    held
}

/// Marks that a control acted on a press of Enter or Space, so repeats are
/// left alone until the key comes up. A pointer or a call from code marks
/// nothing.
pub fn key_acted(window: &Window, cx: &mut App) {
    if !window.last_input_was_keyboard() {
        return;
    }
    if cx
        .try_global::<Pressed>()
        .is_some_and(|pressed| pressed.0.contains_key(&window_id(window)))
    {
        let press = Press {
            at: Instant::now(),
            key: None,
        };
        set(window, cx, Some(press));
    }
}

/// `Root` listens for keys coming up in this window.
pub(crate) fn listen(window: &Window, cx: &mut App) {
    if !cx.has_global::<Pressed>() {
        cx.set_global(Pressed::default());
        cx.observe_keystrokes(seen).detach();
    }
    let id = window_id(window);
    cx.global_mut::<Pressed>().0.entry(id).or_insert(None);
}

/// After each keystroke: the first one after a mark is the key that acted,
/// and any other key means it is no longer repeating.
fn seen(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
    let Some(mut press) = press(window, cx) else {
        return;
    };
    let key = &event.keystroke.key;
    match &press.key {
        None => {
            press.key = Some(key.clone());
            set(window, cx, Some(press));
        }
        Some(held) if held != key => set(window, cx, None),
        Some(_) => {}
    }
}

/// The key came up, or a mouse button went down: the next press counts.
pub(crate) fn forget(window: &Window, cx: &mut App) {
    if press(window, cx).is_some() {
        set(window, cx, None);
    }
}

/// The key came up: the next press counts again.
pub(crate) fn key_released(event: &KeyUpEvent, window: &Window, cx: &mut App) {
    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
        forget(window, cx);
    }
}
