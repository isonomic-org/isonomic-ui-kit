// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A chosen card reads by its gray fill alone: it carries no check mark.

use isonomic_ui::component::Selectable as _;
use isonomic_ui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};
use isonomic_ui_extra::card::Card;

struct Choices;

impl Render for Choices {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(600.)).child(
            Card::new("tone")
                .w(px(256.))
                .h(px(130.))
                .selected(true)
                .on_click(|_, _, _| {})
                .child("Friendly"),
        )
    }
}

#[isonomic_ui::test]
fn a_chosen_card_has_no_check_mark(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Choices);
    view.update(|window, cx| window.draw(cx).clear(cx));
    assert!(view.debug_bounds("card-check").is_none());
}
