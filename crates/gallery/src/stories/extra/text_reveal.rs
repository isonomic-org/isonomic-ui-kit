// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the text reveal.

use std::time::Duration;

use crate::Story;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::{ActiveTheme as _, Sizable as _, h_flex, look::corner, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use isonomic_ui_extra::text_reveal::{RevealBy, TextReveal};

/// A headline revealed word by word, a line letter by letter, and a replay
/// button that plays both again.
pub struct TextRevealStory {
    round: usize,
}

impl TextRevealStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { round: 0 })
    }
}

impl Story for TextRevealStory {
    fn title() -> &'static str {
        "Text reveal"
    }

    fn description() -> &'static str {
        "Text that arrives word by word or letter by letter, each piece fading in as it rises a little."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for TextRevealStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let round = self.round;
        let id = |name: &str| SharedString::from(format!("{name}-{round}"));
        let view = cx.entity();
        v_flex()
            .w_full()
            .items_center()
            .py_16()
            .child(
                div()
                    .max_w(px(400.))
                    .text_size(px(44.))
                    .line_height(px(48.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().foreground)
                    .child(
                        TextReveal::new(id("reveal-words"), "Every change, reviewed first.")
                            .justify_center(),
                    ),
            )
            .child(
                div()
                    .mt_4()
                    .max_w(px(460.))
                    .text_base()
                    .line_height(px(24.))
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        TextReveal::new(
                            id("reveal-letters"),
                            "Each letter fades in and rises into place, so a line reads like it is being typed.",
                        )
                        .justify_center()
                        .by(RevealBy::Char)
                        .stagger(Duration::from_millis(12))
                        .delay(Duration::from_millis(200))
                        .duration(Duration::from_millis(500)),
                    ),
            )
            .child(
                h_flex().mt_8().child(
                    Button::new("reveal-replay")
                        .outline()
                        .large()
                        .rounded(corner::lg(cx))
                        .label("Replay")
                        .on_click(move |_, _, cx| {
                            view.update(cx, |this, cx| {
                                this.round += 1;
                                cx.notify();
                            })
                        }),
                ),
            )
    }
}
