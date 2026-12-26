// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A chosen card carries a filled check in its top end corner.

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
fn a_chosen_card_shows_its_check_in_the_top_corner(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Choices);
    view.update(|window, cx| window.draw(cx).clear(cx));
    let check = view.debug_bounds("card-check").expect("the check");
    assert_eq!(check.size.width, px(18.));
    assert_eq!(check.origin.y, px(12.));
    assert_eq!(check.origin.x, px(256. - 12. - 18.));
}
