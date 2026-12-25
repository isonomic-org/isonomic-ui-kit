// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::{image_compare::ImageCompare, v_flex};
use isonomic_ui::*;

use super::sample_pictures::{landscape, sketch};
use crate::section;

pub struct ImageCompareStory {
    drawing: [ImageSource; 2],
    portrait: [ImageSource; 2],
    position: f32,
}

impl super::Story for ImageCompareStory {
    fn title() -> &'static str {
        "Image Compare"
    }

    fn description() -> &'static str {
        "Two pictures in one frame with a line to drag between them."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|_| Self {
            drawing: [sketch(0, 1600, 900), landscape(0, 1600, 900)],
            portrait: [landscape(4, 900, 1100), landscape(5, 900, 1100)],
            position: 0.5,
        })
    }
}

impl Render for ImageCompareStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let [sketch, colour] = self.drawing.clone();
        let [day, dusk] = self.portrait.clone();
        let share = (self.position * 100.).round();
        v_flex()
            .gap_3()
            .child(
                section("Before and after")
                    .description(format!("{share}% of the first picture shows."))
                    .child(
                        ImageCompare::new(
                            "drawing",
                            (sketch, "The harbour without colour"),
                            (colour, "The harbour in colour"),
                        )
                        .labels("Before", "After")
                        .max_w(px(720.))
                        .on_change(cx.listener(
                            |this, position: &f32, _, cx| {
                                this.position = *position;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(
                section("Without labels")
                    .description("The line can start anywhere.")
                    .child(
                        ImageCompare::new(
                            "portrait",
                            (day, "The terraces by day"),
                            (dusk, "The ridge at dusk"),
                        )
                        .default_position(0.7)
                        .max_w(px(280.)),
                    ),
            )
            .child(
                section("A picture that cannot be opened").child(
                    ImageCompare::new(
                        "missing",
                        ("missing.png", "A picture"),
                        (landscape(2, 1600, 900), "Pines under snow"),
                    )
                    .ratio(16. / 9.)
                    .max_w(px(360.)),
                ),
            )
    }
}
