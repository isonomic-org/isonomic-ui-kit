// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tab reaches every part of a keyboard sign-in: a link, the code boxes and
//! the resend link, in that order, and Enter on a link presses it.

use std::{cell::Cell, rc::Rc};

use isonomic_ui::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Point, Render,
    Styled as _, TestAppContext, Window, WindowBounds, WindowHandle, WindowOptions, base::Root,
    component::link::Link, div, px, size, test::TestWindowExt as _,
};
use isonomic_ui_extra::verification_code_field::VerificationCodeField;

struct SignIn {
    code: Entity<VerificationCodeField>,
    pressed: Rc<Cell<u32>>,
}

impl Render for SignIn {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let pressed = self.pressed.clone();
        div()
            .size_full()
            .p_4()
            .child(
                Link::new("terms")
                    .on_click(move |_, _, _| pressed.set(pressed.get() + 1))
                    .child("Terms"),
            )
            .child(self.code.clone())
    }
}

fn open(cx: &mut TestAppContext, pressed: Rc<Cell<u32>>) -> WindowHandle<Root> {
    cx.update(isonomic_ui::init);
    cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(800.), px(500.)),
        };
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |_, cx| {
                let code = cx.new(|cx| {
                    let mut field = VerificationCodeField::new(6, cx).groups(vec![3, 3]);
                    field.set_resend_in(Some(0), cx);
                    field
                });
                cx.new(|_| SignIn { code, pressed })
            },
        )
        .expect("open test window")
        .0
        .downcast::<Root>()
        .expect("Base Root")
    })
}

fn focused(cx: &mut TestAppContext, window: WindowHandle<Root>, id: &'static str) -> bool {
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.try_find(id).and_then(|e| e.focused()) == Some(true)
    })
    .unwrap()
}

fn tab(cx: &mut TestAppContext, window: WindowHandle<Root>) {
    cx.update_window(window.into(), |_, window, cx| window.press("tab", cx))
        .unwrap();
    cx.run_until_parked();
}

#[isonomic_ui::test]
fn tab_walks_the_link_the_code_boxes_and_resend(cx: &mut TestAppContext) {
    let pressed = Rc::new(Cell::new(0));
    let window = open(cx, pressed.clone());
    // Start inside the window's focus chain, as a click on the window would.
    cx.update_window(window.into(), |_, window, cx| {
        window.render_frame(cx);
        window.focus_next(cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert!(focused(cx, window, "terms"), "first Tab lands on the link");
    cx.update_window(window.into(), |_, window, cx| window.press("enter", cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(pressed.get(), 1, "Enter presses a focused link");

    tab(cx, window);
    assert!(
        focused(cx, window, "code-boxes"),
        "next Tab lands on the boxes"
    );

    tab(cx, window);
    assert!(
        focused(cx, window, "resend"),
        "next Tab lands on Resend code"
    );

    cx.update_window(window.into(), |_, window, cx| window.press("shift-tab", cx))
        .unwrap();
    cx.run_until_parked();
    assert!(focused(cx, window, "code-boxes"), "Shift-Tab goes back");

    cx.update_window(window.into(), |_, window, cx| window.press("tab", cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| window.press("enter", cx))
        .unwrap();
    cx.run_until_parked();
    assert!(
        focused(cx, window, "code-boxes"),
        "Resend code hands focus back to the boxes"
    );
}
