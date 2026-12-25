// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the agent loop.

use crate::Story;
use isonomic_ui::component::v_flex;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window,
};
use isonomic_ui_extra::agent_loop::{
    AgentLoop, ArtifactKind, ArtifactStatus, LoopArtifact, LoopBack, LoopStep, StepStatus,
};

/// A made-up dev loop on an app's profile screen, and a small finished one.
pub struct AgentLoopStory;

impl AgentLoopStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self)
    }
}

impl Story for AgentLoopStory {
    fn title() -> &'static str {
        "Agent loop"
    }

    fn description() -> &'static str {
        "Agents working in steps as a row of cards, with every time the run went back drawn as a counted arc."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for AgentLoopStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let steps = [
            LoopStep::new("plan", "Plan")
                .status(StepStatus::Done)
                .model("Large reasoning")
                .summary("Broke the job into 3 edits")
                .time(74_000.)
                .tokens(13_800.)
                .tools(["Tracker"]),
            LoopStep::new("build", "Build")
                .status(StepStatus::Running)
                .model("Code model")
                .summary("Fixing the Save button")
                .time(168_000.)
                .tokens(54_000.)
                .progress(0.4)
                .tools(["Repo", "Terminal"]),
            LoopStep::new("qa", "QA")
                .status(StepStatus::Queued)
                .model("Vision model")
                .tokens(19_500.)
                .tools(["Browser"]),
            LoopStep::new("review", "Review").model("Large reasoning"),
            LoopStep::new("security", "Security").summary("Dependency and secret scan"),
        ];
        let loops = [
            LoopBack::new("qa", "build", 2)
                .label("tests failed")
                .reasons([
                    "Save sits under the tab bar at 390px",
                    "Count is off by one item",
                ]),
            LoopBack::new("review", "plan", 0).label("needs a new plan"),
            LoopBack::new("security", "build", 1)
                .label("secret in diff")
                .reasons(["A test key was committed in a fixture"]),
        ];
        let artifacts = [
            LoopArtifact::new("shot", "Profile · 390px", ArtifactKind::Screenshot)
                .step("qa")
                .status(ArtifactStatus::Fail)
                .meta("390 × 844, tab bar overlaps"),
            LoopArtifact::new("build-log", "Build log", ArtifactKind::Log)
                .step("build")
                .status(ArtifactStatus::Pass)
                .lines(["$ make build", "compiling app", "built in 5.2s"]),
            LoopArtifact::new("scan", "Secret scan", ArtifactKind::Log)
                .step("security")
                .status(ArtifactStatus::Fail)
                .lines(["$ scan --staged", "1 finding: fixtures/save.json"]),
        ];

        let small = AgentLoop::new(
            "agent-loop-small",
            [
                LoopStep::new("draft", "Draft")
                    .status(StepStatus::Done)
                    .summary("Wrote the reply")
                    .tokens(3_200.),
                LoopStep::new("check", "Check")
                    .status(StepStatus::Done)
                    .summary("Tone and facts")
                    .tokens(1_100.),
                LoopStep::new("send", "Send")
                    .status(StepStatus::Done)
                    .summary("Sent to the customer")
                    .tokens(200.),
            ],
        )
        .title("Reply loop")
        .subtitle("support · ticket 7356")
        .loops([LoopBack::new("check", "draft", 1).label("tone too curt")]);

        v_flex()
            .items_start()
            .gap_6()
            .child(
                AgentLoop::new("agent-loop", steps)
                    .title("Fix loop")
                    .subtitle("app · profiles")
                    .loops(loops)
                    .artifacts(artifacts),
            )
            .child(small)
    }
}
