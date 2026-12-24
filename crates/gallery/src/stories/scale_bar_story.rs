// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::{scale_bar::ScaleBar, v_flex};
use isonomic_ui::*;

use super::sample_pictures::landscape;
use crate::section;

pub struct ScaleBarStory;

impl super::Story for ScaleBarStory {
    fn title() -> &'static str {
        "Scale Bar"
    }

    fn description() -> &'static str {
        "A line of a known length with what it stands for."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|_| Self)
    }
}

impl Render for ScaleBarStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child(
                section("On a picture").child(
                    div()
                        .relative()
                        .w(px(360.))
                        .h(px(200.))
                        .child(
                            img(landscape(1, 720, 400))
                                .size_full()
                                .object_fit(ObjectFit::Cover),
                        )
                        .child(
                            ScaleBar::new("over", px(84.), "500 m")
                                .absolute()
                                .bottom_2()
                                .left_2(),
                        ),
                ),
            )
            .child(
                section("Lengths")
                    .description("The line is exactly as long as it is told, whatever its name.")
                    .child(
                        v_flex()
                            .gap_3()
                            .items_start()
                            .child(ScaleBar::new("short", px(24.), "1000 km"))
                            .child(ScaleBar::new("middle", px(72.), "20 cm"))
                            .child(ScaleBar::new("long", px(160.), "5 µm")),
                    ),
            )
    }
}
