// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the gradient floor.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, TextRole as _, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, hsla, px,
};
use isonomic_ui_extra::gradient_floor::GradientFloor;

/// A moving floor in the theme's colours and a launch panel over a
/// still floor in cool custom colours.
pub struct GradientFloorStory;

impl GradientFloorStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self)
    }
}

impl Story for GradientFloorStory {
    fn title() -> &'static str {
        "Gradient floor"
    }

    fn description() -> &'static str {
        "A glowing band of colour along the bottom edge whose crest rises and falls in slow waves."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for GradientFloorStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        v_flex()
            .gap_6()
            .child(
                GradientFloor::new("floor-hero")
                    .speed(2.5)
                    .h(px(360.))
                    .radius(px(20.))
                    .border_1()
                    .border_color(theme.border),
            )
            .child(
                h_flex().child(
                    GradientFloor::new("floor-still")
                        .colors(
                            hsla(0.5, 0.8, 0.6, 1.),
                            hsla(0.62, 0.8, 0.6, 1.),
                            hsla(0.75, 0.6, 0.45, 1.),
                        )
                        .speed(0.)
                        .w(px(320.))
                        .max_w_full()
                        .h(px(200.))
                        .radius(px(12.))
                        .border_1()
                        .border_color(theme.border)
                        .child(
                            v_flex()
                                .pt(px(24.))
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(32.))
                                        .line_height(px(40.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.foreground)
                                        .child("Launch day"),
                                )
                                .child(
                                    div().text_body().text_color(theme.muted_foreground).child(
                                        "Everything you shipped this quarter, in one place.",
                                    ),
                                ),
                        ),
                ),
            )
    }
}
