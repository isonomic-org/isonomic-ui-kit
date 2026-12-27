// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every finger on a touch screen reaches the element its touch started on,
//! through `on_touch`, and an element that claims a finger keeps GPUI's own
//! recognizer from scrolling or clicking with it.

use crate::common;
use isonomic_ui::test::TestWindowExt as _;
use isonomic_ui::{
    AppContext, Context, InputEvent as _, MouseDownEvent, Pixels, Point, ScrollEvent,
    TestAppContext, TouchEvent, TouchId, TouchPhase, Window, WindowHandle, div, point, prelude::*,
    px, size,
};
use isonomic_ui_component::Root;
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

#[derive(Default)]
struct Seen {
    touches: Vec<(u64, TouchPhase, f32)>,
    scrolls: usize,
    mouse_downs: usize,
}

/// A 300 by 200 surface at the top left, with a 100 by 200 cover over its
/// right part, and nothing beyond x = 300.
struct Surface {
    claim: bool,
    seen: Rc<RefCell<Seen>>,
    /// How far the surface is moved right, to change the layout mid-touch.
    shift: Rc<Cell<f32>>,
}

impl Render for Surface {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let claim = self.claim;
        let touches = self.seen.clone();
        let scrolls = self.seen.clone();
        let downs = self.seen.clone();
        div().size_full().pl(px(self.shift.get())).child(
            div()
                .id("surface")
                .relative()
                .w(px(300.))
                .h(px(200.))
                .on_touch(move |event: &TouchEvent, window, _| {
                    touches.borrow_mut().touches.push((
                        event.id.0,
                        event.phase,
                        f32::from(event.position.x),
                    ));
                    if claim && event.phase == TouchPhase::Started {
                        window.prevent_default();
                    }
                })
                .on_scroll(move |_: &ScrollEvent, _, _| scrolls.borrow_mut().scrolls += 1)
                .on_any_mouse_down(move |_: &MouseDownEvent, _, _| {
                    downs.borrow_mut().mouse_downs += 1
                })
                .overflow_y_scroll()
                .child(div().h(px(2000.)))
                .child(
                    div()
                        .id("cover")
                        .absolute()
                        .top_0()
                        .left(px(200.))
                        .w(px(100.))
                        .h(px(200.))
                        .occlude(),
                ),
        )
    }
}

fn surface(cx: &mut TestAppContext, claim: bool) -> (WindowHandle<Root>, Rc<RefCell<Seen>>) {
    let (handle, seen, _) = shifting_surface(cx, claim);
    (handle, seen)
}

fn shifting_surface(
    cx: &mut TestAppContext,
    claim: bool,
) -> (WindowHandle<Root>, Rc<RefCell<Seen>>, Rc<Cell<f32>>) {
    cx.update(isonomic_ui_component::init);
    let seen = Rc::new(RefCell::new(Seen::default()));
    let shift = Rc::new(Cell::new(0.));
    let (handle, _) = common::open_window(cx, Some(size(px(800.), px(400.))), {
        let (seen, shift) = (seen.clone(), shift.clone());
        move |_, cx| cx.new(|_| Surface { claim, seen, shift })
    });
    cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
        .unwrap();
    (handle, seen, shift)
}

fn touch(
    handle: WindowHandle<Root>,
    cx: &mut TestAppContext,
    id: u64,
    phase: TouchPhase,
    x: f32,
    y: f32,
) -> bool {
    let position: Point<Pixels> = point(px(x), px(y));
    cx.update_window(handle.into(), |_, window, cx| {
        window
            .dispatch_event(
                TouchEvent {
                    id: TouchId(id),
                    phase,
                    position,
                    ..Default::default()
                }
                .to_platform_input(),
                cx,
            )
            .default_prevented
    })
    .unwrap()
}

#[isonomic_ui::test]
fn two_fingers_reach_the_element_under_their_start(cx: &mut TestAppContext) {
    let (window, seen) = surface(cx, true);
    let _ = touch(window, cx, 1, TouchPhase::Started, 40., 100.);
    let _ = touch(window, cx, 2, TouchPhase::Started, 120., 100.);
    let _ = touch(window, cx, 1, TouchPhase::Moved, 20., 120.);
    let _ = touch(window, cx, 2, TouchPhase::Moved, 160., 80.);
    // Off the surface and over the cover: still the surface's finger.
    let _ = touch(window, cx, 2, TouchPhase::Moved, 450., 80.);
    let _ = touch(window, cx, 1, TouchPhase::Ended, 20., 120.);
    let _ = touch(window, cx, 2, TouchPhase::Cancelled, 450., 80.);

    assert_eq!(
        seen.borrow().touches,
        [
            (1, TouchPhase::Started, 40.),
            (2, TouchPhase::Started, 120.),
            (1, TouchPhase::Moved, 20.),
            (2, TouchPhase::Moved, 160.),
            (2, TouchPhase::Moved, 450.),
            (1, TouchPhase::Ended, 20.),
            (2, TouchPhase::Cancelled, 450.),
        ]
    );
}

