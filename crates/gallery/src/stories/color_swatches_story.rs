// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _,
    color_swatches::{ColorSwatches, Swatch},
    v_flex,
};
use isonomic_ui::*;

use crate::section;

pub struct ColorSwatchesStory {
    fill: Option<usize>,
    outline: Option<usize>,
}

impl super::Story for ColorSwatchesStory {
    fn title() -> &'static str {
        "Color Swatches"
    }

    fn description() -> &'static str {
        "A row of colors to choose one from."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|_| Self {
            fill: Some(2),
            outline: Some(0),
        })
    }
}

fn colors(cx: &App) -> [(&'static str, Hsla); 6] {
    let theme = cx.theme();
    [
        ("Paper", theme.background),
        ("Blue", theme.info),
        ("Green", theme.success),
        ("Yellow", theme.warning),
        ("Red", theme.danger),
        ("Ink", theme.foreground),
    ]
}

impl Render for ColorSwatchesStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = colors(cx);
        let fills = colors.map(|(name, color)| Swatch::new(name, color));
        let outlines = colors.map(|(name, color)| Swatch::new(name, color).outline());
        v_flex()
            .gap_3()
            .child(
                section("Fill").description("With a choice of none.").child(
                    ColorSwatches::new("fill")
                        .accessibility_label("Fill")
                        .child(Swatch::none("None"))
                        .children(fills.clone())
                        .selected_index(self.fill)
                        .on_click(cx.listener(|this, index: &usize, _, cx| {
                            this.fill = Some(*index);
                            cx.notify();
                        })),
                ),
            )
            .child(
                section("Outline").child(
                    ColorSwatches::new("outline")
                        .accessibility_label("Outline")
                        .child(Swatch::none("None"))
                        .children(outlines)
                        .selected_index(self.outline)
                        .on_click(cx.listener(|this, index: &usize, _, cx| {
                            this.outline = Some(*index);
                            cx.notify();
                        })),
                ),
            )
            .child(
                section("Disabled").child(
                    ColorSwatches::new("disabled")
                        .accessibility_label("Locked fill")
                        .children(fills)
                        .selected_index(Some(1))
                        .disabled(true),
                ),
            )
    }
}
