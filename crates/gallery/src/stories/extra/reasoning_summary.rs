// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the reasoning summary.

use crate::Story;
use isonomic_ui::component::v_flex;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, px,
};
use isonomic_ui_extra::reasoning_summary::{
    Effort, ReasonModel, ReasonSource, ReasonStep, ReasoningSummary,
};

/// A made-up answer about upload caps, reasoned by three models, and the
/// same kind of answer still reasoning.
pub struct ReasoningSummaryStory;

impl ReasoningSummaryStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self)
    }
}

impl Story for ReasoningSummaryStory {
    fn title() -> &'static str {
        "Reasoning summary"
    }

    fn description() -> &'static str {
        "How an agent spent its time on one answer: a bar with a segment per step, the time per kind, the models that took part and the sources it searched."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

fn models() -> Vec<ReasonModel> {
    vec![
        ReasonModel::new("large", "Large model")
            .effort(Effort::Medium)
            .role("Researching")
            .provider("In-house")
            .tokens(36_700., 1_800.)
            .cost(0.21)
            .note("Best at reading long documents."),
        ReasonModel::new("fast", "Fast model")
            .effort(Effort::High)
            .role("Analyzing")
            .tokens(15_100., 700.)
            .cost(0.03),
        ReasonModel::new("code", "Code model")
            .effort(Effort::Max)
            .role("Solving")
            .tokens(8_300., 2_900.)
            .cost(0.12),
    ]
}

fn sources() -> Vec<ReasonSource> {
    vec![
        ReasonSource::new("API guide").detail("Upload caps and quotas"),
        ReasonSource::new("Changelog").detail("Caps raised in May"),
        ReasonSource::new("Forum").detail("Chunked upload thread"),
        ReasonSource::new("Status page").detail("No incidents this week"),
    ]
}

impl Render for ReasoningSummaryStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_6()
            .max_w(px(460.))
            .child(
                ReasoningSummary::new(
                    "reasoning-searching",
                    [ReasonStep::new("q1", "search")
                        .label("Searching the guide for upload caps")
                        .model("large")
                        .ms(3400.)
                        .running(true)],
                )
                .models(models())
                .sources(sources(), Some(24))
                .running(true)
                .estimate(9_000.)
                .agent("helper", None),
            )
            .child(
                ReasoningSummary::new(
                    "reasoning-done",
                    [
                        ReasonStep::new("s1", "search")
                            .label("Searched the guide for upload caps")
                            .model("large")
                            .ms(1800.),
                        ReasonStep::new("s2", "analyze")
                            .label("Compared caps across three plans")
                            .model("fast")
                            .ms(2200.),
                        ReasonStep::new("s3", "code")
                            .label("Split the upload in chunks")
                            .model("code")
                            .ms(1600.),
                        ReasonStep::new("s4", "test")
                            .label("Tried it on a test account")
                            .model("code")
                            .ms(2600.),
                        ReasonStep::new("s5", "search")
                            .label("Checked the changelog")
                            .model("large")
                            .ms(900.),
                        ReasonStep::new("s6", "write")
                            .label("Wrote the answer")
                            .model("large")
                            .ms(1900.),
                    ],
                )
                .models(models())
                .sources(sources(), Some(24))
                .agent("helper", None),
            )
            .child(
                ReasoningSummary::new(
                    "reasoning-live",
                    [
                        ReasonStep::new("p1", "plan")
                            .label("Planned the steps")
                            .model("large")
                            .ms(1200.),
                        ReasonStep::new("p2", "search")
                            .label("Searched the forum")
                            .model("large")
                            .ms(2400.),
                        ReasonStep::new("p3", "code")
                            .label("Writing a fix")
                            .model("code")
                            .ms(1500.)
                            .running(true),
                    ],
                )
                .models(models().into_iter().filter(|m| m.id() != "fast"))
                .running(true)
                .estimate(9_000.)
                .agent("fixer", None),
            )
    }
}
