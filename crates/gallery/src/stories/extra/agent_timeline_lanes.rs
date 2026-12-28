// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the agent timeline lanes.

use crate::Story;
use isonomic_ui::assets::IconName;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, Render, SharedString, Window,
};
use isonomic_ui_extra::agent_timeline_lanes::{
    AgentTimelineLanes, LaneDecision, LaneHandoff, LaneTask,
};
use isonomic_ui_extra::common::Tone;

/// Fifteen minutes of a close run across four assistants. The story keeps
/// the selection.
pub struct AgentTimelineLanesStory {
    selected: Option<SharedString>,
}

impl AgentTimelineLanesStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { selected: None })
    }
}

impl Story for AgentTimelineLanesStory {
    fn title() -> &'static str {
        "Agent timeline lanes"
    }

    fn description() -> &'static str {
        "One lane per assistant, with its tasks as blocks, the handoffs between lanes and the decisions taken."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for AgentTimelineLanesStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let select = cx.entity();
        AgentTimelineLanes::new(
            "close-lanes",
            vec![
                ("lead".into(), "Coordinator".into()),
                ("recon".into(), "Reconciler".into()),
                ("cards".into(), "Card matcher".into()),
                ("pay".into(), "Payables".into()),
            ],
            1800,
        )
        .title("March close")
        .model("lead", "Large model")
        .model("recon", "Medium model")
        .model("cards", "Small model")
        .model("pay", "Medium model")
        .tasks(vec![
            LaneTask::new("t1", "lead", 0, 480, "Plan the close")
                .apps([IconName::Document, IconName::Chat]),
            LaneTask::new("t2", "recon", 540, 1000, "Match the bank lines")
                .apps([IconName::Wallet, IconName::DataBase]),
            LaneTask::new("t3", "cards", 520, 1260, "Match 214 card payouts")
                .apps([IconName::Purchase, IconName::Search])
                .tone(Tone::Danger),
            LaneTask::new("t4", "pay", 560, 1060, "Build Friday's run")
                .apps([IconName::Calendar, IconName::Wallet]),
            LaneTask::new("t5", "pay", 1160, 0, "Ask for approval")
                .apps([IconName::Email])
                .running()
                .tone(Tone::Warning),
            LaneTask::new("t6", "recon", 1340, 0, "Decide where to post")
                .apps([IconName::DataBase])
                .running(),
            LaneTask::new("t7", "lead", 1240, 0, "Draft the close note")
                .apps([IconName::Document, IconName::Email])
                .running(),
        ])
        .handoffs(vec![
            LaneHandoff {
                at: 490,
                from: "lead".into(),
                to: "cards".into(),
            },
            LaneHandoff {
                at: 500,
                from: "lead".into(),
                to: "recon".into(),
            },
            LaneHandoff {
                at: 510,
                from: "lead".into(),
                to: "pay".into(),
            },
            LaneHandoff {
                at: 1280,
                from: "cards".into(),
                to: "recon".into(),
            },
        ])
        .decisions(vec![
            LaneDecision {
                id: "d1".into(),
                lane: "lead".into(),
                at: 240,
                label: "Cards first, then bank".into(),
            },
            LaneDecision {
                id: "d2".into(),
                lane: "cards".into(),
                at: 800,
                label: "Widen the date window to 3 days".into(),
            },
            LaneDecision {
                id: "d3".into(),
                lane: "recon".into(),
                at: 1560,
                label: "Ask Maya before posting to April".into(),
            },
        ])
        .selected(self.selected.clone())
        .on_select(move |id, _, cx| {
            select.update(cx, |this, cx| {
                this.selected = Some(id.clone());
                cx.notify();
            })
        })
    }
}
