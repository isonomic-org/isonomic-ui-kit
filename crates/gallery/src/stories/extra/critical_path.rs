// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the critical path.

use crate::Story;
use isonomic_ui::assets::IconName as AppIcon;
use isonomic_ui::component::v_flex;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window,
};
use isonomic_ui_extra::critical_path::{CriticalLane, CriticalPath, CriticalSpan, SpanKind};

/// A made-up research run: a planner hands work to a searcher and a writer,
/// and an editor merges what they bring back.
pub struct CriticalPathStory;

impl CriticalPathStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self)
    }
}

impl Story for CriticalPathStory {
    fn title() -> &'static str {
        "Critical path"
    }

    fn description() -> &'static str {
        "Which steps of a run set its end, with arrows for what waits on what and a what-if you can drag."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for CriticalPathStory {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let lanes = [
            CriticalLane::new("planner", "Planner").icon(AppIcon::Sparkles),
            CriticalLane::new("search", "Searcher").icon(AppIcon::Bot),
            CriticalLane::new("writer", "Writer").icon(AppIcon::Sparkles),
            CriticalLane::new("editor", "Editor").icon(AppIcon::Bot),
        ];
        let spans = [
            CriticalSpan::new("plan", "Plan the brief", "planner", SpanKind::Llm, 2_400.)
                .detail("Splits the question into three searches and an outline"),
            CriticalSpan::new("web", "Web search", "search", SpanKind::Tool, 3_800.)
                .icon(AppIcon::Globe)
                .icon(AppIcon::Search)
                .after(["plan"])
                .detail("Three queries, 42 results kept"),
            CriticalSpan::new("read", "Read sources", "search", SpanKind::Llm, 5_200.)
                .icon(AppIcon::Document)
                .detail("Reads the eight best pages"),
            CriticalSpan::new("outline", "Draft outline", "writer", SpanKind::Llm, 3_100.)
                .after(["plan"]),
            CriticalSpan::new("chart", "Build chart", "writer", SpanKind::Tool, 1_600.)
                .icon(AppIcon::Terminal)
                .failed(true)
                .detail("First try failed on a missing column, retried"),
            CriticalSpan::new("merge", "Merge and edit", "editor", SpanKind::Agent, 2_900.)
                .after(["read", "chart"]),
        ];
        let small = CriticalPath::new(
            "critical-path-small",
            [
                CriticalLane::new("one", "Agent"),
                CriticalLane::new("tools", "Tools"),
            ],
            [
                CriticalSpan::new("think", "Think", "one", SpanKind::Llm, 900.),
                CriticalSpan::new("fetch", "Fetch", "tools", SpanKind::Tool, 1_400.)
                    .icon(AppIcon::Globe)
                    .after(["think"]),
                CriticalSpan::new("answer", "Answer", "one", SpanKind::Llm, 1_100.)
                    .after(["fetch"]),
            ],
        )
        .title("Quick answer")
        .hint(None);

        v_flex()
            .items_start()
            .gap_6()
            .child(
                CriticalPath::new("critical-path", lanes, spans)
                    .title("Research run")
                    .step(250.),
            )
            .child(small)
    }
}
