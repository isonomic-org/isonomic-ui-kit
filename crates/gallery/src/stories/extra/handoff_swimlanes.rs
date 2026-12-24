// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gallery story for the handoff swimlanes.

use crate::Story;
use isonomic_ui::component::v_flex;
use isonomic_ui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window,
};
use isonomic_ui_extra::handoff_swimlanes::{
    HandoffSwimlanes, LaneKind, SwimLane, SwimTask, TaskKind, TaskStatus,
};

/// A made-up order export fix moving between you, a lead, a coder, a reviewer
/// and a deploy tool, waiting on your approval; and the same run finished.
pub struct HandoffSwimlanesStory {
    approved: bool,
}

impl HandoffSwimlanesStory {
    /// Create the story view.
    pub fn view(_: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self { approved: false })
    }
}

impl Story for HandoffSwimlanesStory {
    fn title() -> &'static str {
        "Handoff swimlanes"
    }

    fn description() -> &'static str {
        "Who does what in an agent run: a lane per person, agent and tool, handoffs as arrows and approvals as diamonds you can approve in place."
    }

    fn new_view(window: &mut Window, cx: &mut App) -> Entity<impl Render> {
        Self::view(window, cx)
    }
}

fn lanes() -> Vec<SwimLane> {
    vec![
        SwimLane::new("you", "You")
            .kind(LaneKind::Person)
            .role("Owner"),
        SwimLane::new("lead", "Lead")
            .role("Plans the steps")
            .description("Plans the change and checks it lands."),
        SwimLane::new("coder", "Coder").role("Makes edits"),
        SwimLane::new("review", "Reviewer").role("Reads the diff"),
        SwimLane::new("deploy", "Deploy")
            .kind(LaneKind::Tool)
            .role("Ships builds"),
    ]
}

fn tasks(approved: bool, finished: bool) -> Vec<SwimTask> {
    use TaskStatus::*;
    let gate = match (approved || finished, finished) {
        (_, true) | (true, _) => Done,
        _ => Waiting,
    };
    let after_gate = |s: TaskStatus| {
        if finished {
            Done
        } else if approved {
            s
        } else {
            Queued
        }
    };
    vec![
        SwimTask::new("start", "you", "Fix export").kind(TaskKind::Start),
        SwimTask::new("plan", "lead", "Break down work")
            .status(Done)
            .duration("19s"),
        SwimTask::new("fix", "coder", "Fix the date columns")
            .status(Done)
            .duration("4m 05s")
            .detail("Writes dates in the shop's zone, not UTC."),
        SwimTask::new("tests", "coder", "Add tests")
            .status(Failed)
            .after(["fix"])
            .detail("One report still used the old zone."),
        SwimTask::new("retry", "coder", "Fix the edge case")
            .status(Done)
            .after(["tests"]),
        SwimTask::new("read", "review", "Review diff")
            .status(Done)
            .after(["retry"])
            .duration("52s"),
        SwimTask::new("notes", "lead", "Write notes")
            .status(if finished { Done } else { Active })
            .after(["plan"]),
        SwimTask::new("approve", "you", "Sign off build")
            .kind(TaskKind::Gate)
            .status(gate)
            .after(["read"]),
        SwimTask::new("ship", "deploy", "Deploy")
            .status(after_gate(Active))
            .after(["approve"]),
        SwimTask::new("end", "you", "Shipped")
            .kind(TaskKind::End)
            .status(after_gate(Queued))
            .after(["ship", "notes"]),
    ]
}

impl Render for HandoffSwimlanesStory {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        v_flex()
            .gap_6()
            .child(
                HandoffSwimlanes::new("swim-live", lanes(), tasks(self.approved, false))
                    .title("Fix the order export")
                    .on_approve(move |_, _, cx| {
                        view.update(cx, |this, cx| {
                            this.approved = true;
                            cx.notify();
                        });
                    })
                    .on_reject(|_, _, _| {}),
            )
            .child(
                HandoffSwimlanes::new("swim-done", lanes(), tasks(true, true))
                    .title("Last week's fix")
                    .lane_height(48.),
            )
    }
}
