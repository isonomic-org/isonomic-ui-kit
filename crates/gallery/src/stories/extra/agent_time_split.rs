// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the agent time split.

use crate::Story;
use isonomic_ui::component::{h_flex, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, px,
};
use isonomic_ui_extra::agent_time_split::{AgentTimeSplit, TimeSlice};

const HOUR: f64 = 3_600_000.;
const MINUTE: f64 = 60_000.;

/// A support agent's week at work, a research agent that waits on people a
/// lot, and an agent with more parts than the card names.
pub struct AgentTimeSplitStory;

impl AgentTimeSplitStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self)
    }
}

impl Story for AgentTimeSplitStory {
    fn title() -> &'static str {
        "Agent time split"
    }

    fn description() -> &'static str {
        "Where an agent's time went, as a strip of ticks under the total, with each part's time and share."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for AgentTimeSplitStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let support = AgentTimeSplit::new(
            "support-week",
            [
                TimeSlice::new("work", "Working", 38. * HOUR + 48. * MINUTE),
                TimeSlice::new("tools", "Tool calls", 11. * HOUR + 5. * MINUTE),
                TimeSlice::new("wait", "Waiting on you", 6. * HOUR + 20. * MINUTE),
                TimeSlice::new("idle", "Idle", 2. * HOUR + 12. * MINUTE),
            ],
        )
        .title("Help desk bot, past week")
        .live(true)
        .on_action("Open", |_, _| {});

        let research = AgentTimeSplit::new(
            "research-day",
            [
                TimeSlice::new("work", "Working", 2. * HOUR + 40. * MINUTE),
                TimeSlice::new("wait", "Waiting on reviewers", 5. * HOUR + 2. * MINUTE),
                TimeSlice::new("idle", "Idle", 20. * MINUTE),
                TimeSlice::new("retry", "Retrying", 30_000.),
            ],
        )
        .title("Research agent today")
        .ticks(40);

        let busy = AgentTimeSplit::new(
            "many-parts",
            [
                TimeSlice::new("work", "Working", 120. * HOUR),
                TimeSlice::new("browse", "Browsing", 22. * HOUR),
                TimeSlice::new("tools", "Tool calls", 31. * HOUR),
                TimeSlice::new("wait", "Waiting on you", 9. * HOUR),
                TimeSlice::new("queue", "Queued", 4. * HOUR),
                TimeSlice::new("idle", "Idle", 3. * HOUR),
            ],
        )
        .title("Fleet this month")
        .ticks(96);

        v_flex()
            .gap_6()
            .child(
                h_flex()
                    .flex_wrap()
                    .items_start()
                    .gap_6()
                    .child(support)
                    .child(research),
            )
            .child(div_width(busy))
    }
}

fn div_width(card: AgentTimeSplit) -> AgentTimeSplit {
    card.max_w(px(360.))
}
