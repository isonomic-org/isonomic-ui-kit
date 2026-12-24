// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;

use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName,
    image_wall::{ImageWall, ImageWallItem},
    v_flex,
};
use isonomic_ui::*;

use super::sample_pictures::{NAMES, landscape};
use crate::section;

pub struct ImageWallStory {
    pictures: Rc<[ImageWallItem]>,
    many: Rc<[ImageWallItem]>,
    mixed: Rc<[ImageWallItem]>,
    scroll_handle: ScrollHandle,
    pressed: Option<usize>,
}

impl super::Story for ImageWallStory {
    fn title() -> &'static str {
        "Image Wall"
    }

    fn description() -> &'static str {
        "Pictures of mixed shapes in rows that fill the width, each keeping its own shape."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|_| Self {
            pictures: (0..9).map(picture).collect(),
            many: {
                // The same few pictures again and again.
                let few: Vec<_> = (0..24).map(picture).collect();
                few.iter().cycle().take(2_000).cloned().collect()
            },
            mixed: vec![
                picture(0),
                clip(),
                picture(2),
                ImageWallItem::image("missing.png", "A picture that cannot be opened")
                    .dimensions(4., 3.),
                picture(4),
            ]
            .into(),
            scroll_handle: ScrollHandle::new(),
            pressed: None,
        })
    }
}

fn picture(ix: usize) -> ImageWallItem {
    const SHAPES: [(u32, u32); 7] = [
        (1200, 800),
        (800, 1100),
        (1000, 1000),
        (1600, 700),
        (900, 1200),
        (1200, 900),
        (1500, 1000),
    ];
    let (width, height) = SHAPES[ix % SHAPES.len()];
    ImageWallItem::image(landscape(ix, width, height), NAMES[ix % NAMES.len()])
        .dimensions(width as f32, height as f32)
}

fn clip() -> ImageWallItem {
    ImageWallItem::element(16. / 9., "A clip, 12 seconds", |_, cx| {
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_1()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(Icon::new(IconName::Play))
            .child("12 seconds")
    })
}

impl Render for ImageWallStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let press = cx.listener(|this, ix: &usize, _, cx| {
            this.pressed = Some(*ix);
            cx.notify();
        });
        let pressed = match self.pressed {
            Some(ix) => format!("Pressed {}.", NAMES[ix % NAMES.len()]),
            None => "Press a picture, or use the arrow keys and Enter.".into(),
        };
        v_flex()
            .gap_3()
            .child(
                section("Mixed shapes").description(pressed).child(
                    ImageWall::new("shapes")
                        .items(self.pictures.clone())
                        .accessibility_label("Landscapes")
                        .on_click(press),
                ),
            )
            .child(
                section("Two thousand pictures")
                    .description("Only the rows near the part that shows are drawn.")
                    .child(
                        div()
                            .id("many")
                            .w_full()
                            .h(px(320.))
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll_handle)
                            .child(
                                ImageWall::new("many-pictures")
                                    .items(self.many.clone())
                                    .row_height(px(110.))
                                    .track_scroll(&self.scroll_handle)
                                    .accessibility_label("Many landscapes")
                                    .on_click(|_, _, _| {}),
                            ),
                    ),
            )
            .child(
                section("Clips and missing pictures")
                    .description("A tile can hold anything that has a shape.")
                    .child(
                        ImageWall::new("mixed")
                            .items(self.mixed.clone())
                            .row_height(px(140.))
                            .accessibility_label("Results"),
                    ),
            )
    }
}
