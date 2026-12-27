// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A long hint wraps, in a headless window.

use std::{cell::RefCell, rc::Rc};

use isonomic_ui::{
    AnyView, AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Point,
    Render, SharedString, Styled as _, TestAppContext, VisualTestContext, Window, WindowBounds,
    WindowHandle, WindowOptions, base::Root, div, px, size, test::TestWindowExt as _,
};
use isonomic_ui_extra::labelled_field::LabelledField;

struct Holder(AnyView);

impl Render for Holder {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_4().child(self.0.clone())
    }
}

fn open<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) -> (WindowHandle<Root>, Entity<V>) {
    cx.update(isonomic_ui::init);
    let slot: Rc<RefCell<Option<Entity<V>>>> = Default::default();
    let kept = slot.clone();
    let window = cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(900.), px(700.)),
        };
        isonomic_ui::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                let view = cx.new(|cx| build(window, cx));
                *kept.borrow_mut() = Some(view.clone());
                cx.new(|_| Holder(view.into()))
            },
        )
        .expect("open test window")
        .0
        .downcast::<Root>()
        .expect("Base Root")
    });
    cx.update_window(window.into(), |_, window, cx| window.render_frame(cx))
        .unwrap();
    cx.run_until_parked();
    let view = slot.borrow().clone().expect("the view");
    (window, view)
}

struct Fields {
    error: bool,
}

impl Render for Fields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let words: SharedString =
            "Separated by commas. Leave empty to use the list the endpoint gives.".into();
        let field = LabelledField::new("models", "Models").count(3, 40);
        div().w(px(200.)).child(if self.error {
            field.error(Some(words))
        } else {
            field.hint(words)
        })
    }
}

#[isonomic_ui::test]
fn a_long_hint_or_error_wraps_inside_the_field(cx: &mut TestAppContext) {
    let (window, view) = open(cx, |_, _| Fields { error: false });
    for error in [false, true] {
        view.update(cx, |view, cx| {
            view.error = error;
            cx.notify();
        });
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        let note = visual
            .debug_bounds("labelled-field-note")
            .expect("the hint or error");
        assert!(note.size.width <= px(200.), "{error}: {note:?}");
        assert!(note.size.height > px(30.), "{error}: {note:?}");
    }
}
