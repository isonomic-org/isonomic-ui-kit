// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the approval stack.

use crate::Story;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, Render, SharedString, Window,
};
use isonomic_ui_extra::approval_stack::{
    ApprovalStack, DecidedRequest, DiffLine, GrantScope, PendingRequest, RequestRisk,
    StackDecision, grant_note, reject_note,
};

/// One undoable step: the requests it took off, where they were, and the
/// words for the undo line.
struct Step {
    taken: Vec<(usize, PendingRequest)>,
    note: SharedString,
    decision: StackDecision,
}

/// A deck and a queue of requests that the story owns.
#[derive(Default)]
struct Pile {
    waiting: Vec<PendingRequest>,
    history: Vec<Step>,
}

impl Pile {
    fn new(waiting: Vec<PendingRequest>) -> Self {
        Self {
            waiting,
            history: Vec::new(),
        }
    }

    /// Take these requests off and remember how to put them back.
    fn take(
        &mut self,
        ids: &[SharedString],
        decision: StackDecision,
        note: impl Fn(&[SharedString]) -> String,
    ) {
        let mut taken = Vec::new();
        let mut actions = Vec::new();
        for id in ids {
            if let Some(at) = self.waiting.iter().position(|r| &r.id == id) {
                let request = self.waiting.remove(at);
                actions.push(request.action.clone());
                taken.push((at, request));
            }
        }
        if !taken.is_empty() {
            self.history.push(Step {
                taken,
                note: note(&actions).into(),
                decision,
            });
        }
    }

    fn undo(&mut self) {
        if let Some(step) = self.history.pop() {
            for (at, request) in step.taken.into_iter().rev() {
                let at = at.min(self.waiting.len());
                self.waiting.insert(at, request);
            }
        }
    }

    fn decided(&self) -> usize {
        self.history.iter().map(|step| step.taken.len()).sum()
    }

    fn note(&self) -> Option<SharedString> {
        self.history.last().map(|step| step.note.clone())
    }

    /// Everything decided, newest first.
    fn decided_list(&self) -> Vec<DecidedRequest> {
        self.history
            .iter()
            .rev()
            .flat_map(|step| {
                step.taken.iter().map(move |(_, request)| {
                    DecidedRequest::new(
                        request.action.clone(),
                        request.from.clone(),
                        step.decision,
                        "just now",
                    )
                })
            })
            .collect()
    }
}

/// Requests a coding assistant and its helpers wait on while launching a
/// pricing page. Every step can be undone.
pub struct ApprovalStackStory {
    deck: Pile,
}

fn requests() -> Vec<PendingRequest> {
    vec![
        PendingRequest::new(
            "prices",
            "Coder",
            "Change prices in pricing.rs",
            RequestRisk::High,
        )
        .kind("File change")
        .asked("1m ago")
        .summary("Changes what customers pay from Monday")
        .diff(
            "src/billing/pricing.rs",
            vec![
                DiffLine::Same("pub const PLANS: [Plan; 2] = [".into()),
                DiffLine::Removed("    Plan::new(\"pro\", 8, \"usd\"),".into()),
                DiffLine::Added("    Plan::new(\"pro\", 10, \"usd\"),".into()),
                DiffLine::Removed("    Plan::new(\"team\", 12, \"usd\"),".into()),
                DiffLine::Added("    Plan::new(\"team\", 15, \"usd\").min_seats(3),".into()),
                DiffLine::Same("];".into()),
            ],
        )
        .detail("Branch", "launch-pricing")
        .detail("Tests", "41 passed, 0 failed")
        .holds(["Deploy to production", "Post to the launch channel"]),
        PendingRequest::new(
            "pay",
            "Payables assistant",
            "Pay Harbour Supply $1,240.50",
            RequestRisk::High,
        )
        .detail("Invoice", "2291, due 14 days ago")
        .detail("From", "Operating, \u{2026}4417")
        .detail("When", "Tomorrow, 09:00")
        .asked("6 min ago"),
        PendingRequest::new(
            "void",
            "Billing assistant",
            "Void invoice 2240",
            RequestRisk::High,
        )
        .detail("Reason", "Issued twice; 2241 was paid")
        .asked("22 min ago"),
        PendingRequest::new(
            "email",
            "Collections",
            "Send a second reminder to Northwind Dental",
            RequestRisk::Medium,
        )
        .detail("Owed", "$3,120.00, 41 days")
        .detail("Tone", "Firm")
        .asked("1 h ago"),
        PendingRequest::new(
            "rule",
            "Tidy-up assistant",
            "File Shell receipts under Vehicle costs from now on",
            RequestRisk::Low,
        )
        .asked("2 h ago"),
        PendingRequest::new(
            "merge",
            "Contacts assistant",
            "Merge two contacts named Dana Whitlock",
            RequestRisk::Low,
        )
        .asked("3 h ago"),
    ]
}

impl ApprovalStackStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        let mut deck = Pile::new(requests());
        deck.waiting.insert(
            0,
            PendingRequest::new(
                "migrate",
                "Coder",
                "Run the database migration",
                RequestRisk::Medium,
            ),
        );
        deck.take(&["migrate".into()], StackDecision::Approve, |actions| {
            format!("Approved: {}", actions.join(", "))
        });
        cx.new(|_| Self { deck })
    }
}

impl Story for ApprovalStackStory {
    fn title() -> &'static str {
        "Approval stack"
    }

    fn description() -> &'static str {
        "Pending requests as a deck of cards to approve, edit or reject."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

impl Render for ApprovalStackStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let pile = move || {
            let view = view.clone();
            move |cx: &mut App, change: &dyn Fn(&mut Pile)| {
                view.update(cx, |this, cx| {
                    change(&mut this.deck);
                    cx.notify();
                })
            }
        };
        let (decide, grant, reject, undo) = (pile(), pile(), pile(), pile());
        let data = &self.deck;
        ApprovalStack::new("approvals", data.waiting.clone())
            .goal("Launch the new pricing page")
            .run_status(if data.waiting.is_empty() {
                "Running".to_string()
            } else {
                format!("Paused \u{2013} {} steps wait on you", data.waiting.len())
            })
            .decided(data.decided())
            .note(data.note())
            .history(data.decided_list())
            .on_decide(move |id, decision, _, cx| {
                let id = id.clone();
                decide(cx, &move |pile| {
                    pile.take(std::slice::from_ref(&id), decision, |actions| {
                        format!(
                            "{}: {}",
                            isonomic_ui_extra::approval_stack::decision_words(decision),
                            actions.join(", ")
                        )
                    })
                })
            })
            .on_grant(move |ids, scope: GrantScope, _, cx| {
                let ids = ids.to_vec();
                grant(cx, &move |pile| {
                    pile.take(&ids, StackDecision::Approve, |actions| {
                        grant_note(actions, scope)
                    })
                })
            })
            .on_reject_many(move |ids, _, cx| {
                let ids = ids.to_vec();
                reject(cx, &move |pile| {
                    pile.take(&ids, StackDecision::Reject, reject_note)
                })
            })
            .on_undo(move |_, cx| undo(cx, &|pile| pile.undo()))
    }
}
