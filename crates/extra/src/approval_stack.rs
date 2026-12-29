// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Approval stack: pending requests as a deck of cards to approve, edit or reject.
//!
//! The front card shows one request in full: who asks, what they'd do,
//! the details that matter and how risky it is. The next two peek out
//! behind it so the reviewer can see how much is waiting. Deciding moves the
//! front card off; the owner removes it and the next comes forward. An undo
//! line names the last decision.
//!
//! Keyboard: the stack is a Tab stop. A approves, R rejects, E edits and U
//! undoes the last decision.
//!
//! Opt in to grant scopes, so approving says for how long: once, for this
//! session or always (A, S and W). Or show the requests as a triage queue:
//! riskiest first under a risk filter, with a box on every row to pick many
//! and act on them together. In the queue Up and Down move, Space picks the
//! row, A, S and W grant, R rejects, F steps the filter and U undoes.

use std::rc::Rc;

use isonomic_ui::base::PressableExt as _;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _,
    StyledExt as _, ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    h_flex, look, press_fills, v_flex,
};
use isonomic_ui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{KeyStopExt as _, Tone, lifted_shadow, resting_shadow};

mod queue;
#[cfg(test)]
mod tests;

use queue::{
    count_words, next_filter, queue_step, risk_counts, risk_tone, row_words, send_grant,
    send_reject, targets, toggle_all, toggle_pick, triage,
};

/// How risky a request is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RequestRisk {
    /// Easy to undo.
    Low,
    /// Worth a look.
    Medium,
    /// Moves money or can't be undone.
    High,
}

/// One pending request.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingRequest {
    /// Identifies it.
    pub id: SharedString,
    /// Who asks.
    pub from: SharedString,
    /// What they'd do.
    pub action: SharedString,
    /// Details as label and value pairs.
    pub details: Vec<(SharedString, SharedString)>,
    /// How risky it is.
    pub risk: RequestRisk,
    /// When it was asked, as written.
    pub asked: SharedString,
    /// What kind of step it is, such as "File change".
    pub kind: Option<SharedString>,
    /// One line on what it changes, under the action.
    pub summary: Option<SharedString>,
    /// The change it would make: the file and its lines.
    pub diff: Option<(SharedString, Vec<DiffLine>)>,
    /// The later steps that wait on this one. Any makes it blocking.
    pub holds: Vec<SharedString>,
}

/// One line of a request's change.
#[derive(Debug, Clone, PartialEq)]
pub enum DiffLine {
    /// Unchanged, for context.
    Same(SharedString),
    /// Taken out.
    Removed(SharedString),
    /// Put in.
    Added(SharedString),
}

/// A request already decided, for the list under the deck.
#[derive(Debug, Clone, PartialEq)]
pub struct DecidedRequest {
    /// What it did.
    pub action: SharedString,
    /// Who asked.
    pub from: SharedString,
    /// What was decided.
    pub decision: StackDecision,
    /// When, as written.
    pub when: SharedString,
}

/// What the reviewer did with a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StackDecision {
    /// Let it go ahead.
    Approve,
    /// Stop it.
    Reject,
    /// Change it before deciding.
    Edit,
}

/// How long an approval lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GrantScope {
    /// This one request only.
    Once,
    /// Requests like it until the session ends.
    Session,
    /// Requests like it from now on.
    Always,
}

/// The undo line after a grant: "Allowed for this session: Pay a bill", or
/// "Allowed 3 requests always" for many.
pub fn grant_note(actions: &[SharedString], scope: GrantScope) -> String {
    match actions {
        [] => String::new(),
        [action] => format!("Allowed {}: {action}", scope.words()),
        many => format!("Allowed {} requests {}", many.len(), scope.words()),
    }
}

/// The undo line after rejecting many: "Rejected 2 requests".
pub fn reject_note(actions: &[SharedString]) -> String {
    match actions {
        [] => String::new(),
        [action] => format!("Rejected: {action}"),
        many => format!("Rejected {} requests", many.len()),
    }
}

type DecideHandler = Rc<dyn Fn(&SharedString, StackDecision, &mut Window, &mut App)>;
type UndoHandler = Rc<dyn Fn(&mut Window, &mut App)>;
type GrantHandler = Rc<dyn Fn(&[SharedString], GrantScope, &mut Window, &mut App)>;
type ManyHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;
type KeyHandler = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

/// Pending requests as a deck, front card first.
#[derive(IntoElement)]
pub struct ApprovalStack {
    id: ElementId,
    style: StyleRefinement,
    requests: Vec<PendingRequest>,
    decided: usize,
    last: Option<(SharedString, StackDecision)>,
    on_decide: Option<DecideHandler>,
    on_undo: Option<UndoHandler>,
    grant_scopes: bool,
    queue: bool,
    note: Option<SharedString>,
    on_grant: Option<GrantHandler>,
    on_reject_many: Option<ManyHandler>,
    goal: Option<SharedString>,
    run: Option<SharedString>,
    history: Vec<DecidedRequest>,
}

/// What the queue remembers between frames.
#[derive(Default)]
struct QueueUi {
    picked: Vec<SharedString>,
    cursor: Option<SharedString>,
    filter: Option<RequestRisk>,
    hovered: Option<SharedString>,
}

/// The words for a decision in the undo line.
pub fn decision_words(decision: StackDecision) -> &'static str {
    match decision {
        StackDecision::Approve => "Approved",
        StackDecision::Reject => "Rejected",
        StackDecision::Edit => "Sent back to edit",
    }
}

/// What the deck remembers between frames.
#[derive(Default)]
struct DeckUi {
    at: usize,
    context: bool,
    /// Which decided row is opened: its place from the newest and how long
    /// the list was then, so a new decision or an undo closes it rather than
    /// opening a different one.
    decided_open: Option<(usize, usize)>,
}

/// The theme's monospace family, for the diff.
fn theme_mono(cx: &App) -> SharedString {
    cx.theme().mono_font_family.clone()
}

mod logic;
mod logic_2;
mod render;
