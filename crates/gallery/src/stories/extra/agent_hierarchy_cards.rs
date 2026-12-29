// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the agent hierarchy cards.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, IconName, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div,
};
use isonomic_ui_extra::agent_hierarchy_cards::{AgentHierarchyCards, AgentNode, AgentState};

/// Shows a month-end close run by a lead assistant and five helpers. The
/// story keeps the folded branches and the selected card.
pub struct AgentHierarchyCardsStory {
    folded: Vec<SharedString>,
    selected: Option<SharedString>,
    menu_open: bool,
}

fn team() -> AgentNode {
    AgentNode::new("lead", "Coordinator", "Large model")
        .state(AgentState::Working("Waiting for two helpers".into()))
        .progress(14, "$0.61")
        .context(36_000, 200_000)
        .tools([IconName::Globe, IconName::SquareTerminal])
        .helper(
            AgentNode::new("recon", "Reconciler", "Medium model")
                .state(AgentState::Working("Matching 214 card payouts".into()))
                .progress(38, "$0.27")
                .context(12_000, 200_000)
                .tools([IconName::SquareTerminal, IconName::FileText])
                .helper(
                    AgentNode::new("bank", "Bank matcher", "Small model")
                        .state(AgentState::Done)
                        .progress(22, "$0.09")
                        .context(960, 32_000),
                )
                .helper(
                    AgentNode::new("cards", "Card matcher", "Small model")
                        .state(AgentState::Failed("The March ledger is locked".into()))
                        .progress(9, "$0.04")
                        .context(3_000, 64_000),
                ),
        )
        .helper(
            AgentNode::new("payables", "Payables", "Medium model")
                .state(AgentState::Waiting("Maya's approval".into()))
                .progress(11, "$0.08")
                .context(8_000, 200_000)
                .tools([IconName::Globe, IconName::BookOpen])
                .helper(
                    AgentNode::new("lookup", "Supplier lookup", "Small model")
                        .context(1_000, 64_000),
                ),
        )
        .helper(
            AgentNode::new("report", "Report writer", "Large model")
                .state(AgentState::Idle)
                .context(6_000, 200_000)
                .tools([IconName::FileText])
                .helper(
                    AgentNode::new("tables", "Table builder", "Small model")
                        .context(6_000, 128_000),
                ),
        )
}

impl AgentHierarchyCardsStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            folded: Vec::new(),
            selected: None,
            menu_open: false,
        })
    }
}

impl Story for AgentHierarchyCardsStory {
    fn title() -> &'static str {
        "Agent hierarchy cards"
    }

    fn description() -> &'static str {
        "A lead assistant and the helpers it handed work to, as a tree of cards."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for AgentHierarchyCardsStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let select = cx.entity();
        let toggle = cx.entity();
        let menu = cx.entity();
        let team = team();
        let detail = self
            .selected
            .as_ref()
            .and_then(|id| team.find(id))
            .map(|node| format!("Selected: {}, {}", node.name, node.role))
            .unwrap_or_else(|| "Click a card to select it.".into());
        let detail = if self.menu_open {
            "Other tasks: Pay the suppliers, Chase late invoices".to_string()
        } else {
            detail
        };
        v_flex()
            .w_full()
            .gap_3()
            .child(
                AgentHierarchyCards::new("close-team", team)
                    .title("Close the March books")
                    .on_title_click(move |_, cx| {
                        menu.update(cx, |this, cx| {
                            this.menu_open = !this.menu_open;
                            cx.notify();
                        })
                    })
                    .folded(self.folded.clone())
                    .selected(self.selected.clone())
                    .on_select(move |id, _, cx| {
                        select.update(cx, |this, cx| {
                            this.selected = Some(id.clone());
                            cx.notify();
                        })
                    })
                    .on_toggle(move |id, _, cx| {
                        toggle.update(cx, |this, cx| {
                            if let Some(at) = this.folded.iter().position(|f| f == id) {
                                this.folded.remove(at);
                            } else {
                                this.folded.push(id.clone());
                            }
                            cx.notify();
                        })
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(detail),
            )
    }
}
