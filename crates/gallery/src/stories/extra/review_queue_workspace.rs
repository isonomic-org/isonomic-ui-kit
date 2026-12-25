// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the review queue workspace.

use crate::Story;
use isonomic_ui::component::{ActiveTheme as _, IconName, v_flex};
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div,
};
use isonomic_ui_extra::review_queue_workspace::{
    FileLine, Proposal, ProposalRisk, ProposedChange, ProposedFile, ReviewQueueWorkspace, next_open,
};

/// Shows a morning's proposals from a bookkeeping assistant. The story keeps
/// the decisions and moves on to the next open proposal after each one.
pub struct ReviewQueueWorkspaceStory {
    proposals: Vec<Proposal>,
    current: Option<SharedString>,
}

fn proposals() -> Vec<Proposal> {
    vec![
        Proposal::new(
            "late-fee",
            "Charge late fees after 14 days, not 30",
            ProposalRisk::High,
        )
        .kind("Rule change")
        .reason("Most customers pay within ten days. A shorter wait brings the slow ones forward.")
        .from("Collections assistant", "28 min", 0)
        .file(ProposedFile::new(
            "rules/invoices/late-fees.txt",
            vec![
                FileLine::Same(7, "applies to: every open invoice".into()),
                FileLine::Removed(8, "charge after: 30 days".into()),
                FileLine::Removed(9, "skip when: the customer has a payment plan".into()),
                FileLine::Added(8, "charge after: 14 days".into()),
                FileLine::Same(9, "fee: 2% of what is owed".into()),
            ],
        ))
        .file(ProposedFile::new("rules/invoices/reminders.txt", Vec::new()).counts(4, 1))
        .note("I took out the payment plan rule, so 6 customers on a plan would be charged too.")
        .based_on(IconName::File, "Payment terms")
        .based_on(IconName::Inbox, "412 invoices"),
        Proposal::new(
            "pay-harbour",
            "Pay Harbour Supply 1,240.50",
            ProposalRisk::High,
        )
        .reason("Invoice 2291 is 14 days overdue and matches the purchase order.")
        .kind("Payment")
        .from("Payables assistant", "6 min", 2)
        .change(ProposedChange::new("Status", Some("Unpaid"), "Scheduled"))
        .change(ProposedChange::new("Pay on", None, "Tomorrow, 09:00"))
        .change(ProposedChange::new(
            "From account",
            None,
            "Operating, \u{2026}4417",
        )),
        Proposal::new("void-2240", "Void invoice 2240", ProposalRisk::High)
            .reason("It was issued twice; 2241 carries the same lines and was paid.")
            .kind("Invoice")
            .from("Billing assistant", "22 min", 1)
            .change(ProposedChange::new("Status", Some("Open"), "Void")),
        Proposal::new(
            "merge-dana",
            "Merge two contacts named Dana Whitlock",
            ProposalRisk::Medium,
        )
        .reason("Same email address and the same company.")
        .kind("Contacts")
        .from("Contacts assistant", "14 min", 3)
        .change(ProposedChange::new(
            "Phone",
            Some("(none)"),
            "+1 716 555 0148",
        ))
        .change(ProposedChange::new("Invoices", Some("4 and 2"), "6")),
        Proposal::new(
            "recat-fuel",
            "Move 3 fuel receipts to Vehicle costs",
            ProposalRisk::Low,
        )
        .reason("They were filed under Office supplies.")
        .kind("Receipts")
        .from("Tidy-up assistant", "11 min", 4)
        .change(ProposedChange::new(
            "Category",
            Some("Office supplies"),
            "Vehicle costs",
        )),
        Proposal::new(
            "rename-tag",
            "Rename the tag 'misc' to 'Sundries'",
            ProposalRisk::Low,
        )
        .kind("Tags")
        .from("Tidy-up assistant", "4 min", 5)
        .change(ProposedChange::new("Tag", Some("misc"), "Sundries")),
    ]
}

impl ReviewQueueWorkspaceStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            proposals: proposals(),
            current: None,
        })
    }
}

impl Story for ReviewQueueWorkspaceStory {
    fn title() -> &'static str {
        "Review queue workspace"
    }

    fn description() -> &'static str {
        "An assistant's proposals reviewed one at a time, riskiest first."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for ReviewQueueWorkspaceStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let story = cx.entity();
        let select = story.clone();
        v_flex()
            .w_full()
            .gap_3()
            .child(
                ReviewQueueWorkspace::new("morning-queue", self.proposals.clone())
                    .title("Proposals this morning")
                    .current(self.current.clone())
                    .on_select(move |id, _, cx| {
                        select.update(cx, |this, cx| {
                            this.current = Some(id.clone());
                            cx.notify();
                        })
                    })
                    .on_edit(|_, _, _| {})
                    .on_decide(move |id, decision, _, cx| {
                        story.update(cx, |this, cx| {
                            if let Some(proposal) = this.proposals.iter_mut().find(|p| &p.id == id)
                            {
                                proposal.decision = decision;
                            }
                            if decision.is_some() {
                                this.current =
                                    next_open(&this.proposals, Some(id)).or(Some(id.clone()));
                            }
                            cx.notify();
                        })
                    }),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Tab to the queue, then use J, K, A, E, R, S and U."),
            )
    }
}
