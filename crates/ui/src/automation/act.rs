// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pointer and keyboard input, sent through the window's own event dispatch
//! with the same steps as the kit's test helpers ([`TestWindowExt`]), so a
//! port call and a headless test press a control the same way. Each step
//! completes a frame, so hit testing sees what the last step drew.

use serde_json::{Value, json};

use super::{
    request::Request,
    tree::{self, Found},
};
use crate::{
    App, InputEvent as _, Keystroke, MouseButton, Pixels, Point, ScrollDelta, ScrollEvent, Window,
    point, px,
    test::{TestWindowExt as _, mouse_down, mouse_up, move_pointer},
};

/// The actions `act` takes.
pub(crate) const ACTIONS: &[&str] = &[
    "click", "double", "right", "hover", "press", "release", "drag_to", "scroll", "focus",
];

fn button(request: &Request) -> Result<MouseButton, String> {
    match request.str("button")?.unwrap_or("left") {
        "left" => Ok(MouseButton::Left),
        "right" => Ok(MouseButton::Right),
        "middle" => Ok(MouseButton::Middle),
        other => Err(format!(
            "unknown button {other:?}; use left, right or middle"
        )),
    }
}

/// Where on `found` the pointer goes: its center, or `offset` from its
/// top-left corner.
fn position(found: &Found, request: &Request) -> Result<Point<Pixels>, String> {
    if !found.visible {
        return Err(format!(
            "{} is not visible in the last frame; scroll it into view first",
            found.path
        ));
    }
    match request.pair("offset")? {
        None => Ok(found.bounds.center()),
        Some((x, y)) => {
            let size = found.bounds.size;
            if x < 0. || y < 0. || px(x) >= size.width || px(y) >= size.height {
                return Err(format!(
                    "offset [{x}, {y}] is outside {} ({:?})",
                    found.path, size
                ));
            }
            Ok(found.bounds.origin + point(px(x), px(y)))
        }
    }
}

fn click(window: &mut Window, at: Point<Pixels>, button: MouseButton, count: usize, cx: &mut App) {
    let modifiers = window.modifiers();
    move_pointer(window, at, None, modifiers, cx);
    for click_count in 1..=count {
        mouse_down(window, at, button, click_count, modifiers, cx);
        mouse_up(window, at, button, click_count, modifiers, cx);
    }
}

/// `act`: one action on one element.
pub(crate) fn act(request: &Request, window: &mut Window, cx: &mut App) -> Result<Value, String> {
    let action = request.require_str("action")?;
    if !ACTIONS.contains(&action) {
        return Err(format!(
            "unknown action {action:?}; use one of {}",
            ACTIONS.join(", ")
        ));
    }
    window.render_frame(cx);
    let target = tree::find_one(window, &request.require_target("target")?)?;
    let modifiers = window.modifiers();
    match action {
        "click" => click(window, position(&target, request)?, button(request)?, 1, cx),
        "double" => click(window, position(&target, request)?, button(request)?, 2, cx),
        "right" => click(
            window,
            position(&target, request)?,
            MouseButton::Right,
            1,
            cx,
        ),
        "hover" => move_pointer(window, position(&target, request)?, None, modifiers, cx),
        "press" => {
            let at = position(&target, request)?;
            move_pointer(window, at, None, modifiers, cx);
            mouse_down(window, at, button(request)?, 1, modifiers, cx);
        }
        "release" => {
            let at = position(&target, request)?;
            mouse_up(window, at, button(request)?, 1, modifiers, cx);
        }
        "drag_to" => {
            let to = tree::find_one(window, &request.require_target("to")?)?;
            let from = position(&target, request)?;
            if !to.visible {
                return Err(format!("{} is not visible in the last frame", to.path));
            }
            window.drag(from, to.bounds.center(), cx);
        }
        "scroll" => {
            let (dx, dy) = request
                .pair("delta")?
                .ok_or("scroll needs \"delta\": [dx, dy] in pixels")?;
            let at = position(&target, request)?;
            move_pointer(window, at, None, modifiers, cx);
            window.dispatch_event(
                ScrollEvent {
                    position: at,
                    delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
                    modifiers,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            );
            window.render_frame(cx);
        }
        _ => focus(window, &target, cx)?,
    }
    window.render_frame(cx);
    // The same element as the frame now shows it, or null once it is gone.
    let after = tree::refresh(window, &target);
    Ok(json!({
        "action": action,
        "target": after.as_ref().map(Found::json).unwrap_or(Value::Null),
    }))
}

/// Moves focus to `target` along the window's tab order, as a person
/// pressing Tab would, so focus lands only where the keyboard can reach.
fn focus(window: &mut Window, target: &Found, cx: &mut App) -> Result<(), String> {
    if target.element.is_none() {
        return Err(format!(
            "{} is drawn text; focus needs an element target",
            target.path
        ));
    }
    let focused = |window: &Window| -> Result<Option<bool>, String> {
        let now = tree::refresh(window, target)
            .ok_or_else(|| format!("{} is no longer drawn", target.path))?;
        Ok(now.element.and_then(|element| element.focus_state()))
    };
    if focused(window)?.is_none() {
        return Err(format!(
            "{} has no observed focus binding, so the port cannot tell when it has focus",
            target.path
        ));
    }
    let stops = crate::base::test_support::snapshots(window).len() + 2;
    for _ in 0..stops {
        if focused(window)? == Some(true) {
            return Ok(());
        }
        window.focus_next(cx);
        window.render_frame(cx);
    }
    Err(format!(
        "{} did not take focus along the tab order; it may not be a tab stop",
        target.path
    ))
}

fn keystroke(source: &str, cx: &App) -> Result<(), String> {
    if source.trim().is_empty() {
        return Err("bad keystroke \"\": name a key, such as \"enter\"".into());
    }
    Keystroke::parse_with_os(source, cx.platform_info().os)
        .map(|_| ())
        .map_err(|error| format!("bad keystroke {source:?}: {error}"))
}

/// `key`: one keystroke, as `"cmd-a"`, or a list of them, to the focus.
pub(crate) fn key(request: &Request, window: &mut Window, cx: &mut App) -> Result<Value, String> {
    let keys: Vec<String> = match request.args.get("keys") {
        Some(Value::String(one)) => vec![one.clone()],
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| "\"keys\" holds keystrokes as strings".to_string())
            })
            .collect::<Result<_, _>>()?,
        _ => return Err("key needs \"keys\": a keystroke such as \"cmd-a\", or a list".into()),
    };
    for source in &keys {
        keystroke(source, cx)?;
    }
    for source in &keys {
        window.press(source, cx);
    }
    Ok(json!({ "keys": keys }))
}

/// `type`: text to the focus, one character at a time.
pub(crate) fn type_text(
    request: &Request,
    window: &mut Window,
    cx: &mut App,
) -> Result<Value, String> {
    let text = request.require_str("text")?;
    window.input(text, cx);
    Ok(json!({ "typed": text.chars().count() }))
}
