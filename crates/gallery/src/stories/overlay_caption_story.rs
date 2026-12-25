// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::{look::ink, overlay_caption::OverlayCaption, v_flex};
use isonomic_ui::*;

use super::sample_pictures::landscape;
use crate::section;

pub struct OverlayCaptionStory;

impl super::Story for OverlayCaptionStory {
    fn title() -> &'static str {
        "Overlay Caption"
    }

    fn description() -> &'static str {
        "A small line of text over a picture, a map or a video."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|_| Self)
    }
}

fn over(index: usize, caption: OverlayCaption) -> impl IntoElement {
    div()
        .relative()
        .w(px(360.))
        .h(px(200.))
        .overflow_hidden()
        .child(
            img(landscape(index, 720, 400))
                .size_full()
                .object_fit(ObjectFit::Cover),
        )
        .child(caption.absolute().bottom_2().left_2())
}

impl Render for OverlayCaptionStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child(section("On a picture").child(over(
                0,
                OverlayCaption::new().child("Pines above the lake, early spring"),
            )))
            .child(
                section("Quiet and cut short")
                    .description("Styled by its owner, with a width it may not pass.")
                    .child(over(
                        3,
                        OverlayCaption::new()
                            .max_w(px(220.))
                            .truncate()
                            .text_color(ink::subtle(cx))
                            .child("Survey data from the regional mapping office"),
                    )),
            )
    }
}
