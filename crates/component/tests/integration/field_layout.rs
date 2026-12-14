// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Field heights per size, and the number input's step group, in a
//! headless window.

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use gpui::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Pixels, Render,
    Styled as _, TestAppContext, Window, div, px,
};
use isonomic_ui_component::{
    Sizable as _, Size,
    input::{InputState, NumberInput},
};

struct Number {
    state: Entity<InputState>,
    size: Size,
}

impl Render for Number {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(240.))
            .p_4()
            .child(NumberInput::new(&self.state).with_size(self.size))
    }
}

/// The frame's and the step group's bounds, drawn at `size`.
fn draw(size: Size, cx: &mut TestAppContext) -> (Bounds<Pixels>, Bounds<Pixels>) {
    cx.update(isonomic_ui_component::init);
    let (_, vcx) = cx.add_window_view(|window, cx| Number {
        state: cx.new(|cx| InputState::new(window, cx).default_value("12")),
        size,
    });
    vcx.update(|window, cx| window.draw(cx).clear(cx));
    (
        vcx.debug_bounds("number-input-frame").expect("the frame"),
        vcx.debug_bounds("number-input-steps").expect("the steps"),
    )
}

#[gpui::test]
fn number_steps_sit_together_at_the_end(cx: &mut TestAppContext) {
    let (frame, steps) = draw(Size::Medium, cx);
    assert_eq!(frame.size.height, px(32.), "{frame:?}");
    // Two 24px squares, 2px apart, 4px in from the value; 4px from the end.
    assert_eq!(steps.size.height, px(24.), "{steps:?}");
    assert_eq!(steps.size.width, px(4. + 24. + 2. + 24.), "{steps:?}");
    assert_eq!(frame.right() - steps.right(), px(4.), "{frame:?} {steps:?}");
    assert_eq!(steps.center().y, frame.center().y, "{frame:?} {steps:?}");
}

#[gpui::test]
fn a_small_field_is_28px_tall(cx: &mut TestAppContext) {
    let (frame, _) = draw(Size::Small, cx);
    assert_eq!(frame.size.height, px(28.), "{frame:?}");
}
