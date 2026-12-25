// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the agent timing diagram.

use crate::Story;
use isonomic_ui::component::v_flex;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window,
};
use isonomic_ui_extra::agent_timing::{
    AgentTiming, ParticipantKind, SignalState, TimingHandoff, TimingParticipant, TimingSegment,
};

/// A made-up bug fix with a lead, a coder and a tester, still running and
/// waiting on you, and the same run once it finished.
pub struct AgentTimingStory;

impl AgentTimingStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self)
    }
}

impl Story for AgentTimingStory {
    fn title() -> &'static str {
        "Agent timing"
    }

    fn description() -> &'static str {
        "A run as a timing diagram: a signal line per agent that steps up when it thinks or calls a tool, with hand-offs between rows."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

fn participants() -> [TimingParticipant; 4] {
    [
        TimingParticipant::new("you", "You").kind(ParticipantKind::Person),
        TimingParticipant::new("lead", "Lead"),
        TimingParticipant::new("coder", "Coder"),
        TimingParticipant::new("tester", "Tester"),
    ]
}

fn segments(running: bool) -> Vec<TimingSegment> {
    let mut out = vec![
        TimingSegment::new("lead", SignalState::Thinking, 0.5)
            .end(4.)
            .label("Plotting a patch"),
        TimingSegment::new("lead", SignalState::Tool, 4.)
            .end(8.)
            .label("search_code"),
        TimingSegment::new("coder", SignalState::Thinking, 9.)
            .end(11.5)
            .label("Reading filter.ts"),
        TimingSegment::new("coder", SignalState::Tool, 11.5)
            .end(17.)
            .label("edit_file"),
        TimingSegment::new("tester", SignalState::Tool, 18.)
            .end(24.)
            .label("run_tests"),
        TimingSegment::new("lead", SignalState::Thinking, 24.5)
            .end(26.)
            .label("Checking results"),
    ];
    if running {
        out.push(TimingSegment::new("you", SignalState::Waiting, 26.5).label("Approve the merge"));
    } else {
        out.push(
            TimingSegment::new("you", SignalState::Waiting, 26.5)
                .end(33.)
                .label("Approve the merge"),
        );
        out.push(
            TimingSegment::new("lead", SignalState::Tool, 33.)
                .end(36.)
                .label("open_pr"),
        );
    }
    out
}

fn handoffs() -> [TimingHandoff; 5] {
    [
        TimingHandoff::new("you", "lead", 0.2).label("Fix the date filter bug"),
        TimingHandoff::new("lead", "coder", 8.6).label("Fix zones in filter.ts"),
        TimingHandoff::new("coder", "tester", 17.4).label("Run filter tests"),
        TimingHandoff::new("tester", "lead", 24.2).label("All green"),
        TimingHandoff::new("lead", "you", 26.2).label("Ready to merge?"),
    ]
}

impl Render for AgentTimingStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .items_start()
            .gap_6()
            .child(
                AgentTiming::new("agent-timing-live", participants(), segments(true))
                    .title("Fix the date filter")
                    .handoffs(handoffs())
                    .now(31.)
                    .duration(40.),
            )
            .child(
                AgentTiming::new("agent-timing-done", participants(), segments(false))
                    .title("Fix the date filter, finished")
                    .handoffs(handoffs()),
            )
    }
}
