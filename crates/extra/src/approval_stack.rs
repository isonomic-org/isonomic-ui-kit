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

impl DecidedRequest {
    /// Create a decided request.
    pub fn new(
        action: impl Into<SharedString>,
        from: impl Into<SharedString>,
        decision: StackDecision,
        when: impl Into<SharedString>,
    ) -> Self {
        Self {
            action: action.into(),
            from: from.into(),
            decision,
            when: when.into(),
        }
    }
}

impl PendingRequest {
    /// Create a request.
    pub fn new(
        id: impl Into<SharedString>,
        from: impl Into<SharedString>,
        action: impl Into<SharedString>,
        risk: RequestRisk,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            action: action.into(),
            details: Vec::new(),
            risk,
            asked: SharedString::default(),
            kind: None,
            summary: None,
            diff: None,
            holds: Vec::new(),
        }
    }

    /// Say what kind of step it is, such as "File change".
    pub fn kind(mut self, kind: impl Into<SharedString>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    /// One line on what it changes.
    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// The change it would make, shown as a diff on the front card.
    pub fn diff(mut self, file: impl Into<SharedString>, lines: Vec<DiffLine>) -> Self {
        self.diff = Some((file.into(), lines));
        self
    }

    /// The later steps that wait on it, which make it blocking.
    pub fn holds(mut self, steps: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.holds = steps.into_iter().map(Into::into).collect();
        self
    }

    /// Add a detail.
    pub fn detail(
        mut self,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        self.details.push((label.into(), value.into()));
        self
    }

    /// Say when it was asked.
    pub fn asked(mut self, when: impl Into<SharedString>) -> Self {
        self.asked = when.into();
        self
    }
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

impl GrantScope {
    /// Every scope, shortest first.
    pub const ALL: [GrantScope; 3] = [Self::Once, Self::Session, Self::Always];

    /// The button's words.
    pub fn label(self) -> &'static str {
        match self {
            Self::Once => "Allow once",
            Self::Session => "This session",
            Self::Always => "Always",
        }
    }

    /// The words after "Allowed", as in "Allowed for this session".
    pub fn words(self) -> &'static str {
        match self {
            Self::Once => "once",
            Self::Session => "for this session",
            Self::Always => "always",
        }
    }

    /// The key that grants with this scope.
    pub fn key(self) -> &'static str {
        match self {
            Self::Once => "a",
            Self::Session => "s",
            Self::Always => "w",
        }
    }

    fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scope| scope.key() == key)
    }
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

