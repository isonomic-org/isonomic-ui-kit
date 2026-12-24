// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
};
use isonomic_ui_base::TestSupportExt as _;
use rust_i18n::t;

use super::ImageViewerState;
use crate::{
    Disableable as _, IconName, TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex, look,
};

/// The caption and the zoom controls, under the picture.
pub(super) fn bar(state: &Entity<ImageViewerState>, window: &Window, cx: &App) -> impl IntoElement {
    let snapshot = state.read(cx);
    let total = snapshot.images().len();
    let caption = snapshot.image().and_then(|image| image.caption.clone());
    let position: Option<SharedString> = (total > 1).then(|| {
        t!(
            "ImageViewer.position",
            current = snapshot.index() + 1,
            total = total
        )
        .into()
    });
    let percent = (snapshot.scale() * 100.).round() as i32;

    h_flex()
        .flex_none()
        .h(px(44.))
        .px_3()
        .gap_3()
        .border_t_1()
        .border_color(look::ink::hairline(cx))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .text_body()
                .when_some(caption, |this, caption| {
                    this.child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(look::ink::strong(cx))
                            .child(caption),
                    )
                })
                .when_some(position, |this, position| {
                    this.child(
                        div()
                            .id("position")
                            .role(Role::Status)
                            .aria_label(position.clone())
                            .test_support()
                            .flex_none()
                            .text_color(look::ink::subtle(cx))
                            .child(position),
                    )
                }),
        )
        .child(
            h_flex()
                .flex_none()
                .gap_0p5()
                .child(
                    Button::new("zoom-out")
                        .ghost()
                        .icon(IconName::ZoomOut)
                        .tooltip(t!("ImageViewer.zoom_out"))
                        .accessibility_label(t!("ImageViewer.zoom_out"))
                        .disabled(!snapshot.can_zoom_out())
                        .on_click(window.listener_for(state, |state, _, _, cx| {
                            state.zoom_out(cx);
                        })),
                )
                .child(
                    Button::new("actual-size")
                        .ghost()
                        // Wide enough for "800%", so the row stays still.
                        .w(px(56.))
                        .label(format!("{percent}%"))
                        .accessibility_label(t!("ImageViewer.actual_size", percent = percent))
                        .disabled(!snapshot.is_loaded())
                        .on_click(window.listener_for(state, |state, _, _, cx| {
                            state.zoom_to(1., cx);
                        })),
                )
                .child(
                    Button::new("zoom-in")
                        .ghost()
                        .icon(IconName::ZoomIn)
                        .tooltip(t!("ImageViewer.zoom_in"))
                        .accessibility_label(t!("ImageViewer.zoom_in"))
                        .disabled(!snapshot.can_zoom_in())
                        .on_click(window.listener_for(state, |state, _, _, cx| {
                            state.zoom_in(cx);
                        })),
                )
                .child(
                    Button::new("fit")
                        .ghost()
                        .icon(IconName::ZoomFit)
                        .tooltip(t!("ImageViewer.fit"))
                        .accessibility_label(t!("ImageViewer.fit"))
                        .disabled(snapshot.is_fit())
                        .on_click(window.listener_for(state, |state, _, _, cx| {
                            state.zoom_to_fit(cx);
                        })),
                ),
        )
}
