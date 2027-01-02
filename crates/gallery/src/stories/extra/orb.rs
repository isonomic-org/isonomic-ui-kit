// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compare the two thinking sizes and the agent activity movements.

use crate::Story;
use isonomic_ui::component::{TextRole as _, button::Button, h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, div, px,
};
use isonomic_ui_extra::{
    orb::{
        AgentOrb, AgentOrbState as Agent, AgentOrbVariant as Variant, OrbSize, ThinkingOrb,
        ThinkingOrbState as Think,
    },
    thinking_indicator::ThinkingIndicator,
};

/// The same controls pause and resume every sample.
pub struct OrbStory {
    paused: bool,
}

impl OrbStory {
    /// Start with the system motion preference.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { paused: false })
    }
}

impl Story for OrbStory {
    fn title() -> &'static str {
        "Status orbs"
    }

    fn description() -> &'static str {
        "Thinking and agent activity marks, shown in the current text colour."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for OrbStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        use Variant::*;
        let paused = self.paused;
        let thinking = [
            Think::Working,
            Think::Searching,
            Think::Solving,
            Think::Listening,
            Think::Connecting,
            Think::Weaving,
            Think::Composing,
            Think::Breathing,
            Think::Shaping,
        ];
        let agents = [
            (Agent::Idle, &[Standard, Blink][..]),
            (Agent::Working, &[Standard, Gyro]),
            (Agent::Reasoning, &[Standard, Twins]),
            (Agent::Searching, &[Standard, Lighthouse]),
            (Agent::Background, &[Standard, Spiral]),
            (Agent::Retrying, &[Standard, Surge]),
            (Agent::Compacting, &[Standard, Squeeze, Fuse]),
            (Agent::Waiting, &[Standard]),
            (
                Agent::Using,
                &[Standard, Tap, Scroll, Type, Zoom, Snap, Record],
            ),
        ];
        v_flex()
            .gap_4()
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        Button::new("pause-orbs")
                            .label(if paused { "Resume orbs" } else { "Pause orbs" })
                            .on_click(cx.listener(|story, _, _, cx| {
                                story.paused = !story.paused;
                                cx.notify();
                            })),
                    )
                    .child(
                        ThinkingIndicator::with_orb(
                            "lookup",
                            AgentOrb::new(Agent::Searching).paused(paused),
                        )
                        .label("Checking the timetable…"),
                    ),
            )
            .child(div().text_title().child("Thinking"))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_4()
                    .children(thinking.into_iter().enumerate().map(|(ix, state)| {
                        v_flex()
                            .gap_2()
                            .items_center()
                            .w(px(104.))
                            .child(
                                ThinkingOrb::new(state)
                                    .id(("large", ix))
                                    .size(OrbSize::Large)
                                    .paused(paused),
                            )
                            .child(ThinkingOrb::new(state).id(("small", ix)).paused(paused))
                            .child(div().text_caption().child(format!("{state:?}")))
                    })),
            )
            .child(div().text_title().child("Agent activity"))
            .children(agents.into_iter().map(|(state, variants)| {
                h_flex()
                    .flex_wrap()
                    .gap_3()
                    .child(div().w(px(104.)).text_label().child(format!("{state:?}")))
                    .children(variants.iter().map(|&variant| {
                        h_flex()
                            .gap_1()
                            .child(
                                AgentOrb::new(state)
                                    .id(format!("{state:?}-{variant:?}"))
                                    .variant(variant)
                                    .paused(paused),
                            )
                            .child(div().text_caption().child(format!("{variant:?}")))
                    }))
            }))
    }
}
