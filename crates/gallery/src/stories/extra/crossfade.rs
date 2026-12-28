// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the crossfade.

use crate::Story;
use isonomic_ui::component::button::{Button, ButtonRounded, ButtonVariants as _};
use isonomic_ui::component::{ActiveTheme as _, Sizable as _, TextRole as _, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, FocusHandle, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, Styled as _, Window, div, px,
};
use isonomic_ui_extra::crossfade::{Crossfade, Morph};

/// The release notes the card steps through: a tag and a line each.
const STAGES: [(&str, &str); 3] = [
    ("Shipped", "Dark mode is live for everyone."),
    (
        "Fixed",
        "Exports keep their column order, even with more than a hundred columns.",
    ),
    ("Coming soon", "Shared folders."),
];

/// A release card: Publish swaps its label in place, and Next swaps the note
/// inside, each old copy fading out as the new one fades in.
pub struct CrossfadeStory {
    publish: usize,
    stage: usize,
    /// The card's own focus, so Escape can tell when the keyboard is on it.
    focus: FocusHandle,
}

impl CrossfadeStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self {
            publish: 0,
            stage: 0,
            focus: cx.focus_handle(),
        })
    }

    fn tag_color(stage: usize, cx: &App) -> Hsla {
        let theme = cx.theme();
        match stage {
            0 => theme.success,
            1 => theme.info,
            _ => theme.warning,
        }
    }
}

impl Story for CrossfadeStory {
    fn title() -> &'static str {
        "Crossfade"
    }

    fn description() -> &'static str {
        "Swaps content in place: the old copy fades out as the new one fades in, while the box glides to the new size."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for CrossfadeStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let label = ["Publish", "Publishing…", "Published"][self.publish];
        let publish = cx.entity();
        let next = cx.entity();
        let stage = self.stage;
        let dots = (0..STAGES.len()).map(|ix| {
            let on = ix == stage;
            div()
                .h(px(6.))
                .w(px(if on { 16. } else { 6. }))
                .rounded_full()
                .bg(if on {
                    theme.foreground
                } else {
                    theme.foreground.opacity(0.12)
                })
        });

        v_flex()
            .id("crossfade-card")
            .w(px(360.))
            .gap_3()
            .p_4()
            .rounded(px(16.))
            .bg(theme.background)
            .border_1()
            .border_color(theme.border)
            .track_focus(&self.focus)
            // Escape goes back to the first note and a fresh draft; on the
            // first note already, it lets go of the focused control. It
            // passes on when neither changes anything.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key != "escape" || event.keystroke.modifiers.modified() {
                    return;
                }
                if (this.stage, this.publish) != (0, 0) {
                    this.stage = 0;
                    this.publish = 0;
                    cx.notify();
                } else if this.focus.contains_focused(window, cx) {
                    window.blur(cx);
                } else {
                    return;
                }
                cx.stop_propagation();
            }))
            .child(
                h_flex()
                    .items_start()
                    .justify_between()
                    .gap_3()
                    .child(
                        v_flex()
                            .child(
                                div()
                                    .text_size(px(15.))
                                    .line_height(px(22.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Release 2.4"),
                            )
                            .child(
                                div()
                                    .text_body()
                                    .text_color(theme.muted_foreground)
                                    .child("3 changes \u{b7} draft"),
                            ),
                    )
                    .child(
                        Button::new("crossfade-publish")
                            .primary()
                            .large()
                            .rounded(ButtonRounded::Size(px(10.)))
                            .child(
                                Crossfade::new("crossfade-publish-label", label, |key, _, _| {
                                    div().child(key.clone()).into_any_element()
                                })
                                .morph(Morph::Both),
                            )
                            .on_click(move |_, _, cx| {
                                publish.update(cx, |this, cx| {
                                    this.publish = (this.publish + 1) % 3;
                                    cx.notify();
                                })
                            }),
                    ),
            )
            .child(
                div()
                    .p(px(13.))
                    .rounded(px(12.))
                    .bg(theme.muted)
                    .child(Crossfade::new(
                        "crossfade-note",
                        format!("{stage}"),
                        |key, _, cx| {
                            // Each copy draws the note its own key names, so
                            // the leaving one keeps its words while it fades.
                            let stage = key.parse::<usize>().unwrap_or(0).min(STAGES.len() - 1);
                            let (tag, line) = STAGES[stage];
                            let tint = Self::tag_color(stage, cx);
                            v_flex()
                                .items_start()
                                .gap_1()
                                .child(
                                    div()
                                        .px_2()
                                        .h(px(22.))
                                        .flex()
                                        .items_center()
                                        .rounded_full()
                                        .bg(tint.opacity(0.14))
                                        .text_color(tint)
                                        .text_label()
                                        .child(tag),
                                )
                                .child(div().text_body_large().child(line))
                                .into_any_element()
                        },
                    )),
            )
            .child(
                h_flex()
                    .justify_between()
                    .child(h_flex().gap_1().children(dots))
                    .child(
                        Button::new("crossfade-next")
                            .outline()
                            .large()
                            .rounded(ButtonRounded::Size(px(10.)))
                            .label("Next")
                            .on_click(move |_, _, cx| {
                                next.update(cx, |this, cx| {
                                    this.stage = (this.stage + 1) % STAGES.len();
                                    cx.notify();
                                })
                            }),
                    ),
            )
    }
}
