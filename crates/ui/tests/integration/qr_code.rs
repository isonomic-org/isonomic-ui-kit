// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The QR code another device scans.

use isonomic_ui::component::{
    button::Button,
    qr_code::{QrCode, QrErrorCorrection, QrModules},
};
use isonomic_ui::test::TestWindowExt;
use isonomic_ui::{
    AnyElement, Context, IntoElement, ParentElement as _, Render, Role, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px, size,
};
use std::{cell::Cell, rc::Rc};

struct Page(Box<dyn Fn() -> AnyElement>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().items_start().size_full().child((self.0)())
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

#[isonomic_ui::test]
fn a_code_is_a_named_picture_of_its_size(cx: &mut TestAppContext) {
    let cx = open(cx, || {
        QrCode::new("pairing", "pair:3f9a61c2e07d@2")
            .size(px(160.))
            .into_any_element()
    });
    cx.update(|window, _| {
        let code = window.find("pairing");
        assert_eq!(code.role(), Some(Role::Image));
        assert_eq!(code.label(), Some("QR code"));
        let bounds = code.bounds();
        assert_eq!(bounds.size.width, px(160.));
        assert_eq!(bounds.size.height, px(160.));
    });
}

#[isonomic_ui::test]
fn a_name_can_be_given(cx: &mut TestAppContext) {
    let cx = open(cx, || {
        QrCode::new("pairing", "pair:3f9a61c2e07d@2")
            .accessibility_label("Code to scan with your phone")
            .into_any_element()
    });
    cx.update(|window, _| {
        assert_eq!(
            window.find("pairing").label(),
            Some("Code to scan with your phone")
        );
    });
}

#[isonomic_ui::test]
fn a_cover_stays_clickable(cx: &mut TestAppContext) {
    let pressed = Rc::new(Cell::new(0));
    let count = pressed.clone();
    let cx = open(cx, move || {
        let count = count.clone();
        QrCode::new("pairing", "pair:3f9a61c2e07d@2")
            .cover(
                Button::new("again")
                    .label("New code")
                    .on_click(move |_, _, _| count.set(count.get() + 1)),
            )
            .into_any_element()
    });
    cx.update(|window, cx| {
        // A screen reader reaches the cover: the code is a group now.
        assert_eq!(window.find("pairing").role(), Some(Role::Group));
        let code = window.find("pairing").bounds();
        let again = window.find("again").bounds();
        assert!(code.contains(&again.center()));
        window.click("again", cx);
    });
    assert_eq!(pressed.get(), 1);
}

#[isonomic_ui::test]
fn too_much_text_is_named_by_what_it_says(cx: &mut TestAppContext) {
    let cx = open(cx, || {
        QrCode::new("pairing", "x".repeat(8_000)).into_any_element()
    });
    cx.update(|window, _| {
        assert_eq!(
            window.find("pairing").label(),
            Some("Too long for a QR code")
        );
    });
}

#[test]
fn more_correction_makes_a_denser_code() {
    let text = "pair:3f9a61c2e07d@2?key=b84d10e5a2c7f9336e01";
    let low = QrModules::encode(text, QrErrorCorrection::Low).expect("fits");
    let high = QrModules::encode(text, QrErrorCorrection::High).expect("fits");
    assert!(high.width() > low.width());
}
