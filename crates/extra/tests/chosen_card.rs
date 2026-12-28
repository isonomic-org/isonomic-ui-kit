// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A chosen card reads by its gray fill alone: it carries no check mark, and
//! its fill differs from an unchosen card's.

use isonomic_ui::component::Selectable as _;
use isonomic_ui::{
    Background, Bounds, Context, IntoElement, ParentElement as _, Pixels, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};
use isonomic_ui_extra::card::Card;

struct Choices;

impl Render for Choices {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // Kept off the window's corner, where the pointer rests, so neither
        // card is hovered.
        div()
            .w(px(640.))
            .p_10()
            .flex()
            .gap_4()
            .child(
                Card::new("chosen")
                    .w(px(256.))
                    .h(px(130.))
                    .selected(true)
                    .on_click(|_, _, _| {})
                    .child("Friendly"),
            )
            .child(
                Card::new("unchosen")
                    .w(px(256.))
                    .h(px(130.))
                    .on_click(|_, _, _| {})
                    .child("Formal"),
            )
    }
}

/// The fill painted last over exactly the card's bounds.
fn fill(cx: &mut VisualTestContext, bounds: Bounds<Pixels>) -> Background {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| {
                let origin = quad.bounds.origin;
                let size = quad.bounds.size;
                (origin.x.as_f32() / scale - f32::from(bounds.origin.x)).abs() < 0.5
                    && (origin.y.as_f32() / scale - f32::from(bounds.origin.y)).abs() < 0.5
                    && (size.width.as_f32() / scale - f32::from(bounds.size.width)).abs() < 0.5
                    && (size.height.as_f32() / scale - f32::from(bounds.size.height)).abs() < 0.5
            })
            .map(|quad| quad.background)
            .next_back()
            .expect("the card paints its fill")
    })
}

#[isonomic_ui::test]
fn a_chosen_card_has_its_own_fill_and_no_check_mark(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, cx) = cx.add_window_view(|_, _| Choices);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let chosen = cx.debug_bounds("card-chosen").expect("the chosen card");
    let unchosen = cx.debug_bounds("card-unchosen").expect("the unchosen card");
    assert!(cx.debug_bounds("card-check").is_none());
    assert_ne!(fill(cx, chosen), fill(cx, unchosen));
}
