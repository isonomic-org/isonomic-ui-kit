// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the grid background.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use isonomic_ui_extra::grid_background::{GridBackground, GridDrift};

/// A hero panel over a drifting grid, and two smaller panels: a fine grid
/// drifting up and a still one.
pub struct GridBackgroundStory;

impl GridBackgroundStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self)
    }
}

impl Story for GridBackgroundStory {
    fn title() -> &'static str {
        "Grid background"
    }

    fn description() -> &'static str {
        "Thin grid lines drifting one cell per loop behind content, fading toward the edges and uncovered from the centre the first time they show."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for GridBackgroundStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let frame = |grid: GridBackground| {
            grid.rounded(px(16.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
        };
        v_flex()
            .gap_6()
            .child(
                frame(GridBackground::new("grid-hero")).h(px(360.)).child(
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(
                            div()
                                .mb_2()
                                .px_3()
                                .py(px(2.))
                                .rounded_full()
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.background)
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.foreground)
                                .child("New"),
                        )
                        .child(
                            div()
                                .text_size(px(32.))
                                .line_height(px(40.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child("Lay it out in even rows"),
                        )
                        .child(
                            v_flex()
                                .items_center()
                                .mt_1()
                                .text_size(px(16.))
                                .line_height(px(24.))
                                .text_color(theme.muted_foreground)
                                .child("Everything lines up, even while it moves,")
                                .child("so the page never sits still."),
                        ),
                ),
            )
            .child(
                h_flex()
                    .gap_6()
                    .child(
                        frame(
                            GridBackground::new("grid-fine")
                                .cell(24.)
                                .drift(GridDrift::Up)
                                .speed(2.),
                        )
                        .flex_1()
                        .h(px(180.)),
                    )
                    .child(
                        frame(
                            GridBackground::new("grid-still")
                                .speed(0.)
                                .reveal(false)
                                .fade(1.2),
                        )
                        .flex_1()
                        .h(px(180.)),
                    ),
            )
    }
}
