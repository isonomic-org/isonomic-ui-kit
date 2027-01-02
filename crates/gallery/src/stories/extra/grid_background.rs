// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the grid background.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, Role, StatefulInteractiveElement as _, Styled as _, Window,
    container_query, div, px,
};
use isonomic_ui_extra::grid_background::{GridBackground, GridDrift};

const TITLE: &str = "Lay it out in even rows";
const TITLE_SIZE: f32 = 32.;
const BADGE: &str = "New";
const LEAD: &str = "Everything lines up, even while it moves,";
const ENDING: &str = "so the page never sits still.";

// Keep the line box steady as the panel narrows. Retain the full size when
// it fits and allow wrapping at the smallest readable size.
fn title_size(available: Pixels, advance: Pixels) -> Pixels {
    if advance <= available || advance <= px(0.) {
        return px(TITLE_SIZE);
    }
    px((TITLE_SIZE * (available / advance)).floor().max(24.))
}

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
                frame(GridBackground::new("grid-hero"))
                    .h(px(360.))
                    .child(container_query(|size, window, cx| {
                        let theme = cx.theme();
                        let mut run = window.text_style().to_run(TITLE.len());
                        run.font.weight = FontWeight::SEMIBOLD;
                        let advance = window
                            .text_system()
                            .shape_line(TITLE.into(), px(TITLE_SIZE), &[run], None)
                            .width;
                        v_flex()
                            .size_full()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("grid-badge")
                                    .role(Role::Label)
                                    .aria_label(BADGE)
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
                                    .child(BADGE),
                            )
                            .child(
                                div()
                                    .id("grid-title")
                                    .role(Role::Heading)
                                    .aria_level(1)
                                    .aria_label(TITLE)
                                    .text_size(title_size(size.width, advance))
                                    .text_center()
                                    .line_height(px(40.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(theme.foreground)
                                    .child(TITLE),
                            )
                            .child(
                                v_flex()
                                    .items_center()
                                    .id("grid-description")
                                    .role(Role::Label)
                                    .aria_label(format!("{LEAD} {ENDING}"))
                                    .mt_1()
                                    .text_size(px(16.))
                                    .line_height(px(24.))
                                    .text_color(theme.muted_foreground)
                                    .child(LEAD)
                                    .child(ENDING),
                            )
                    })),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_fits_the_panel_without_growing_past_its_design_size() {
        let advance = px(329.152);
        assert_eq!(title_size(px(326.), advance), px(31.));
        assert_eq!(title_size(advance, advance), px(32.));
        assert_eq!(title_size(px(734.), advance), px(32.));
        assert_eq!(title_size(px(200.), advance), px(24.));
        assert_eq!(title_size(px(0.), px(0.)), px(32.));
    }
}
