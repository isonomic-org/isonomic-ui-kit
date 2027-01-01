// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::{
    ActiveTheme as _, TextRole as _, button::Button, card_grid::CardGrid, look, v_flex,
};
use isonomic_ui::*;

pub struct CardGridStory {
    narrow: bool,
}

impl super::Story for CardGridStory {
    fn title() -> &'static str {
        "Card Grid"
    }

    fn description() -> &'static str {
        "Cards share a pane's width and keep the same columns in the last row."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|_| Self { narrow: false })
    }
}

impl Render for CardGridStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = if self.narrow {
            px(560.)
        } else {
            cx.theme().layout.wide_width
        };
        let cards = ["Sketches", "References", "Drafts", "Revisions", "Proofs"].map(|name| {
            v_flex()
                .w_full()
                .p_4()
                .rounded(look::corner::xl(cx))
                .bg(cx.theme().background)
                .shadow(look::surface::resting(cx))
                .text_title()
                .child(name)
        });
        v_flex()
            .w_full()
            .max_w(width)
            .gap_4()
            .child(
                div().child(
                    Button::new("resize")
                        .label(if self.narrow {
                            "Widen pane"
                        } else {
                            "Narrow pane"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.narrow = !this.narrow;
                            cx.notify();
                        })),
                ),
            )
            .child(CardGrid::new().children(cards))
    }
}
