// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the overlay: what it draws, on the page, and a button
//! that floats the same thing over every application.

use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, WeakEntity, Window, div, px, size,
};
use isonomic_ui_overlay::{Overlay, OverlaySurface, overlay_control};

use crate::{Story, section};

/// Shows a bar with a card above it, in the page and over other applications.
pub struct OverlayStory {
    overlay: Overlay,
    card: bool,
    problem: Option<SharedString>,
}

impl OverlayStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let story: WeakEntity<Self> = cx.weak_entity();
            Self {
                overlay: Overlay::new(size(px(320.), px(160.)), move |_, cx| {
                    let card = story.upgrade().is_some_and(|story| story.read(cx).card);
                    pieces("overlay", card, story.clone(), cx).into_any_element()
                }),
                card: true,
                problem: None,
            }
        })
    }

    fn show(&mut self, cx: &mut Context<Self>) {
        // Opening the window draws the story's own content, so it waits
        // until this update is over.
        let overlay = self.overlay.clone();
        cx.spawn(async move |this, cx| {
            let result = cx.update(|cx| overlay.show(cx));
            this.update(cx, |this, cx| {
                this.problem = result.err().map(|error| format!("{error:#}").into());
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        self.overlay.hide(cx);
        cx.notify();
    }
}

/// A card above a bar. The gap between them is not part of the overlay.
fn pieces(
    id: &'static str,
    card: bool,
    story: WeakEntity<OverlayStory>,
    cx: &App,
) -> impl IntoElement {
    let close_card = story.clone();
    v_flex()
        .items_center()
        .gap_2()
        .children(card.then(|| {
            OverlaySurface::new()
                .w(px(320.))
                .p_3()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .child("Copied. Click where it should go and paste."),
                )
                .child(overlay_control(
                    Button::new((id, 0usize))
                        .label("Close")
                        .small()
                        .on_click(move |_, _, cx| {
                            close_card
                                .update(cx, |story, cx| {
                                    story.card = false;
                                    cx.notify();
                                })
                                .ok();
                        }),
                ))
        }))
        .child(
            OverlaySurface::new()
                .h(px(36.))
                .rounded(cx.theme().radius_full())
                .pl_4()
                .pr_1()
                .flex()
                .items_center()
                .gap_3()
                .text_sm()
                .child(div().size_2().rounded_full().bg(cx.theme().danger))
                .child("Listening")
                .child(overlay_control(
                    Button::new((id, 1usize))
                        .label("Stop")
                        .ghost()
                        .small()
                        .on_click(move |_, _, cx| {
                            story.update(cx, |story, cx| story.hide(cx)).ok();
                        }),
                )),
        )
}

impl Story for OverlayStory {
    fn title() -> &'static str {
        "Overlay"
    }

    fn description() -> &'static str {
        "A panel that floats over other applications and never takes the keyboard."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for OverlayStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.overlay.is_shown();
        v_flex()
            .w_full()
            .items_center()
            .gap_6()
            .child(
                section("Surfaces")
                    .description("Each surface takes clicks; the gap between them does not.")
                    .w(px(520.))
                    .child(pieces("page", self.card, cx.weak_entity(), cx)),
            )
            .child(
                section("Over other applications")
                    .description("Show it, then keep typing in another application.")
                    .w(px(520.))
                    .child(
                        v_flex()
                            .items_center()
                            .gap_3()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(Button::new("show").label("Show").primary().on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.card = true;
                                            this.show(cx);
                                        }),
                                    ))
                                    .child(
                                        Button::new("hide")
                                            .label("Hide")
                                            .disabled(!shown)
                                            .on_click(cx.listener(|this, _, _, cx| this.hide(cx))),
                                    ),
                            )
                            .children(self.problem.clone().map(|problem| {
                                div().text_sm().text_color(cx.theme().danger).child(problem)
                            })),
                    ),
            )
    }
}
