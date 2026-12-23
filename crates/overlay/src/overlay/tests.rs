// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::Cell;

use isonomic_ui::{
    InteractiveElement as _, Modifiers, StatefulInteractiveElement as _, TestAppContext,
    VisualTestContext, point, size,
};
use isonomic_ui::{
    base::PressableExt as _,
    component::{ActiveTheme as _, PressTintExt as _},
};

use super::*;
use crate::{OverlaySurface, overlay_control};

/// A bar of 200 by 36 with a button of 40 by 36 at its right end.
fn bar(pressed: Rc<Cell<usize>>) -> Overlay {
    Overlay::new(size(px(320.), px(160.)), move |_, cx| {
        let pressed = pressed.clone();
        OverlaySurface::new()
            .w(px(200.))
            .h(px(36.))
            .flex()
            .justify_end()
            .rounded(px(18.))
            .bg(cx.theme().foreground)
            .child(overlay_control(
                div()
                    .id("stop")
                    .w(px(40.))
                    .h(px(36.))
                    .pressable(true)
                    .press_tint(cx)
                    .on_click(move |_, _, _| pressed.set(pressed.get() + 1)),
            ))
            .into_any_element()
    })
}

fn start(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
}

fn hit(overlay: &Overlay, x: f32, y: f32) -> Hit {
    let state = overlay.0.borrow();
    let drawn = state.shown.as_ref().expect("shown").drawn.borrow();
    drawn.hit(point(px(x), px(y)))
}

#[isonomic_ui::test]
fn every_show_is_a_new_window(cx: &mut TestAppContext) {
    start(cx);
    let overlay = bar(Rc::default());
    let mut seen = Vec::new();
    for _ in 0..3 {
        cx.update(|cx| overlay.show(cx)).unwrap();
        cx.run_until_parked();
        let window = overlay.window().expect("shown");
        assert!(!seen.contains(&window));
        seen.push(window);
        assert_eq!(cx.windows(), vec![window], "the one before is closed");
    }
    cx.update(|cx| overlay.hide(cx));
    cx.run_until_parked();
    assert!(!overlay.is_shown());
    assert!(cx.windows().is_empty());
}

#[isonomic_ui::test]
fn opening_does_not_activate_the_window(cx: &mut TestAppContext) {
    start(cx);
    let overlay = bar(Rc::default());
    cx.update(|cx| overlay.show(cx)).unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| cx.active_window()).is_none());
}

#[isonomic_ui::test]
fn only_the_drawn_shape_takes_the_pointer(cx: &mut TestAppContext) {
    start(cx);
    let overlay = bar(Rc::default());
    cx.update(|cx| overlay.show(cx)).unwrap();
    cx.run_until_parked();

    // The window is 368 by 208; the bar is centred at the foot of the
    // content, 24 above the window's edge.
    assert_eq!(hit(&overlay, 184., 166.), Hit::Surface);
    assert_eq!(hit(&overlay, 264., 166.), Hit::Control);
    assert_eq!(hit(&overlay, 85., 149.), Hit::Outside, "a rounded corner");
    assert_eq!(hit(&overlay, 184., 100.), Hit::Outside, "above the bar");
    assert_eq!(hit(&overlay, 184., 195.), Hit::Outside, "in its shadow");
}

#[isonomic_ui::test]
fn a_button_works_and_can_hide_the_overlay(cx: &mut TestAppContext) {
    start(cx);
    let pressed = Rc::new(Cell::new(0));
    let overlay = bar(pressed.clone());
    cx.update(|cx| overlay.show(cx)).unwrap();
    let mut window = VisualTestContext::from_window(overlay.window().unwrap(), cx);
    window.run_until_parked();
    window.simulate_click(point(px(264.), px(166.)), Modifiers::default());
    assert_eq!(pressed.get(), 1);

    let own: Rc<RefCell<Option<Overlay>>> = Rc::default();
    let closing = Overlay::new(size(px(100.), px(40.)), {
        let own = own.clone();
        move |_, cx| {
            let own = own.clone();
            OverlaySurface::new()
                .child(
                    div()
                        .id("close")
                        .size(px(40.))
                        .pressable(true)
                        .press_tint(cx)
                        .on_click(move |_, _, cx| {
                            own.borrow().as_ref().expect("set").hide(cx);
                        }),
                )
                .into_any_element()
        }
    });
    *own.borrow_mut() = Some(closing.clone());
    window.update(|_, cx| closing.show(cx)).unwrap();
    let mut second = VisualTestContext::from_window(closing.window().unwrap(), &window);
    second.run_until_parked();
    second.simulate_click(point(px(74.), px(44.)), Modifiers::default());
    assert!(!closing.is_shown());
    assert_eq!(second.windows(), vec![overlay.window().unwrap()]);
    own.borrow_mut().take();
}

#[isonomic_ui::test]
fn dropping_the_last_handle_closes_the_window(cx: &mut TestAppContext) {
    start(cx);
    let overlay = bar(Rc::default());
    cx.update(|cx| overlay.show(cx)).unwrap();
    cx.run_until_parked();
    let other = overlay.clone();
    drop(overlay);
    cx.executor().advance_clock(FAR_INTERVAL * 2);
    cx.run_until_parked();
    assert_eq!(cx.windows().len(), 1);
    drop(other);
    cx.executor().advance_clock(FAR_INTERVAL * 2);
    cx.run_until_parked();
    assert!(cx.windows().is_empty());
}

#[test]
fn the_panel_takes_the_pointer_only_over_a_surface() {
    let mut taking = Taking::default();
    assert_eq!(taking.follow(Hit::Outside, false), Change::default());
    assert_eq!(taking.follow(Hit::Surface, false).take, Some(true));
    assert_eq!(taking.follow(Hit::Surface, false), Change::default());
    let on_control = taking.follow(Hit::Control, false);
    assert_eq!((on_control.take, on_control.hand), (None, Some(true)));
    let left = taking.follow(Hit::Outside, false);
    assert_eq!((left.take, left.hand), (Some(false), Some(false)));
}

#[test]
fn a_held_button_changes_nothing() {
    // A drag from another application crosses the panel.
    let mut taking = Taking::default();
    assert_eq!(taking.follow(Hit::Surface, true), Change::default());
    assert_eq!(taking.follow(Hit::Surface, false).take, Some(true));
    // A press on the panel leaves it, and is let go outside.
    assert_eq!(taking.follow(Hit::Outside, true), Change::default());
    assert_eq!(taking.follow(Hit::Outside, false).take, Some(false));
}
