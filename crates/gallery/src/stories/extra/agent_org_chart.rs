// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the agent org chart.

use crate::Story;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div, px,
};
use isonomic_ui_extra::agent_org_chart::{
    AgentOrgChart, OrgEscalation, OrgEvent, OrgNode, OrgStatus,
};

/// A small operations team: two leads, each with agents of their own.
pub struct AgentOrgChartStory {
    tree: Entity<AgentOrgChart>,
    list: Entity<AgentOrgChart>,
    last: SharedString,
    _events: Vec<Subscription>,
}

fn team(cx: &App) -> Vec<OrgNode> {
    let theme = cx.theme();
    vec![
        OrgNode::person("lena", "Lena Okafor").role("Operations director"),
        OrgNode::person("noah", "Noah Brandt")
            .parent("lena")
            .role("Help desk lead"),
        OrgNode::person("mara", "Ines Cardoso")
            .parent("lena")
            .role("Engineering lead"),
        OrgNode::agent("triage", "Triage")
            .parent("noah")
            .model("Fast model")
            .tool("Tickets", AssetIcon::Ticket)
            .tool("Email", AssetIcon::Email)
            .tool("Search", AssetIcon::Search)
            .status(OrgStatus::Working)
            .task("Sorting the morning queue")
            .color(theme.info),
        OrgNode::agent("refunds", "Refunds")
            .parent("noah")
            .model("Careful model")
            .tool("Payments", AssetIcon::Money)
            .tool("Tickets", AssetIcon::Ticket)
            .status(OrgStatus::Waiting)
            .task("Refund of 240.00 for order 1182")
            .color(theme.chart_2),
        OrgNode::agent("review", "Code review")
            .parent("mara")
            .model("Careful model")
            .tool("Code", AssetIcon::Code)
            .tool("Terminal", AssetIcon::Terminal)
            .status(OrgStatus::Working)
            .task("Reviewing the billing export")
            .color(theme.chart_3),
        OrgNode::agent("tests", "Test runner")
            .parent("mara")
            .model("Fast model")
            .tool("Terminal", AssetIcon::Terminal)
            .tool("Tests", AssetIcon::TestTool)
            .tool("Code", AssetIcon::Code)
            .tool("Tools", AssetIcon::Tools)
            .status(OrgStatus::Idle)
            .color(theme.chart_4),
        OrgNode::agent("docs", "Docs writer")
            .parent("mara")
            .model("Fast model")
            .tool("Documents", AssetIcon::Document)
            .status(OrgStatus::Working)
            .task("Writing the webhook retry guide")
            .color(theme.success),
    ]
}

fn asks() -> Vec<OrgEscalation> {
    vec![OrgEscalation::new(
        "refund-1182",
        "refunds",
        "Approve a 240.00 refund? It is over my 200.00 limit.",
    )]
}

impl AgentOrgChartStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let tree = cx.new(|cx| {
                AgentOrgChart::new(team(cx), cx)
                    .title("Operations")
                    .escalations(asks())
            });
            let list = cx.new(|cx| {
                AgentOrgChart::new(team(cx), cx)
                    .title("Operations")
                    .list(true)
                    .escalations(asks())
            });
            let events = [&tree, &list]
                .into_iter()
                .map(|entity| {
                    cx.subscribe_in(
                        entity,
                        window,
                        |this: &mut Self, _, event: &OrgEvent, _, cx| {
                            this.last = match event {
                                OrgEvent::Open(Some(id)) => format!("Opened {id}"),
                                OrgEvent::Open(None) => "Closed the details".into(),
                                OrgEvent::Approve(id) => format!("Approved {id}"),
                                OrgEvent::Reply(id) => format!("Replying to {id}"),
                            }
                            .into();
                            cx.notify();
                        },
                    )
                })
                .collect();
            Self {
                tree,
                list,
                last: "Hover a card to see who it reports to. Enter opens its details.".into(),
                _events: events,
            }
        })
    }
}

impl Story for AgentOrgChartStory {
    fn title() -> &'static str {
        "Agent org chart"
    }

    fn description() -> &'static str {
        "Who reports to whom across people and agents, with the questions agents send up."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for AgentOrgChartStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap(px(32.))
            .child(self.tree.clone())
            .child(div().w(px(360.)).max_w_full().child(self.list.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