impl ApprovalStack {
    /// Create a stack. The first request is the front card.
    pub fn new(id: impl Into<ElementId>, requests: Vec<PendingRequest>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            requests,
            decided: 0,
            last: None,
            on_decide: None,
            on_undo: None,
            grant_scopes: false,
            queue: false,
            note: None,
            on_grant: None,
            on_reject_many: None,
            goal: None,
            run: None,
            history: Vec::new(),
        }
    }

    /// The goal the requests serve, beside the heading, such as the run's task.
    pub fn goal(mut self, goal: impl Into<SharedString>) -> Self {
        self.goal = Some(goal.into());
        self
    }

    /// Where the run stands, for the header's last figure, such as
    /// "Paused – 3 steps wait on 2 gates".
    pub fn run_status(mut self, run: impl Into<SharedString>) -> Self {
        self.run = Some(run.into());
        self
    }

    /// The requests decided so far, newest first, listed under the deck.
    pub fn history(mut self, history: Vec<DecidedRequest>) -> Self {
        self.history = history;
        self
    }

    /// Approve with a scope: once, for this session or always. The front
    /// card's Approve becomes three buttons, and A, S and W grant.
    pub fn grant_scopes(mut self, grant_scopes: bool) -> Self {
        self.grant_scopes = grant_scopes;
        self
    }

    /// Show every request as a triage queue instead of a deck: riskiest
    /// first, filtered by risk, with a box on each row to act on many.
    /// The queue always grants with a scope.
    pub fn queue(mut self, queue: bool) -> Self {
        self.queue = queue;
        self
    }

    /// Words for the undo line in place of the last decision, such as
    /// [`grant_note`] gives.
    pub fn note(mut self, note: Option<SharedString>) -> Self {
        self.note = note;
        self
    }

    /// Run with the requests granted and for how long. Without it a grant
    /// counts as approving each request in turn.
    pub fn on_grant(
        mut self,
        handler: impl Fn(&[SharedString], GrantScope, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_grant = Some(Rc::new(handler));
        self
    }

    /// Run with the requests rejected together. Without it each is rejected
    /// in turn.
    pub fn on_reject_many(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reject_many = Some(Rc::new(handler));
        self
    }

    /// How many were decided already this session, for the counter.
    pub fn decided(mut self, count: usize) -> Self {
        self.decided = count;
        self
    }

    /// The last decision, as the request's action and what was decided, for the undo line.
    pub fn last(mut self, last: Option<(SharedString, StackDecision)>) -> Self {
        self.last = last;
        self
    }

    /// Run with the front request and what was decided.
    pub fn on_decide(
        mut self,
        handler: impl Fn(&SharedString, StackDecision, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decide = Some(Rc::new(handler));
        self
    }

    /// Run when the last decision is undone.
    pub fn on_undo(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_undo = Some(Rc::new(handler));
        self
    }
}

impl Styled for ApprovalStack {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What the queue remembers between frames.
#[derive(Default)]
struct QueueUi {
    picked: Vec<SharedString>,
    cursor: Option<SharedString>,
    filter: Option<RequestRisk>,
    hovered: Option<SharedString>,
}

impl ApprovalStack {
    /// The triage queue, its keys, and what a screen reader hears for it.
    fn queue_view(
        &self,
        keyboard: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> (AnyElement, KeyHandler, String) {
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let ui = window.use_keyed_state(child_id("queue".into()), cx, |_, _| QueueUi::default());
        let requests = Rc::new(self.requests.clone());
        let (filter, cursor, picked, hovered) = ui.update(cx, |ui, _| {
            // Forget requests that were decided elsewhere.
            ui.picked.retain(|id| requests.iter().any(|r| &r.id == id));
            if ui
                .cursor
                .as_ref()
                .is_some_and(|id| !requests.iter().any(|r| &r.id == id))
            {
                ui.cursor = None;
            }
            (
                ui.filter,
                ui.cursor.clone(),
                ui.picked.clone(),
                ui.hovered.clone(),
            )
        });
        let order = triage(&requests, filter);
        let shown: Rc<Vec<SharedString>> =
            Rc::new(order.iter().map(|ix| requests[*ix].id.clone()).collect());
        let cursor_at = cursor
            .as_ref()
            .and_then(|id| shown.iter().position(|s| s == id));
        let chosen = targets(&picked, &shown, cursor.as_ref());
        let counts = risk_counts(&requests);
        let picked_shown = shown.iter().filter(|id| picked.contains(id)).count();

        let theme = cx.theme();
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let chip = theme.muted;
        let selected_fill = theme.info.opacity(0.08);
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;

        let grant = {
            let on_grant = self.on_grant.clone();
            let on_decide = self.on_decide.clone();
            let ui = ui.clone();
            Rc::new(
                move |ids: &[SharedString],
                      scope: GrantScope,
                      window: &mut Window,
                      cx: &mut App| {
                    ui.update(cx, |ui, cx| {
                        ui.picked.retain(|id| !ids.contains(id));
                        cx.notify();
                    });
                    send_grant(ids, scope, &on_grant, &on_decide, window, cx);
                },
            )
        };
        let reject = {
            let on_reject_many = self.on_reject_many.clone();
            let on_decide = self.on_decide.clone();
            let ui = ui.clone();
            Rc::new(
                move |ids: &[SharedString], window: &mut Window, cx: &mut App| {
                    ui.update(cx, |ui, cx| {
                        ui.picked.retain(|id| !ids.contains(id));
                        cx.notify();
                    });
                    send_reject(ids, &on_reject_many, &on_decide, window, cx);
                },
            )
        };

        // Filter buttons: all, then each risk with how many wait at it.
        let filter_button = |label: String, risk: Option<RequestRisk>, count: usize| {
            let ui = ui.clone();
            let name = match risk {
                Some(risk) => risk_tone(risk).1.to_string(),
                None => "All risks".to_string(),
            };
            Button::new(child_id(format!(
                "filter-{}",
                risk.map(|r| risk_tone(r).1).unwrap_or("all")
            )))
            .ghost()
            .xsmall()
            .selected(filter == risk)
            .label(label)
            .accessibility_label(format!(
                "{name}, {count} waiting{}",
                if filter == risk { ", shown" } else { "" }
            ))
            .on_click(move |_, _, cx| {
                ui.update(cx, |ui, cx| {
                    ui.filter = risk;
                    cx.notify();
                })
            })
        };
        let filters = h_flex()
            .gap_1()
            .flex_wrap()
            .child(filter_button(
                format!("All {}", requests.len()),
                None,
                requests.len(),
            ))
            .children(
                [RequestRisk::High, RequestRisk::Medium, RequestRisk::Low]
                    .into_iter()
                    .zip(counts)
                    .map(|(risk, count)| {
                        let word = match risk {
                            RequestRisk::High => "High",
                            RequestRisk::Medium => "Medium",
                            RequestRisk::Low => "Low",
                        };
                        filter_button(format!("{word} {count}"), Some(risk), count)
                    }),
            );

        // The bar that acts on the picked rows, or on the cursor's row.
        let all_picked = !shown.is_empty() && picked_shown == shown.len();
        let none_chosen = chosen.is_empty();
        let bar = h_flex()
            .flex_wrap()
            .gap_2()
            .px_2()
            .py_1p5()
            .rounded(radius)
            .bg(chip)
            .child(
                Checkbox::new(child_id("pick-all".into()))
                    .checked(all_picked)
                    .disabled(shown.is_empty())
                    .label(if picked_shown == 0 {
                        "Pick all".to_string()
                    } else {
                        format!("{picked_shown} picked")
                    })
                    .accessibility_label(if all_picked {
                        "Pick all shown, all picked".to_string()
                    } else {
                        format!("Pick all shown, {picked_shown} of {} picked", shown.len())
                    })
                    .on_click({
                        let ui = ui.clone();
                        let shown = shown.clone();
                        move |_, _, cx| {
                            ui.update(cx, |ui, cx| {
                                toggle_all(&mut ui.picked, &shown);
                                cx.notify();
                            })
                        }
                    }),
            )
            .child(div().flex_1())
            .child(
                Button::new(child_id("reject-picked".into()))
                    .xsmall()
                    .outline()
                    .danger()
                    .label("Reject")
                    .disabled(none_chosen)
                    .accessibility_label(format!("Reject {}", count_words(chosen.len())))
                    .on_click({
                        let reject = reject.clone();
                        let chosen = chosen.clone();
                        move |_, window, cx| reject(&chosen, window, cx)
                    }),
            )
            .children(GrantScope::ALL.into_iter().map(|scope| {
                let grant = grant.clone();
                let chosen = chosen.clone();
                Button::new(child_id(format!("grant-picked-{}", scope.key())))
                    .xsmall()
                    .map(|this| match scope {
                        GrantScope::Once => this.primary(),
                        _ => this.outline(),
                    })
                    .label(scope.label())
                    .disabled(none_chosen)
                    .accessibility_label(format!(
                        "Allow {} {}",
                        count_words(chosen.len()),
                        scope.words()
                    ))
                    .on_click(move |_, window, cx| grant(&chosen, scope, window, cx))
            }));

        // The rows, under a heading for each risk while every risk shows.
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut last_risk = None;
        for (at, ix) in order.iter().enumerate() {
            let request = &requests[*ix];
            if filter.is_none() && last_risk != Some(request.risk) {
                last_risk = Some(request.risk);
                let count = counts[2 - request.risk as usize];
                rows.push(
                    div()
                        .px_2()
                        .pt_2()
                        .pb_0p5()
                        .text_eyebrow()
                        .text_color(quiet)
                        .child(format!(
                            "{} \u{b7} {count}",
                            risk_tone(request.risk).1.to_uppercase()
                        ))
                        .into_any_element(),
                );
            }
            let (tone, risk_word) = risk_tone(request.risk);
            let tone_color = tone.color(cx);
            let is_picked = picked.contains(&request.id);
            let is_cursor = keyboard && cursor_at == Some(at);
            let hover = look::hover_fade(
                child_id(format!("row-hover-{}", request.id)),
                hovered.as_ref() == Some(&request.id) || is_cursor,
                window,
                cx,
            );
            let rest = if is_picked { selected_fill } else { fill };
            let (_, held) = press_fills(rest.blend(chip), cx);
            let id = request.id.clone();
            rows.push(
                h_flex()
                    .id(child_id(format!("row-{}", request.id)))
                    .role(Role::ListItem)
                    .aria_label(row_words(request, is_picked))
                    .aria_selected(is_picked)
                    .gap_2p5()
                    .px_2()
                    .py_1p5()
                    .rounded(radius)
                    .bg(look::mix(rest, rest.blend(chip), hover))
                    .active(move |style| style.bg(held))
                    .when(is_cursor, |this| this.focus_ring_style(window, cx))
                    .pressable(true)
                    .on_hover({
                        let ui = ui.clone();
                        let id = id.clone();
                        move |over, _, cx| {
                            ui.update(cx, |ui, cx| {
                                if *over {
                                    ui.hovered = Some(id.clone());
                                } else if ui.hovered.as_ref() == Some(&id) {
                                    ui.hovered = None;
                                }
                                cx.notify();
                            })
                        }
                    })
                    .on_click({
                        let ui = ui.clone();
                        let id = id.clone();
                        move |_, _, cx| {
                            ui.update(cx, |ui, cx| {
                                ui.cursor = Some(id.clone());
                                cx.notify();
                            })
                        }
                    })
                    .child(
                        Checkbox::new(child_id(format!("pick-{}", request.id)))
                            .checked(is_picked)
                            .tab_stop(false)
                            .accessibility_label(format!(
                                "Pick {}, {}",
                                request.action,
                                if is_picked { "picked" } else { "not picked" }
                            ))
                            .on_click({
                                let ui = ui.clone();
                                move |_, _, cx| {
                                    ui.update(cx, |ui, cx| {
                                        toggle_pick(&mut ui.picked, &id);
                                        cx.notify();
                                    })
                                }
                            }),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(request.action.clone()))
                            .child(div().truncate().text_caption().text_color(quiet).child(
                                if request.asked.is_empty() {
                                    request.from.to_string()
                                } else {
                                    format!("{} \u{b7} {}", request.from, request.asked)
                                },
                            )),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_1()
                            .px_1p5()
                            .rounded(corner::sm(cx))
                            .bg(tone.tint(cx))
                            .text_caption()
                            .text_color(tone_color)
                            .child(div().size(px(6.)).rounded_full_style(cx).bg(tone_color))
                            .child(risk_word),
                    )
                    .into_any_element(),
            );
        }
        let empty = rows.is_empty();

        let view = v_flex()
            .gap_2()
            .p_2()
            .rounded(radius_lg)
            .bg(fill)
            .shadow(resting_shadow(cx))
            .child(filters)
            .child(bar)
            .child(
                v_flex()
                    .id(child_id("rows".into()))
                    .role(Role::List)
                    .aria_label(format!("{} shown", count_words(shown.len())))
                    .gap_0p5()
                    .children(rows)
                    .when(empty, |this| {
                        this.child(
                            div()
                                .py_6()
                                .text_center()
                                .text_caption()
                                .text_color(quiet)
                                .child(if requests.is_empty() {
                                    "Nothing waiting"
                                } else {
                                    "Nothing waiting at this risk"
                                }),
                        )
                    }),
            )
            .into_any_element();

        let keys: KeyHandler = {
            let ui = ui.clone();
            let undo = self.on_undo.clone();
            let can_undo = self.last.is_some() || self.note.is_some();
            Rc::new(
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    let key = event.keystroke.key.as_str();
                    if let Some(next) = queue_step(cursor_at, shown.len(), key) {
                        if cursor_at == Some(next) {
                            return;
                        }
                        let id = shown[next].clone();
                        ui.update(cx, |ui, cx| {
                            ui.cursor = Some(id);
                            cx.notify();
                        });
                        cx.stop_propagation();
                        return;
                    }
                    match key {
                        "space" => {
                            let Some(id) = cursor_at.and_then(|at| shown.get(at)).cloned() else {
                                return;
                            };
                            ui.update(cx, |ui, cx| {
                                toggle_pick(&mut ui.picked, &id);
                                cx.notify();
                            });
                        }
                        "f" => ui.update(cx, |ui, cx| {
                            ui.filter = next_filter(ui.filter);
                            ui.cursor = None;
                            cx.notify();
                        }),
                        "r" => reject(&chosen, window, cx),
                        "u" => {
                            if let (true, Some(undo)) = (can_undo, &undo) {
                                undo(window, cx);
                            }
                        }
                        key => match GrantScope::of_key(key) {
                            Some(scope) => grant(&chosen, scope, window, cx),
                            None => return,
                        },
                    }
                    cx.stop_propagation();
                },
            )
        };

        let words = format!(
            "{} waiting, {} high risk. {}. Up and Down move, Space picks, A, S or W allow, R \
             rejects, F changes the filter",
            requests.len(),
            counts[0],
            match filter {
                Some(risk) => format!("Showing {}", risk_tone(risk).1.to_lowercase()),
                None => "Showing all risks".to_string(),
            }
        );
        (view, keys, words)
    }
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
}

impl RenderOnce for ApprovalStack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let warning = theme.warning;
        let success = Tone::Success.color(cx);
        let danger = Tone::Danger.color(cx);
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let is_focused = focus.is_focused(window);
        let ring = is_focused && window.last_input_was_keyboard();
        let ui = window.use_keyed_state(child_id("deck".into()), cx, |_, _| DeckUi::default());

        let waiting = self.requests.len();
        let total = waiting + self.decided;
        let at = ui.read(cx).at.min(waiting.saturating_sub(1));
        let context_open = ui.read(cx).context;
        let front = self.requests.get(at).cloned();

        let key_down = {
            let front = front.as_ref().map(|r| r.id.clone());
            let decide = self.on_decide.clone();
            let undo = self.on_undo.clone();
            let can_undo = self.last.is_some() || self.note.is_some();
            let scoped = self.grant_scopes;
            let on_grant = self.on_grant.clone();
            let ui = ui.clone();
            let focus = focus.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() || !focus.is_focused(window) {
                    return;
                }
                let key = event.keystroke.key.as_str();
                if matches!(key, "left" | "right") {
                    let next = match key {
                        "left" => at.saturating_sub(1),
                        _ => (at + 1).min(waiting.saturating_sub(1)),
                    };
                    if next != at {
                        ui.update(cx, |ui, cx| {
                            ui.at = next;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    return;
                }
                if scoped && let Some(scope) = GrantScope::of_key(key) {
                    if let Some(id) = &front {
                        send_grant(
                            std::slice::from_ref(id),
                            scope,
                            &on_grant,
                            &decide,
                            window,
                            cx,
                        );
                        cx.stop_propagation();
                    }
                    return;
                }
                let decision = match key {
                    "a" => StackDecision::Approve,
                    "r" => StackDecision::Reject,
                    "e" => StackDecision::Edit,
                    "u" => {
                        if let (true, Some(undo)) = (can_undo, &undo) {
                            undo(window, cx);
                            cx.stop_propagation();
                        }
                        return;
                    }
                    _ => return,
                };
                if let (Some(id), Some(decide)) = (&front, &decide) {
                    decide(id, decision, window, cx);
                    cx.stop_propagation();
                }
            }
        };

        // The overview: the goal, whether anything waits on the reviewer,
        // and the figures under it.
        let header = v_flex()
            .rounded(radius_lg)
            .border_1()
            .border_color(line)
            .bg(fill)
            .child(
                h_flex()
                    .gap_2()
                    .px_3()
                    .py_2p5()
                    .border_b_1()
                    .border_color(line)
                    .child(Icon::new(IconName::Inbox).small().text_color(quiet))
                    .child(div().flex_none().font_medium().child("Approvals"))
                    .children(self.goal.clone().map(|goal| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(quiet)
                            .child(goal)
                    }))
                    .when(self.goal.is_none(), |this| this.child(div().flex_1()))
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_1()
                            .px_1p5()
                            .rounded(corner::sm(cx))
                            .bg(if waiting > 0 {
                                warning.opacity(0.14)
                            } else {
                                success.opacity(0.12)
                            })
                            .text_caption()
                            .text_color(if waiting > 0 { warning } else { success })
                            .child(
                                div()
                                    .size(px(6.))
                                    .rounded_full_style(cx)
                                    .bg(if waiting > 0 { warning } else { success }),
                            )
                            .child(if waiting > 0 {
                                "Waiting on you"
                            } else {
                                "All caught up"
                            }),
                    ),
            )
            .child({
                let figure = |label: &'static str, value: String, first: bool| {
                    v_flex()
                        .gap_0p5()
                        .px_3()
                        .py_2()
                        .when(!first, |this| this.border_l_1().border_color(line))
                        .child(div().text_label_small().text_color(quiet).child(label))
                        .child(div().child(value))
                };
                h_flex()
                    .child(figure("WAITING ON YOU", waiting.to_string(), true))
                    .child(figure(
                        "DECIDED",
                        format!("{}/{}", self.decided, total),
                        false,
                    ))
                    .children(
                        self.run
                            .clone()
                            .map(|run| figure("RUN", run.to_string(), false).flex_1().min_w_0()),
                    )
            });

        let deck = match &front {
            Some(request) => {
                let (tone, risk_word) = risk_tone(request.risk);
                let tone_color = tone.color(cx);
                let blocking = !request.holds.is_empty();
                let button = |label: &'static str, decision: StackDecision| {
                    let decide = self.on_decide.clone();
                    let id = request.id.clone();
                    Button::new(child_id(format!("{label}-{}", request.id)))
                        .map(|this| match decision {
                            StackDecision::Approve => this.primary(),
                            StackDecision::Reject => this.outline(),
                            StackDecision::Edit => this
                                .ghost()
                                .icon(Icon::new(isonomic_ui::assets::IconName::Edit)),
                        })
                        .label(label)
                        .accessibility_label(format!("{label}: {}", request.action))
                        .on_click(move |_, window, cx| {
                            if let Some(decide) = &decide {
                                decide(&id, decision, window, cx);
                            }
                        })
                };
                let peeks = (waiting.saturating_sub(1)).min(2);
                let byline = [
                    Some(request.from.to_string()),
                    request.kind.as_ref().map(|k| k.to_string()),
                    (!request.asked.is_empty()).then(|| request.asked.to_string()),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" \u{b7} ");
                let diff = request.diff.clone().map(|(file, lines)| {
                    v_flex()
                        .gap_1p5()
                        .child(div().text_label_small().text_color(quiet).child("CHANGES"))
                        .child(
                            v_flex()
                                .rounded(radius)
                                .border_1()
                                .border_color(line)
                                .bg(chip.opacity(0.5))
                                .overflow_hidden()
                                .font_family(theme_mono(cx))
                                .text_body()
                                .line_height(px(18.))
                                .child(
                                    div()
                                        .px_2p5()
                                        .py_1p5()
                                        .text_caption()
                                        .text_color(quiet)
                                        .child(file),
                                )
                                .children(lines.into_iter().map(|line_| {
                                    let (sign, text, tint) = match line_ {
                                        DiffLine::Same(t) => (" ", t, None),
                                        DiffLine::Removed(t) => ("-", t, Some(danger)),
                                        DiffLine::Added(t) => ("+", t, Some(success)),
                                    };
                                    h_flex()
                                        .px_2p5()
                                        .gap_3()
                                        .when_some(tint, |this, tint| this.bg(tint.opacity(0.1)))
                                        .child(
                                            div()
                                                .w(px(8.))
                                                .flex_none()
                                                .text_color(tint.unwrap_or(quiet))
                                                .child(sign),
                                        )
                                        .child(
                                            div()
                                                .min_w_0()
                                                .truncate()
                                                .text_color(tint.unwrap_or(ink))
                                                .child(text),
                                        )
                                })),
                        )
                });
                let details = (!request.details.is_empty()).then(|| {
                    let ui = ui.clone();
                    let toggle = div()
                        .id(child_id(format!("context-{}", request.id)))
                        .flex()
                        .items_center()
                        .gap_1()
                        .self_start()
                        .px_1()
                        .ml(px(-4.))
                        .rounded(corner::sm(cx))
                        .cursor_pointer()
                        .press_tint(cx)
                        .key_stop(cx)
                        .role(Role::Button)
                        .aria_label(if context_open {
                            "Hide the full context"
                        } else {
                            "Show the full context"
                        })
                        .aria_expanded(context_open)
                        .text_color(quiet)
                        .on_click(move |_, _, cx| {
                            ui.update(cx, |ui, cx| {
                                ui.context = !ui.context;
                                cx.notify();
                            })
                        })
                        .child("Full context")
                        .child(
                            Icon::new(if context_open {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .xsmall(),
                        );
                    v_flex().gap_2().child(toggle).when(context_open, |this| {
                        this.child(
                            v_flex()
                                .rounded(radius)
                                .border_1()
                                .border_color(line)
                                .children(request.details.iter().enumerate().map(
                                    |(ix, (label, value))| {
                                        h_flex()
                                            .gap_3()
                                            .px_3()
                                            .py_1p5()
                                            .when(ix > 0, |this| {
                                                this.border_t_1().border_color(line)
                                            })
                                            .child(
                                                div()
                                                    .w(px(96.))
                                                    .flex_none()
                                                    .text_caption()
                                                    .text_color(quiet)
                                                    .child(label.clone()),
                                            )
                                            .child(div().flex_1().min_w_0().child(value.clone()))
                                    },
                                )),
                        )
                    })
                });
                let approve: AnyElement = if self.grant_scopes {
                    h_flex()
                        .gap_2()
                        .children(GrantScope::ALL.into_iter().map(|scope| {
                            let on_grant = self.on_grant.clone();
                            let on_decide = self.on_decide.clone();
                            let id = request.id.clone();
                            Button::new(child_id(format!("grant-{}-{}", scope.key(), id)))
                                .map(|this| match scope {
                                    GrantScope::Once => this.primary(),
                                    _ => this.outline(),
                                })
                                .label(scope.label())
                                .accessibility_label(format!(
                                    "Allow {}: {}",
                                    scope.words(),
                                    request.action
                                ))
                                .on_click(move |_, window, cx| {
                                    send_grant(
                                        std::slice::from_ref(&id),
                                        scope,
                                        &on_grant,
                                        &on_decide,
                                        window,
                                        cx,
                                    )
                                })
                        }))
                        .into_any_element()
                } else {
                    button("Approve", StackDecision::Approve).into_any_element()
                };
                div()
                    .relative()
                    .pt(px(peeks as f32 * 6.))
                    .children((0..peeks).rev().map(|n| {
                        let depth = n + 1;
                        div()
                            .absolute()
                            .left(px(depth as f32 * 10.))
                            .right(px(depth as f32 * 10.))
                            .top(px((peeks - depth) as f32 * 6.))
                            .h(px(40.))
                            .rounded(radius_lg)
                            .border_1()
                            .border_color(line)
                            .bg(fill)
                    }))
                    .child(
                        v_flex()
                            .relative()
                            .gap_3()
                            .p_4()
                            .rounded(radius_lg)
                            .border_1()
                            .border_color(line)
                            .bg(fill)
                            .shadow(lifted_shadow(cx))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(Icon::new(IconName::Bot).small().text_color(quiet))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_color(quiet)
                                            .child(byline),
                                    )
                                    .child(if blocking {
                                        h_flex()
                                            .flex_none()
                                            .gap_1()
                                            .px_1p5()
                                            .rounded(corner::sm(cx))
                                            .bg(warning.opacity(0.14))
                                            .text_caption()
                                            .text_color(warning)
                                            .child(
                                                Icon::new(isonomic_ui::assets::IconName::Locked)
                                                    .xsmall(),
                                            )
                                            .child("Blocking")
                                    } else {
                                        h_flex()
                                            .flex_none()
                                            .gap_1()
                                            .px_1p5()
                                            .rounded(corner::sm(cx))
                                            .bg(tone.tint(cx))
                                            .text_caption()
                                            .text_color(tone_color)
                                            .child(
                                                div()
                                                    .size(px(6.))
                                                    .rounded_full_style(cx)
                                                    .bg(tone_color),
                                            )
                                            .child(risk_word)
                                    }),
                            )
                            .child(
                                div()
                                    .text_base()
                                    .font_medium()
                                    .line_height(relative(1.3))
                                    .child(request.action.clone()),
                            )
                            .children(
                                request
                                    .summary
                                    .clone()
                                    .map(|s| div().text_color(quiet).child(s)),
                            )
                            .children(diff)
                            .children(details)
                            .child(
                                h_flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(button("Ask for changes", StackDecision::Edit))
                                    .child(div().flex_1())
                                    .child(button("Reject", StackDecision::Reject))
                                    .child(approve),
                            ),
                    )
                    .into_any_element()
            }
            None => v_flex()
                .items_center()
                .gap_2()
                .py_8()
                .rounded(radius_lg)
                .border_1()
                .border_dashed()
                .border_color(line)
                .child(Icon::new(IconName::CircleCheck).text_color(success))
                .child(div().font_medium().child("Nothing waiting"))
                .child(
                    div()
                        .text_caption()
                        .text_color(quiet)
                        .child(format!("{} decided", self.decided)),
                )
                .into_any_element(),
        };

        // Under the card: what it holds up, and the pager.
        let pager = (waiting > 1).then(|| {
            let page = |delta: isize, icon: IconName, label: &'static str| {
                let ui = ui.clone();
                let next = at.saturating_add_signed(delta).min(waiting - 1);
                Button::new(child_id(format!("page-{label}")))
                    .ghost()
                    .xsmall()
                    .icon(icon)
                    .accessibility_label(format!("{label} request"))
                    .disabled(next == at)
                    .on_click(move |_, _, cx| {
                        ui.update(cx, |ui, cx| {
                            ui.at = next;
                            cx.notify();
                        })
                    })
            };
            h_flex()
                .flex_none()
                .gap_1()
                .text_color(quiet)
                .child(page(-1, IconName::ChevronLeft, "Previous"))
                .child(format!("{} of {waiting}", at + 1))
                .child(page(1, IconName::ChevronRight, "Next"))
        });
        let holds = front.as_ref().filter(|r| !r.holds.is_empty()).map(|r| {
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_1p5()
                .child(
                    Icon::new(isonomic_ui::assets::IconName::Locked)
                        .xsmall()
                        .text_color(warning),
                )
                .child(div().flex_none().text_color(warning).child(format!(
                    "Holds {} step{}:",
                    r.holds.len(),
                    if r.holds.len() == 1 { "" } else { "s" }
                )))
                .child(
                    div().min_w_0().truncate().text_color(quiet).child(
                        r.holds
                            .iter()
                            .map(|s| s.to_string())
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                )
        });
        let under = (holds.is_some() || pager.is_some()).then(|| {
            h_flex()
                .gap_2()
                .px_1()
                .text_caption()
                .children(holds)
                .when(front.as_ref().is_none_or(|r| r.holds.is_empty()), |this| {
                    this.child(div().flex_1())
                })
                .children(pager)
        });

        let (deck, key_down, words): (AnyElement, KeyHandler, String) = if self.queue {
            self.queue_view(ring, window, cx)
        } else {
            (
                deck,
                Rc::new(key_down),
                match &front {
                    Some(request) => {
                        format!("{waiting} requests waiting. Showing: {}", request.action)
                    }
                    None => "No requests waiting".to_string(),
                },
            )
        };

        // The decided list, newest first, or the undo line alone.
        let undo_button = || {
            let undo = self.on_undo.clone();
            Button::new(child_id("undo".into()))
                .xsmall()
                .ghost()
                .label("Undo")
                .accessibility_label("Undo the last decision")
                .on_click(move |_, window, cx| {
                    if let Some(undo) = &undo {
                        undo(window, cx);
                    }
                })
                .into_any_element()
        };
        let can_undo = self.on_undo.is_some();
        let decided_list = (!self.history.is_empty()).then(|| {
            v_flex()
                .gap_1p5()
                .child(
                    div()
                        .px_1()
                        .text_label_small()
                        .text_color(quiet)
                        .child("DECIDED"),
                )
                .children(self.history.iter().enumerate().map(|(ix, done)| {
                    let (icon, color) = match done.decision {
                        StackDecision::Approve => (IconName::Check, success),
                        StackDecision::Reject => (IconName::Close, danger),
                        StackDecision::Edit => (IconName::Undo, quiet),
                    };
                    h_flex()
                        .gap_2()
                        .px_3()
                        .h(px(36.))
                        .rounded(radius_lg)
                        .border_1()
                        .border_color(line)
                        .bg(fill)
                        .child(Icon::new(icon).xsmall().text_color(color))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(done.action.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_caption()
                                .text_color(quiet)
                                .child(done.from.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_caption()
                                .child(decision_words(done.decision)),
                        )
                        .when(!done.when.is_empty(), |this| {
                            this.child(
                                div()
                                    .flex_none()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(format!("\u{b7} {}", done.when)),
                            )
                        })
                        .when(ix == 0 && can_undo, |this| this.child(undo_button()))
                }))
        });
        let undo_line = if self.history.is_empty() {
            self.note
                .clone()
                .map(|note| note.to_string())
                .or_else(|| {
                    self.last
                        .clone()
                        .map(|(action, decision)| format!("{}: {action}", decision_words(decision)))
                })
                .map(|words| {
                    h_flex()
                        .gap_2()
                        .px_1()
                        .text_caption()
                        .text_color(quiet)
                        .child(div().flex_1().min_w_0().truncate().child(words))
                        .child(undo_button())
                })
        } else {
            None
        };

        v_flex()
            .id(self.id.clone())
            .track_focus(&focus)
            .on_key_down({
                let focus = focus.clone();
                move |event, window, cx| {
                    if focus.is_focused(window) {
                        key_down(event, window, cx);
                    }
                }
            })
            .role(Role::Region)
            .aria_label(words)
            .w_full()
            .max_w(px(580.))
            .gap_4()
            .p_1()
            .rounded(radius_lg)
            .text_body_large()
            .text_color(ink)
            .when(ring, |this| this.focus_ring_style(window, cx))
            .child(header)
            .child(deck)
            .children(under)
            .children(undo_line)
            .children(decided_list)
            .refine_style(&self.style)
    }
}

/// The theme's monospace family, for the diff.
fn theme_mono(cx: &App) -> SharedString {
    cx.theme().mono_font_family.clone()
}
