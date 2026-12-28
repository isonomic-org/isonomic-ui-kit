// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the agent issue stack.

use crate::Story;
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::component::tab::{Tab, TabBar};
use isonomic_ui::component::{ActiveTheme as _, press_fills, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px, transparent_black,
};
use isonomic_ui_extra::agent_issue_stack::{
    AgentIssueStack, IssueOwner, IssuePriority, IssueStackEvent, IssueStackVariant, StackIssue,
};

/// Six issues a small team of agents is working through, as a stack or a
/// cycle.
pub struct AgentIssueStackStory {
    stack: Entity<AgentIssueStack>,
    cycle: bool,
    last: SharedString,
    _events: Vec<Subscription>,
}

fn issues(cx: &App) -> Vec<StackIssue> {
    let theme = cx.theme();
    vec![
        StackIssue::new("backoff", "Researcher loops on a rate-limited search")
            .text("The code search tool keeps answering with a rate limit and the researcher retries at once. It should wait longer each time.")
            .icon(AssetIcon::Debug)
            .tint(theme.chart_4)
            .branch("fix/tool-backoff")
            .time("Just now")
            .priority(IssuePriority::Urgent)
            .owner(IssueOwner::new("Watchdog").color(theme.danger).working(true)),
        StackIssue::new("rounding", "Round invoice totals once, not per line")
            .text("Some totals were a cent off because every line was rounded before adding them up.")
            .icon(AssetIcon::Receipt)
            .tint(theme.chart_2)
            .pull("#527")
            .time("2 h ago")
            .priority(IssuePriority::Medium)
            .users(164)
            .owner(IssueOwner::new("Ledger").color(theme.chart_2).working(true)),
        StackIssue::new("signup", "Fix log-in after the session key change")
            .text("New accounts failed to create sessions once the session key changed. Triage found the cause and is writing the fix.")
            .icon(AssetIcon::Locked)
            .tint(theme.chart_5)
            .pull("#531")
            .time("6 min ago")
            .priority(IssuePriority::High)
            .users(93)
            .owner(IssueOwner::new("Triage").color(theme.info).working(true)),
        StackIssue::new("csv", "Add PDF receipts to the orders page")
            .text("Customers asked to save a receipt for each order to file with their records.")
            .icon(AssetIcon::Table)
            .tint(theme.warning)
            .branch("feat/pdf-receipts")
            .time("23 min ago")
            .priority(IssuePriority::Medium)
            .diff(187, 9)
            .owner(IssueOwner::new("Coder").color(theme.chart_3).working(true)),
        StackIssue::new("cleanup", "Remove the old onboarding flags")
            .text("Three flags from the spring launch are still read on every request.")
            .icon(AssetIcon::Clean)
            .tint(theme.info)
            .merged("#534")
            .time("41 min ago")
            .priority(IssuePriority::Low)
            .diff(72, 118)
            .owner(IssueOwner::new("Upkeep").color(theme.warning)),
        StackIssue::new("docs", "Document the new webhook retries")
            .text("Explain how often a failed delivery is tried again and how to replay one by hand.")
            .icon(AssetIcon::Document)
            .tint(theme.success)
            .branch("docs/webhooks")
            .time("1 h ago")
            .priority(IssuePriority::Low)
            .owner(IssueOwner::new("Docs").color(theme.success)),
    ]
}

impl AgentIssueStackStory {
    /// Create the story view.
    pub fn view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx: &mut Context<Self>| {
            let stack = cx.new(|cx| AgentIssueStack::new(issues(cx), cx));
            let events = vec![cx.subscribe_in(
                &stack,
                window,
                |this: &mut Self, _, event: &IssueStackEvent, _, cx| {
                    let IssueStackEvent::Show(id) = event;
                    this.last = format!("Showing {id}").into();
                    cx.notify();
                },
            )];
            Self {
                stack,
                cycle: false,
                last: "Hover to hold the stack still, or use the arrow keys.".into(),
                _events: events,
            }
        })
    }
}

impl Story for AgentIssueStackStory {
    fn title() -> &'static str {
        "Agent issue stack"
    }

    fn description() -> &'static str {
        "What your agents are on right now, one issue at a time, as a stack or a cycle."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for AgentIssueStackStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Each look darkens a little while held, the picked one too.
        let (_, held) = press_fills(transparent_black(), cx);
        v_flex()
            .gap_3()
            .items_center()
            .child(
                TabBar::new("issue-stack-look")
                    .segmented()
                    .selected_index(usize::from(self.cycle))
                    .on_click(cx.listener(|this, ix: &usize, _, cx| {
                        this.cycle = *ix == 1;
                        let variant = if this.cycle {
                            IssueStackVariant::Cycle
                        } else {
                            IssueStackVariant::Stack
                        };
                        this.stack
                            .update(cx, |stack, cx| stack.set_variant(variant, cx));
                        cx.notify();
                    }))
                    .child(Tab::new().label("Stack").active(move |s| s.bg(held)))
                    .child(Tab::new().label("Cycle").active(move |s| s.bg(held))),
            )
            .child(div().w(px(360.)).child(self.stack.clone()))
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(self.last.clone()),
            )
    }
}
