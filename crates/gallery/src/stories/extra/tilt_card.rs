// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the tilt card.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, TextRole as _, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, FontWeight, Hsla, IntoElement, ParentElement as _,
    Render, Styled as _, Window, div, hsla, linear_color_stop, linear_gradient, px,
};
use isonomic_ui_extra::tilt_card::TiltCard;

/// A member card that leans toward the pointer, catching the glare on its
/// raised edge.
pub struct TiltCardStory;

impl TiltCardStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self)
    }
}

impl Story for TiltCardStory {
    fn title() -> &'static str {
        "Tilt card"
    }

    fn description() -> &'static str {
        "A card that leans toward the pointer, with a glare that follows it and a shadow that swings away, springing back when the pointer leaves."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

/// The contactless mark: three arcs opening to the right.
fn contactless(color: Hsla) -> impl IntoElement {
    h_flex()
        .h(px(18.))
        .items_center()
        .gap(px(1.5))
        .children([6., 11., 16.].map(|h: f32| {
            div()
                .w(px(h / 2.8))
                .h(px(h))
                .rounded_r(px(h))
                .border_r(px(1.6))
                .border_color(color)
        }))
}

/// The card's printed chip: a gold plate split into contact pads.
fn chip() -> impl IntoElement {
    let gold = hsla(0.11, 0.5, 0.62, 1.);
    let pale = hsla(0.12, 0.55, 0.78, 1.);
    let seam = hsla(0.1, 0.4, 0.45, 0.6);
    div()
        .relative()
        .w(px(40.))
        .h(px(30.))
        .rounded(px(6.))
        .border_1()
        .border_color(seam)
        .bg(linear_gradient(
            135.,
            linear_color_stop(pale, 0.),
            linear_color_stop(gold, 1.),
        ))
        .child(
            div()
                .absolute()
                .top(px(9.))
                .left_0()
                .right_0()
                .h_px()
                .bg(seam),
        )
        .child(
            div()
                .absolute()
                .top(px(19.))
                .left_0()
                .right_0()
                .h_px()
                .bg(seam),
        )
        .child(
            div()
                .absolute()
                .left(px(13.))
                .top_0()
                .bottom_0()
                .w_px()
                .bg(seam),
        )
        .child(
            div()
                .absolute()
                .left(px(26.))
                .top_0()
                .bottom_0()
                .w_px()
                .bg(seam),
        )
}

impl Render for TiltCardStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let quiet = cx.theme().muted_foreground;
        let paper = hsla(0., 0., 1., 1.);
        let dim = paper.opacity(0.6);
        let field = |label: &'static str, value: &'static str| {
            v_flex()
                .gap_1()
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(dim)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(value),
                )
        };
        // A resting sheen across the upper right, under the pointer's glare.
        let sheen = div()
            .absolute()
            .inset_0()
            .rounded(px(20.))
            .bg(linear_gradient(
                225.,
                linear_color_stop(hsla(0., 0., 1., 0.16), 0.),
                linear_color_stop(hsla(0., 0., 1., 0.), 0.55),
            ));
        let card = v_flex()
            .relative()
            .h(px(212.))
            .px(px(24.))
            .py(px(22.))
            .text_color(paper)
            .child(sheen)
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        h_flex()
                            .gap_1()
                            .text_size(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .child("Ledger")
                            .child(div().text_color(dim).child("Pro")),
                    )
                    .child(contactless(dim)),
            )
            .child(div().mt(px(30.)).child(chip()))
            .child(
                div()
                    .mt(px(14.))
                    .text_size(px(18.))
                    .line_height(px(24.))
                    .font_weight(FontWeight::MEDIUM)
                    .child("••••  ••••  ••••  4821"),
            )
            .child(
                h_flex()
                    .mt(px(14.))
                    .gap(px(40.))
                    .child(field("MEMBER", "Alex Morgan"))
                    .child(field("SINCE", "10/26")),
            );
        v_flex()
            .w_full()
            .items_center()
            .gap_6()
            .py_16()
            .child(
                TiltCard::new("tilt-member")
                    .w(px(340.))
                    .radius(px(20.))
                    .border_color(hsla(0., 0., 1., 0.08))
                    .bg(linear_gradient(
                        135.,
                        linear_color_stop(hsla(0., 0., 0.24, 1.), 0.),
                        linear_color_stop(hsla(0., 0., 0.06, 1.), 1.),
                    ))
                    .child(card),
            )
            .child(
                div()
                    .text_body()
                    .text_color(quiet)
                    .child("Move your pointer over the card"),
            )
    }
}
