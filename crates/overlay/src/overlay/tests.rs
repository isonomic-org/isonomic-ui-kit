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
fn a_border_takes_the_pointer(cx: &mut TestAppContext) {
    start(cx);
    let overlay = Overlay::new(size(px(100.), px(40.)), |_, _| {
        OverlaySurface::new()
            .size(px(40.))
            .rounded(px(0.))
            .border_4()
            .into_any_element()
    });
    cx.update(|cx| overlay.show(cx)).unwrap();
    cx.run_until_parked();
    // 40 by 40 in the middle of a window 148 wide.
    for (x, y) in [(55., 44.), (93., 44.), (74., 25.), (74., 63.)] {
        assert_eq!(hit(&overlay, x, y), Hit::Surface, "{x}, {y}");
    }
    assert_eq!(hit(&overlay, 53., 44.), Hit::Outside);
}

#[isonomic_ui::test]
fn a_button_on_the_overlay_works(cx: &mut TestAppContext) {
    start(cx);
    let pressed = Rc::new(Cell::new(0));
    let overlay = bar(pressed.clone());
    cx.update(|cx| overlay.show(cx)).unwrap();
    let mut window = VisualTestContext::from_window(overlay.window().unwrap(), cx);
    window.run_until_parked();
    window.simulate_click(point(px(264.), px(166.)), Modifiers::default());
    assert_eq!(pressed.get(), 1);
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
    let entered = taking.follow(Hit::Surface, false);
    assert_eq!((entered.take, entered.hand), (Some(true), Some(false)));
    assert_eq!(taking.follow(Hit::Surface, false).take, None);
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

/// The system's side of the overlay is scripted, so these run where the crate
/// has no native panel.
#[cfg(not(target_os = "macos"))]
mod scripted {
    use super::*;
    use crate::native::{Pointer, script};

    fn pointer_at(x: f32, y: f32) {
        script::POINTER.set(Some(Pointer {
            position: point(px(x), px(y)),
            pressed: false,
        }));
    }

    fn wait(cx: &mut TestAppContext, steps: u32) {
        for _ in 0..steps {
            cx.executor().advance_clock(FAR_INTERVAL);
            cx.run_until_parked();
        }
    }

    fn mouse(overlay: &Overlay, cx: &mut TestAppContext) -> Point<Pixels> {
        let window = overlay.window().expect("shown");
        cx.update(|cx| window.update(cx, |_, window, _| window.mouse_position()))
            .expect("open")
    }

    #[isonomic_ui::test]
    fn content_that_closes_its_window_hides_the_overlay(cx: &mut TestAppContext) {
        start(cx);
        let overlay = Overlay::new(size(px(100.), px(40.)), |_, cx| {
            OverlaySurface::new()
                .child(
                    div()
                        .id("close")
                        .size(px(40.))
                        .pressable(true)
                        .press_tint(cx)
                        .on_click(|_, window, _| window.remove_window()),
                )
                .into_any_element()
        });
        cx.update(|cx| overlay.show(cx)).unwrap();
        let mut window = VisualTestContext::from_window(overlay.window().unwrap(), cx);
        window.run_until_parked();
        window.simulate_click(point(px(74.), px(44.)), Modifiers::default());
        wait(cx, 1);
        assert!(!overlay.is_shown());

        script::CHANGES.set(1);
        wait(cx, 2);
        assert!(cx.windows().is_empty(), "a change of Space brought it back");
    }

    #[isonomic_ui::test]
    fn a_change_of_space_opens_a_new_window(cx: &mut TestAppContext) {
        start(cx);
        let overlay = bar(Rc::default());
        cx.update(|cx| overlay.show(cx)).unwrap();
        cx.run_until_parked();
        let first = overlay.window();
        script::CHANGES.set(1);
        wait(cx, 1);
        assert_ne!(overlay.window(), first);
        assert_eq!(cx.windows().len(), 1);
        let second = overlay.window();
        wait(cx, 3);
        assert_eq!(overlay.window(), second, "one change, one new window");
    }

    #[isonomic_ui::test]
    fn a_failed_move_is_tried_again(cx: &mut TestAppContext) {
        start(cx);
        let overlay = bar(Rc::default());
        cx.update(|cx| overlay.show(cx)).unwrap();
        cx.run_until_parked();
        let first = overlay.window();
        script::FAILS.set(true);
        script::CHANGES.set(1);
        wait(cx, 2);
        assert_eq!(overlay.window(), first, "the old window stays");
        assert_eq!(cx.windows().len(), 1);
        script::FAILS.set(false);
        wait(cx, RETRY_STEPS + 1);
        assert_ne!(overlay.window(), first);
        assert_eq!(cx.windows().len(), 1);
    }

    #[isonomic_ui::test]
    fn the_hand_does_not_outlive_the_panel(cx: &mut TestAppContext) {
        start(cx);
        let overlay = bar(Rc::default());
        pointer_at(264., 166.);
        cx.update(|cx| overlay.show(cx)).unwrap();
        wait(cx, 2);
        assert!(script::HAND.get());
        cx.update(|cx| overlay.hide(cx));
        assert!(!script::HAND.get());
    }

    #[isonomic_ui::test]
    fn a_pointer_that_left_is_over_nothing(cx: &mut TestAppContext) {
        start(cx);
        let overlay = bar(Rc::default());
        pointer_at(184., 100.);
        cx.update(|cx| overlay.show(cx)).unwrap();
        wait(cx, 2);
        assert_eq!(mouse(&overlay, cx), NOWHERE, "it never was on the bar");
        pointer_at(184., 166.);
        wait(cx, 1);
        assert_eq!(mouse(&overlay, cx), point(px(184.), px(166.)));
        pointer_at(184., 140.);
        wait(cx, 1);
        assert_eq!(mouse(&overlay, cx), NOWHERE);
    }
}