#[isonomic_ui::test]
fn a_finger_that_starts_elsewhere_never_reaches_the_element(cx: &mut TestAppContext) {
    let (window, seen) = surface(cx, true);
    // Beside the surface, then over it.
    let _ = touch(window, cx, 1, TouchPhase::Started, 450., 100.);
    let _ = touch(window, cx, 1, TouchPhase::Moved, 100., 100.);
    let _ = touch(window, cx, 1, TouchPhase::Ended, 100., 100.);
    // On the cover, which hides the surface behind it.
    let _ = touch(window, cx, 2, TouchPhase::Started, 250., 100.);
    let _ = touch(window, cx, 2, TouchPhase::Moved, 100., 100.);
    let _ = touch(window, cx, 2, TouchPhase::Ended, 100., 100.);
    assert!(seen.borrow().touches.is_empty());
}

#[isonomic_ui::test]
fn a_claimed_finger_neither_scrolls_nor_clicks(cx: &mut TestAppContext) {
    let (window, seen) = surface(cx, true);
    // A tap, then a pan well past the touch slop.
    let _ = touch(window, cx, 2, TouchPhase::Started, 100., 100.);
    let _ = touch(window, cx, 2, TouchPhase::Ended, 100., 100.);
    let _ = touch(window, cx, 1, TouchPhase::Started, 100., 150.);
    let _ = touch(window, cx, 1, TouchPhase::Moved, 100., 60.);
    let _ = touch(window, cx, 1, TouchPhase::Ended, 100., 60.);

    let seen = seen.borrow();
    assert_eq!(seen.touches.len(), 5);
    assert_eq!(seen.scrolls, 0);
    assert_eq!(seen.mouse_downs, 0);
}

#[isonomic_ui::test]
fn an_unclaimed_finger_is_still_recognized(cx: &mut TestAppContext) {
    let (window, seen) = surface(cx, false);
    // The tap first: a finger that lands on a fling only stops it.
    let _ = touch(window, cx, 2, TouchPhase::Started, 100., 100.);
    let _ = touch(window, cx, 2, TouchPhase::Ended, 100., 100.);
    let _ = touch(window, cx, 1, TouchPhase::Started, 100., 150.);
    let _ = touch(window, cx, 1, TouchPhase::Moved, 100., 60.);
    let _ = touch(window, cx, 1, TouchPhase::Ended, 100., 60.);

    let seen = seen.borrow();
    assert_eq!(seen.touches.len(), 5);
    assert!(seen.scrolls > 0);
    assert_eq!(seen.mouse_downs, 1);
}

#[isonomic_ui::test]
fn a_finger_stays_with_its_element_when_the_layout_moves(cx: &mut TestAppContext) {
    let (window, seen, shift) = shifting_surface(cx, true);
    let _ = touch(window, cx, 1, TouchPhase::Started, 100., 100.);
    // The surface moves away from under where the finger started.
    shift.set(450.);
    cx.update_window(window.into(), |_, window, cx| {
        window.refresh();
        window.render_frame(cx);
    })
    .unwrap();
    let _ = touch(window, cx, 1, TouchPhase::Moved, 120., 100.);
    let _ = touch(window, cx, 1, TouchPhase::Ended, 120., 100.);
    assert_eq!(
        seen.borrow().touches,
        [
            (1, TouchPhase::Started, 100.),
            (1, TouchPhase::Moved, 120.),
            (1, TouchPhase::Ended, 120.),
        ]
    );
}

#[isonomic_ui::test]
fn the_platform_is_told_every_event_of_a_claimed_finger_is_taken(cx: &mut TestAppContext) {
    let (window, _) = surface(cx, true);
    assert!(touch(window, cx, 1, TouchPhase::Started, 100., 100.));
    assert!(touch(window, cx, 1, TouchPhase::Moved, 140., 100.));
    assert!(touch(window, cx, 1, TouchPhase::Ended, 140., 100.));
}
