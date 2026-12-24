// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts that lie over a map or a picture.

use isonomic_ui::component::{
    Disableable as _, Placement,
    button::{Button, ButtonGroup, ButtonVariants as _},
    pointing_popover::PointingPopover,
    scale_bar::ScaleBar,
};
use isonomic_ui::test::{TestSupportExt as _, TestWindowExt};
use isonomic_ui::{
    AnyElement, Axis, Context, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Point, Render, Role, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px,
    size,
};
use std::{cell::RefCell, rc::Rc};

type Log = Rc<RefCell<Vec<&'static str>>>;

struct Page(Box<dyn Fn() -> AnyElement>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().relative().size_full().child((self.0)())
    }
}

fn open(
    cx: &mut TestAppContext,
    page: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    cx.update(isonomic_ui::init);
    let (_, cx) = cx.add_window_view(|_, _| Page(Box::new(page)));
    cx.simulate_resize(size(px(600.), px(400.)));
    cx.update(|window, cx| window.render_frame(cx));
    cx
}

fn note(log: &Log, text: &'static str) -> impl Fn() + 'static {
    let log = log.clone();
    move || log.borrow_mut().push(text)
}

fn zoom(log: &Log, plain: bool) -> AnyElement {
    let (closer, farther) = (note(log, "in"), note(log, "out"));
    let group = ButtonGroup::new("zoom")
        .accessibility_label("Zoom")
        .layout(Axis::Vertical)
        .floating()
        .child(
            Button::new("in")
                .ghost()
                .label("+")
                .on_click(move |_, _, _| closer()),
        )
        .child(
            Button::new("out")
                .ghost()
                .label("-")
                .disabled(true)
                .on_click(move |_, _, _| farther()),
        );
    div()
        .flex()
        .items_start()
        .child(if plain { group.plain() } else { group })
        .into_any_element()
}

#[isonomic_ui::test]
fn a_plain_group_holds_ordinary_buttons(cx: &mut TestAppContext) {
    let log = Log::default();
    let shown = log.clone();
    let cx = open(cx, move || zoom(&shown, true));
    cx.update(|window, cx| {
        let group = window.find("zoom");
        assert_eq!(group.role(), Some(Role::Group));
        assert_eq!(group.label(), Some("Zoom"));
        assert_eq!(window.find("in").role(), Some(Role::Button));
        assert_eq!(window.find("in").checked(), None);
        // One above the other.
        assert!(window.find("out").bounds().top() >= window.find("in").bounds().bottom());
        window.click("in", cx);
        window.click("out", cx);
    });
    // The one that is disabled stays so.
    assert_eq!(*log.borrow(), ["in"]);
}

#[isonomic_ui::test]
fn a_group_is_on_off_buttons_unless_plain(cx: &mut TestAppContext) {
    let cx = open(cx, || zoom(&Log::default(), false));
    cx.update(|window, _| assert_eq!(window.find("in").checked(), Some(false)));
}

#[isonomic_ui::test]
fn a_scale_bar_is_as_long_as_it_says(cx: &mut TestAppContext) {
    let cx = open(cx, || {
        div()
            .flex()
            .flex_col()
            .items_start()
            .child(ScaleBar::new("short", px(12.), "1000 km"))
            .child(ScaleBar::new("long", px(140.), "5 m"))
            .child(ScaleBar::new("odd", px(f32::NAN), "?"))
            .into_any_element()
    });
    cx.update(|window, _| {
        assert_eq!(window.find("short").role(), Some(Role::Image));
        assert_eq!(window.find("short").label(), Some("Scale: 1000 km"));
        // A name longer than the line does not stretch it, and the surface
        // still holds the name.
        assert!(window.find("short").bounds().size.width > px(30.));
        // The line and the space beside it.
        assert_eq!(window.find("long").bounds().size.width, px(140. + 16.));
    });
}

const SPOT: Point<Pixels> = Point {
    x: px(300.),
    y: px(200.),
};

#[isonomic_ui::test]
fn a_pointing_popover_ends_on_its_spot_from_every_side(cx: &mut TestAppContext) {
    for side in [
        Placement::Top,
        Placement::Bottom,
        Placement::Left,
        Placement::Right,
    ] {
        let cx = open(cx, move || {
            PointingPopover::new("place")
                .side(side)
                .at(SPOT)
                .child(div().w(px(90.)).h(px(30.)))
                .into_any_element()
        });
        cx.update(|window, _| {
            let bounds = window.find("place").bounds();
            let tip = match side {
                Placement::Top => point(bounds.center().x, bounds.bottom()),
                Placement::Bottom => point(bounds.center().x, bounds.top()),
                Placement::Left => point(bounds.right(), bounds.center().y),
                Placement::Right => point(bounds.left(), bounds.center().y),
            };
            assert_eq!(tip, SPOT, "{side:?}");
            // Its content and padding, and the tip on one side.
            let along = match side {
                Placement::Top | Placement::Bottom => bounds.size.width,
                Placement::Left | Placement::Right => bounds.size.height,
            };
            assert!(along >= px(54.), "{side:?} is squashed to {along:?}");
        });
    }
}

#[isonomic_ui::test]
fn a_stretched_pointing_popover_keeps_its_surface_at_the_tip(cx: &mut TestAppContext) {
    let cx = open(cx, || {
        div()
            .w(px(400.))
            .child(PointingPopover::new("place").child(content()))
            .into_any_element()
    });
    cx.update(|window, _| {
        assert_eq!(window.find("place").bounds().size.width, px(400.));
        assert_eq!(window.find("content").bounds().center().x, px(200.));
    });
}

#[isonomic_ui::test]
fn text_stays_clear_of_the_close_button(cx: &mut TestAppContext) {
    let cx = open(cx, || {
        PointingPopover::new("place")
            .p_2()
            .at(SPOT)
            .on_close(|_, _| {})
            .child(content())
            .into_any_element()
    });
    cx.update(|window, _| {
        assert!(window.find("content").bounds().right() <= window.find("close").bounds().left());
    });
}

#[isonomic_ui::test]
fn the_rim_of_a_floating_group_is_no_button(cx: &mut TestAppContext) {
    let log = Log::default();
    let shown = log.clone();
    let cx = open(cx, move || {
        let pressed = Rc::new(note(&shown, "pressed"));
        ButtonGroup::new("group")
            .floating()
            .child(Button::new("one").label("One"))
            .on_click(move |_, _, _| pressed())
            .into_any_element()
    });
    cx.update(|window, cx| {
        window.click_at("group", point(px(1.), px(10.)), cx);
        assert!(log.borrow().is_empty());
        window.click("one", cx);
    });
    assert_eq!(*log.borrow(), ["pressed"]);
}

fn content() -> impl IntoElement {
    div().id("content").test_support().w(px(90.)).h(px(30.))
}

#[isonomic_ui::test]
fn a_pointing_popover_closes_with_the_pointer_and_the_keyboard(cx: &mut TestAppContext) {
    let log = Log::default();
    let shown = log.clone();
    let cx = open(cx, move || {
        let close = note(&shown, "close");
        PointingPopover::new("place")
            .accessibility_label("Central station")
            .at(SPOT)
            .on_close(move |_, _| close())
            .child("Central station")
            .into_any_element()
    });
    cx.update(|window, cx| {
        assert_eq!(window.find("place").label(), Some("Central station"));
        window.click("close", cx);
        window.focus_next(cx);
        window.press("enter", cx);
    });
    assert_eq!(*log.borrow(), ["close", "close"]);
}
