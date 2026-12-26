// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::{ActiveTheme as _, content_panel::ContentPanel, v_flex};
use isonomic_ui::*;

use crate::section;

pub struct ContentPanelStory;

impl super::Story for ContentPanelStory {
    fn title() -> &'static str {
        "Content Panel"
    }

    fn description() -> &'static str {
        "The white sheet a desktop window's content sits on, under its top bar."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|_| Self)
    }
}

impl Render for ContentPanelStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = cx.theme().title_bar;
        section("Under a bar")
            .description("Inset 8 px over the window's grey, with a 1 px border and radius 12.")
            .child(
                v_flex()
                    .w(px(560.))
                    .h(px(320.))
                    .rounded(px(12.))
                    .overflow_hidden()
                    .child(div().h(px(40.)).bg(bar))
                    .child(
                        ContentPanel::new()
                            .child(div().p_4().text_sm().child("The open app draws here.")),
                    ),
            )
    }
}
