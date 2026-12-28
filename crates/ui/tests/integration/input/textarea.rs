// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Application-facing multiline editing and viewport regressions.
use isonomic_ui::{
    App, AppContext, ClipboardItem, Context, ElementId, Entity, InputEvent as _, Modifiers,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ScrollDelta,
    Subscription, TestAppContext, Window, WindowHandle,
    component::input::{Input, InputEvent, InputState, Textarea, TextareaState},
    div, point,
    prelude::*,
    px, size,
    test::{TestSupportExt, TestWindowExt},
};

use crate::common;

#[cfg(target_os = "macos")]
const START: &str = "cmd-up";
#[cfg(not(target_os = "macos"))]
const START: &str = "ctrl-home";
#[cfg(target_os = "macos")]
const END: &str = "cmd-down";
#[cfg(not(target_os = "macos"))]
const END: &str = "ctrl-end";

#[cfg(target_os = "macos")]
const WORD_MODIFIER: &str = "alt";
#[cfg(not(target_os = "macos"))]
const WORD_MODIFIER: &str = "ctrl";
#[cfg(target_os = "macos")]
const LINE_END: &str = "cmd-right";
#[cfg(not(target_os = "macos"))]
const LINE_END: &str = "end";
#[cfg(target_os = "macos")]
const LINE_START: &str = "cmd-left";
#[cfg(not(target_os = "macos"))]
const LINE_START: &str = "home";

struct Composer {
    text: Entity<TextareaState>,
    height: Option<Pixels>,
    enters: Vec<(bool, bool, String)>,
    _subscription: Subscription,
}

fn composer(
    cx: &mut TestAppContext,
    configure: impl FnOnce(TextareaState) -> TextareaState,
) -> (
    WindowHandle<isonomic_ui::base::Root>,
    Entity<Composer>,
    Entity<TextareaState>,
) {
    cx.update(isonomic_ui::init);
    let (window, view) = common::open_window(cx, Some(size(px(480.), px(480.))), |window, cx| {
        cx.new(|cx| {
            let text = cx.new(|cx| configure(TextareaState::new(window, cx)));
            let subscription = cx.subscribe(&text, |this: &mut Composer, text, event, cx| {
                if let InputEvent::PressEnter { secondary, shift } = event {
                    this.enters
                        .push((*secondary, *shift, text.read(cx).value().to_string()));
                }
            });
            Composer {
                text,
                height: None,
                enters: Vec::new(),
                _subscription: subscription,
            }
        })
    });
    let text = cx.update(|cx| view.read(cx).text.clone());
    (window, view, text)
}

fn target(text: &Entity<TextareaState>) -> ElementId {
    ("input", text.entity_id()).into()
}

fn caret_point(state: &TextareaState) -> Point<Pixels> {
    let caret = state.cursor_layout().expect("laid-out caret").0;
    // Stay just before the insertion boundary: converting the window point
    // back to line-local coordinates can round past the final glyph's origin,
    // where GPUI's closest_index_for_x falls through to the end of the line.
    let mut position = point(caret.left() - px(0.1), caret.center().y);
    // Caret x already includes scrolling; y is in unscrolled content space.
    position.y += state.scroll_offset().y;
    position
}

fn pointer_click(
    window: &mut Window,
    position: Point<Pixels>,
    shift: bool,
    count: usize,
    cx: &mut App,
) {
    let modifiers = Modifiers {
        shift,
        ..Default::default()
    };
    window.dispatch_event(
        MouseMoveEvent {
            position,
            pressed_button: None,
            modifiers,
        }
        .to_platform_input(),
        cx,
    );
    window.render_frame(cx);
    window.dispatch_event(
        MouseDownEvent {
            position,
            button: MouseButton::Left,
            modifiers,
            click_count: count,
            first_mouse: false,
        }
        .to_platform_input(),
        cx,
    );
    window.render_frame(cx);
    window.dispatch_event(
        MouseUpEvent {
            position,
            button: MouseButton::Left,
            modifiers,
            click_count: count,
        }
        .to_platform_input(),
        cx,
    );
    window.render_frame(cx);
}

fn assert_caret_visible(state: &TextareaState) {
    // Cached caret y excludes vertical scrolling (x already includes its scroll).
    let (caret, _) = state.cursor_layout().expect("laid-out caret");
    let viewport = state.input_bounds();
    let top = caret.top() + state.scroll_offset().y;
    assert!(top >= viewport.top(), "caret above viewport");
    assert!(
        top + caret.size.height <= viewport.bottom(),
        "caret below viewport"
    );
}

fn horizontally_scrolled_composer(
    cx: &mut TestAppContext,
) -> (
    WindowHandle<isonomic_ui::base::Root>,
    Entity<Composer>,
    Entity<TextareaState>,
) {
    let value = format!("{}\n", "word ".repeat(200)).repeat(20);
    let (handle, owner, text) = composer(cx, |state| {
        state.rows(1).soft_wrap(false).default_value(value)
    });
    cx.update_window(handle.into(), |_, window, cx| {
        owner.update(cx, |view, cx| {
            view.height = Some(px(240.));
            cx.notify();
        });
        window.render_frame(cx);
        window.click(target(&text), cx);
        window.press(START, cx);
        for _ in 0..6 {
            window.press("down", cx);
        }
        window.press(LINE_END, cx);
        let x = text.read(cx).scroll_offset().x;
        assert!(x < px(0.));
        text.update(cx, |state, cx| {
            state.set_scroll_offset(point(x, px(0.)), cx)
        });
        window.render_frame(cx);
        assert_caret_visible(text.read(cx));
    })
    .unwrap();
    (handle, owner, text)
}

struct RowCounts {
    one: Entity<TextareaState>,
    two: Entity<TextareaState>,
    five: Entity<TextareaState>,
}

struct PreferredRows {
    text: Entity<TextareaState>,
}

/// A textarea partway down a page that scrolls.
struct ScrollingPage {
    text: Entity<TextareaState>,
    page: isonomic_ui::ScrollHandle,
}

fn scrolling_page(
    cx: &mut TestAppContext,
    value: String,
) -> (
    WindowHandle<isonomic_ui::base::Root>,
    Entity<TextareaState>,
    isonomic_ui::ScrollHandle,
) {
    cx.update(isonomic_ui::init);
    let page = isonomic_ui::ScrollHandle::new();
    let (handle, view) = common::open_window(cx, Some(size(px(480.), px(480.))), {
        let page = page.clone();
        move |window, cx| {
            let text = cx.new(|cx| TextareaState::new(window, cx).default_value(value));
            cx.new(|_| ScrollingPage { text, page })
        }
    });
    let text = cx.update(|cx| view.read(cx).text.clone());
    (handle, text, page)
}

/// Sends one scroll packet over the textarea.
fn scroll_over(
    window: &mut Window,
    text: &Entity<TextareaState>,
    dy: f32,
    phase: isonomic_ui::TouchPhase,
    cx: &mut App,
) {
    let position = window.find(target(text)).bounds().center();
    window.dispatch_event(
        MouseMoveEvent {
            position,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    window.dispatch_event(
        isonomic_ui::ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
            touch_phase: phase,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    window.render_frame(cx);
}

struct SingleLinePage {
    input: Entity<InputState>,
    page: isonomic_ui::ScrollHandle,
}

#[path = "textarea/cursor.rs"]
mod cursor;
#[path = "textarea/events.rs"]
mod events;
#[path = "textarea/layout.rs"]
mod layout;
#[path = "textarea/render.rs"]
mod render;
#[path = "textarea/scroll.rs"]
mod scroll;
#[path = "textarea/selection.rs"]
mod selection;
