// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A key held down repeats, and an action bound to it runs again on each
//! repeat. A control that acts on Enter or Space marks the press, and a
//! repeat before the key comes up is then left alone, wherever focus has
//! gone meanwhile: choosing in a menu gives focus back to the button that
//! opened it, and the held key must not open the menu again.
//!
//! GPUI runs key bindings before any key listener and gives an action no
//! event, so whether a key down repeats is worked out here, before the
//! bindings run, from the keys seen so far. A key down counts as a repeat
//! only if it is the key that acted, it has not come up, no other key or
//! mouse button went down since, and it comes as late as a platform's first
//! repeat does, or as soon as the next ones do. Keys pressed by a test
//! without a key up in between, at once, are each a new press. A window
//! without a [`Root`](crate::Root) never hears keys come up, so nothing is
//! marked there.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{App, Global, KeyUpEvent, KeystrokeEvent, Window, WindowId};

/// No platform repeats a key sooner than this after it went down; a second
/// key down sooner is a new press whose key up was not sent.
const EARLIEST_FIRST_REPEAT: Duration = Duration::from_millis(100);

/// Longer than any platform waits before or between repeats.
const LONGEST_REPEAT_GAP: Duration = Duration::from_secs(2);

/// A press a control acted on.
struct Press {
    key: String,
    /// When it acted, or last repeated.
    at: Instant,
    repeating: bool,
}

#[derive(Default)]
struct WindowKeys {
    /// The key of the key down being handled.
    key: Option<String>,
    /// Whether that key down repeats `press`.
    repeat: bool,
    press: Option<Press>,
}

/// Each window whose `Root` listens for keys coming up.
#[derive(Default)]
struct Pressed(HashMap<WindowId, WindowKeys>);

impl Global for Pressed {}

fn keys<'a>(window: &Window, cx: &'a mut App) -> Option<&'a mut WindowKeys> {
    let id = window.window_handle().window_id();
    if !cx.has_global::<Pressed>() {
        return None;
    }
    cx.global_mut::<Pressed>().0.get_mut(&id)
}

/// Whether the Enter or Space being handled is the key a control already
/// acted on, still held down, so this run of an action bound to it is a
/// repeat.
pub fn key_down_is_held(window: &Window, cx: &mut App) -> bool {
    keys(window, cx).is_some_and(|keys| keys.repeat)
}

/// Marks that a control acted on the key being handled, so its repeats are
/// left alone until it comes up. A pointer or a call from code marks
/// nothing.
pub fn key_acted(window: &Window, cx: &mut App) {
    if !window.last_input_was_keyboard() {
        return;
    }
    let now = cx.background_executor().now();
    if let Some(keys) = keys(window, cx)
        && let Some(key) = keys.key.clone()
        && !keys.repeat
    {
        keys.press = Some(Press {
            key,
            at: now,
            repeating: false,
        });
    }
}

/// `Root` listens for keys coming up in this window.
pub(crate) fn listen(window: &Window, cx: &mut App) {
    if !cx.has_global::<Pressed>() {
        cx.set_global(Pressed::default());
        cx.intercept_keystrokes(key_down).detach();
    }
    let id = window.window_handle().window_id();
    cx.global_mut::<Pressed>().0.entry(id).or_default();
}

/// Before the bindings for each key down run.
fn key_down(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
    let now = cx.background_executor().now();
    let Some(keys) = keys(window, cx) else {
        return;
    };
    let key = &event.keystroke.key;
    keys.repeat = keys.press.as_mut().is_some_and(|press| {
        let gap = now.saturating_duration_since(press.at);
        let repeat = press.key == *key
            && gap < LONGEST_REPEAT_GAP
            && (press.repeating || gap >= EARLIEST_FIRST_REPEAT);
        press.at = now;
        press.repeating = true;
        repeat
    });
    if !keys.repeat {
        keys.press = None;
    }
    keys.key = Some(key.clone());
}

/// A mouse button went down, or the window's content went away: the next
/// key down is a new press.
pub(crate) fn forget(window: &Window, cx: &mut App) {
    if let Some(keys) = keys(window, cx) {
        keys.press = None;
        keys.repeat = false;
    }
}

/// A key came up: if it was the one that acted, the next press counts.
pub(crate) fn key_released(event: &KeyUpEvent, window: &Window, cx: &mut App) {
    if let Some(keys) = keys(window, cx)
        && keys
            .press
            .as_ref()
            .is_some_and(|press| press.key == event.keystroke.key)
    {
        keys.press = None;
        keys.repeat = false;
    }
}
