// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use isonomic_ui::component::{
    ActiveTheme as _,
    button::Button,
    image_viewer::{ImageViewer, ImageViewerState, ViewerImage},
    v_flex,
};
use isonomic_ui::*;

use super::sample_pictures::{NAMES, landscape};
use crate::section;

pub struct ImageViewerStory {
    inline: Entity<ImageViewerState>,
    single: Entity<ImageViewerState>,
    over: Entity<ImageViewerState>,
}

impl super::Story for ImageViewerStory {
    fn title() -> &'static str {
        "Image Viewer"
    }

    fn description() -> &'static str {
        "A large picture with zoom, for looking closely at one or paging through several."
    }

    fn new_view(_: &mut Window, cx: &mut App) -> Entity<impl Render> {
        cx.new(|cx| Self {
            inline: cx.new(|cx| ImageViewerState::new(pictures(), cx).default_index(1)),
            single: cx.new(|cx| {
                ImageViewerState::new([ViewerImage::new("missing.png", "A picture")], cx)
            }),
            over: cx.new(|cx| ImageViewerState::new(pictures(), cx)),
        })
    }
}

fn pictures() -> Vec<ViewerImage> {
    let shapes = [(1600, 1000), (1500, 1000), (900, 1300), (2000, 800)];
    shapes
        .into_iter()
        .enumerate()
        .map(|(ix, (width, height))| {
            ViewerImage::new(landscape(ix, width, height), NAMES[ix]).caption(NAMES[ix])
        })
        .collect()
}

impl Render for ImageViewerStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = || {
            div()
                .w_full()
                .max_w(px(720.))
                .rounded(cx.theme().radius_lg)
                .p_2()
                .border_1()
                .border_color(cx.theme().border)
        };
        let over = self.over.clone();
        v_flex()
            .gap_3()
            .child(
                section("In a page")
                    .description(
                        "Double-click, pinch or use the buttons to zoom, then drag to move \
                         around. The arrow keys change picture.",
                    )
                    .child(frame().h(px(460.)).child(ImageViewer::new(&self.inline))),
            )
            .child(
                section("Over the window")
                    .description("Escape, the close button or a press outside closes it.")
                    .child(
                        Button::new("open-viewer")
                            .label("Open the viewer")
                            .on_click(move |_, window, cx| ImageViewer::open(&over, window, cx)),
                    ),
            )
            .child(
                section("A picture that cannot be opened")
                    .child(frame().h(px(240.)).child(ImageViewer::new(&self.single))),
            )
    }
}
