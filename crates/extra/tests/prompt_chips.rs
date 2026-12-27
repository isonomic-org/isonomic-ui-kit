// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Follow-up chips are the kit's small raised buttons, in a headless window.

use isonomic_ui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Window, div, px,
};
use isonomic_ui_extra::prompt_suggestions::{PromptSuggestions, Suggestion};

struct Chips;

impl Render for Chips {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(720.)).h(px(200.)).child(
            PromptSuggestions::new("next", vec![Suggestion::new("a", "Show the plan")]).chips(),
        )
    }
}

#[isonomic_ui::test]
fn a_follow_up_chip_is_twenty_eight_high(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, chips) = cx.add_window_view(|_, _| Chips);
    chips.update(|window, cx| window.draw(cx).clear(cx));
    let chip = chips.debug_bounds("suggestion-chip").expect("a chip");
    assert_eq!(chip.size.height, px(28.), "{chip:?}");
}
