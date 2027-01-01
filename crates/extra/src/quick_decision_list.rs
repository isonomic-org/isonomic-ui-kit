// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Quick decision list: open questions that each take one of two answers.
//!
//! The heading counts what is still waiting. Picking an answer confirms it for
//! a moment, then the row leaves and the next folded decision opens.

use std::{rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::Button as Pressable;
use isonomic_ui::base::{Easing, MotionReveal, Presence, transition};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, StyledExt as _, ThemeStyled as _,
    button::{Button, ButtonVariants as _},
    h_flex, look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Task, Window, div, prelude::FluentBuilder as _, px,
};

use crate::common::{
    Unanswered, ease, ease_out, inset_shell, over, panel, pending_line, readable, unanswered_note,
};

/// How long the confirmation stays before the row leaves.
const CONFIRM: Duration = Duration::from_millis(1100);
/// How quickly the confirmation shows, in milliseconds: almost at once, so
/// it reads as the answer to the press and is on screen for nearly all of
/// [`CONFIRM`].
const CONFIRM_IN: u64 = 120;

/// Which of the two answers was picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DecisionAnswer {
    /// The main answer, shown as the filled button.
    Primary,
    /// The other answer, shown as the outlined button.
    Secondary,
}

/// One question with two answers.
#[derive(Debug, Clone)]
pub struct QuickDecision {
    id: SharedString,
    title: SharedString,
    detail: Option<SharedString>,
    primary: SharedString,
    secondary: SharedString,
    collapsed: bool,
    answered: Option<DecisionAnswer>,
}

impl QuickDecision {
    /// Create a decision answered with "Yes" or "No" unless [`Self::answers`] says otherwise.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
            primary: "Yes".into(),
            secondary: "No".into(),
            collapsed: false,
            answered: None,
        }
    }

    /// Short context under the title.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Name the two answers, the main one first.
    pub fn answers(
        mut self,
        primary: impl Into<SharedString>,
        secondary: impl Into<SharedString>,
    ) -> Self {
        self.primary = primary.into();
        self.secondary = secondary.into();
        self
    }

    /// Start folded to one quiet line that opens when pressed.
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// Draw the decision frozen with this answer: read-only, the answer
    /// marked, and kept in the list rather than leaving. This is how an
    /// answered decision is drawn again from history.
    pub fn answered(mut self, answer: Option<DecisionAnswer>) -> Self {
        self.answered = answer;
        self
    }

    fn answer_label(&self, answer: DecisionAnswer) -> SharedString {
        match answer {
            DecisionAnswer::Primary => self.primary.clone(),
            DecisionAnswer::Secondary => self.secondary.clone(),
        }
    }
}

type DecideHandler = Rc<dyn Fn(&SharedString, DecisionAnswer, &mut Window, &mut App)>;
type SkipHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// A card of open decisions.
#[derive(IntoElement)]
pub struct QuickDecisionList {
    id: ElementId,
    style: StyleRefinement,
    decisions: Vec<QuickDecision>,
    on_decide: Option<DecideHandler>,
    on_skip: Option<SkipHandler>,
    unanswered: Option<Unanswered>,
    writing: bool,
}

impl QuickDecisionList {
    /// Create an empty list.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            decisions: Vec::new(),
            on_decide: None,
            on_skip: None,
            unanswered: None,
            writing: false,
        }
    }

    /// Add one decision.
    pub fn decision(mut self, decision: QuickDecision) -> Self {
        self.decisions.push(decision);
        self
    }

    /// Add several decisions.
    pub fn decisions(mut self, decisions: impl IntoIterator<Item = QuickDecision>) -> Self {
        self.decisions.extend(decisions);
        self
    }

    /// Run when an answer is picked, with the decision's id and the answer.
    pub fn on_decide(
        mut self,
        handler: impl Fn(&SharedString, DecisionAnswer, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decide = Some(Rc::new(handler));
        self
    }
}

impl QuickDecisionList {
    /// Offer Skip beside each decision's answers, and run `handler` with the
    /// decision's id when it is pressed, or when Escape is pressed while the
    /// keyboard is on one of the decision's answers. A skipped decision says
    /// so for a moment, then leaves like an answered one.
    pub fn on_skip(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_skip = Some(Rc::new(handler));
        self
    }

    /// Show that the person moved on without answering, as when they sent a
    /// new message instead: every decision still waiting says it was not
    /// answered and takes no input.
    pub fn moved_on(mut self, moved_on: bool) -> Self {
        self.unanswered = moved_on.then_some(Unanswered::MovedOn);
        self
    }

    /// Draw the list while its input is still arriving: every title and
    /// detail not known yet (empty) is a bar of its line's height, so the
    /// list already has its final size, and nothing can be answered or
    /// skipped until it is written.
    pub fn writing(mut self, writing: bool) -> Self {
        self.writing = writing;
        self
    }

    /// Show why the decisions still waiting take no answer any more: moved
    /// on from, expired or withdrawn. Each says so and takes no input; the
    /// ones already answered keep their answers.
    pub fn unanswered(mut self, unanswered: Option<Unanswered>) -> Self {
        self.unanswered = unanswered;
        self
    }
}

impl Styled for QuickDecisionList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Where one decision stands.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    open: bool,
    /// The label of the answer picked, shown as the confirmation.
    answered: Option<SharedString>,
    /// The decision was skipped rather than answered.
    skipped: bool,
    /// The confirmation is over and the row has left.
    gone: bool,
}

#[derive(Default)]
struct ListState {
    rows: Vec<(SharedString, Row)>,
    /// Timers that end confirmations. Dropped with the list, which cancels them.
    timers: Vec<Task<()>>,
    /// What the list last announced, such as "Answered: Refund". It stays
    /// after the row leaves, until the next answer or skip replaces it.
    announced: Option<SharedString>,
}

impl ListState {
    /// Make sure every decision has a row, keeping the ones already known.
    fn sync(&mut self, decisions: &[QuickDecision]) {
        for decision in decisions {
            // A decision answered from outside is frozen: open, marked, kept.
            if let Some(answer) = decision.answered {
                let row = Row {
                    open: true,
                    answered: Some(decision.answer_label(answer)),
                    skipped: false,
                    gone: false,
                };
                match self.row(&decision.id) {
                    Some(known) => *known = row,
                    None => self.rows.push((decision.id.clone(), row)),
                }
                continue;
            }
            if !self.rows.iter().any(|(id, _)| id == &decision.id) {
                let row = Row {
                    open: !decision.collapsed,
                    answered: None,
                    skipped: false,
                    gone: false,
                };
                self.rows.push((decision.id.clone(), row));
            }
        }
    }

    fn row(&mut self, id: &SharedString) -> Option<&mut Row> {
        self.rows
            .iter_mut()
            .find(|(row_id, _)| row_id == id)
            .map(|(_, row)| row)
    }

    /// The confirmation is over: the row leaves and the next folded one opens.
    fn finish(&mut self, id: &SharedString) {
        if let Some(row) = self.row(id) {
            row.gone = true;
        }
        if let Some((_, next)) = self
            .rows
            .iter_mut()
            .find(|(_, row)| !row.open && row.answered.is_none())
        {
            next.open = true;
        }
    }

    fn waiting(&self) -> usize {
        self.rows
            .iter()
            .filter(|(_, row)| row.answered.is_none())
            .count()
    }
}

/// The heading for a number of waiting decisions.
fn heading(waiting: usize) -> SharedString {
    match waiting {
        0 => "All caught up".into(),
        1 => "1 needs your input".into(),
        n => format!("{n} need your input").into(),
    }
}

/// What the list says once nothing is waiting.
const EMPTY: &str = "Nothing waiting on you \u{2013} new decisions show up here.";

impl RenderOnce for QuickDecisionList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let highlight = theme.primary_foreground.opacity(0.18);
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let line = look::ink::hairline(cx);
        let warning = theme.warning;
        let success = readable(theme.success, theme.background, cx);

        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| ListState::default());
        let (rows, waiting, announced) = state.update(cx, |state, _| {
            state.sync(&self.decisions);
            (state.rows.clone(), state.waiting(), state.announced.clone())
        });
        let on_decide = self.on_decide;
        let unanswered = self.unanswered;
        let writing = self.writing;
        let on_skip = self
            .on_skip
            .clone()
            .filter(|_| unanswered.is_none() && !writing);
        let moved_on = unanswered.is_some();
        // Every decision carries its answer: the list is history.
        let frozen =
            !self.decisions.is_empty() && self.decisions.iter().all(|d| d.answered.is_some());
        // Marks a decision skipped, lets it say so for a moment, then
        // lets it leave, as an answer does.
        let focus = window
            .use_keyed_state((self.id.clone(), "list-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        let skip_row = {
            let state = state.clone();
            let on_skip = on_skip.clone();
            let focus = focus.clone();
            Rc::new(
                move |id: &SharedString, window: &mut Window, cx: &mut App| {
                    let skipped = state.update(cx, |state, cx| {
                        let Some(row) = state.row(id) else {
                            return false;
                        };
                        if row.answered.is_some() {
                            return false;
                        }
                        row.answered = Some("Skipped".into());
                        row.skipped = true;
                        state.announced = Some("Skipped".into());
                        let id = id.clone();
                        let timer = cx.spawn(async move |this, cx| {
                            cx.background_executor().timer(CONFIRM).await;
                            _ = this.update(cx, |state, cx| {
                                state.finish(&id);
                                cx.notify();
                            });
                        });
                        state.timers.push(timer);
                        cx.notify();
                        true
                    });
                    if !skipped {
                        return;
                    }
                    // The row's buttons go; the keyboard stays on the list.
                    focus.focus(window, cx);
                    if let Some(on_skip) = &on_skip {
                        on_skip(id, window, cx);
                    }
                },
            )
        };
        let list_id = self.id.clone();
        let part = |name: String| ElementId::NamedChild(list_id.clone().into(), name.into());

        let mut items: Vec<AnyElement> = Vec::new();
        for decision in self.decisions {
            let Some(row) = rows
                .iter()
                .find(|(id, _)| id == &decision.id)
                .map(|(_, row)| row.clone())
            else {
                continue;
            };
            let id = decision.id.clone();
            let row_id = ElementId::NamedChild(list_id.clone().into(), id.clone());

            // A row that has left folds away before it is dropped.
            let stays = transition(
                part(format!("{id}-stays")),
                if row.gone { 0.0_f32 } else { 1. },
                over(460, ease_out()),
                window,
                cx,
            );
            let visible = transition(
                part(format!("{id}-visible")),
                if row.gone { 0.0_f32 } else { 1. },
                over(300, ease()),
                window,
                cx,
            );
            if row.gone && stays == 0. {
                continue;
            }
            let opened = transition(
                part(format!("{id}-opened")),
                if row.open { 1.0_f32 } else { 0. },
                over(420, ease_out()),
                window,
                cx,
            );
            let first = items.is_empty();

            let title: AnyElement = if row.open || writing {
                div()
                    .text_body_large()
                    .font_medium()
                    .child(pending_line(decision.title.clone(), writing, 0.6))
                    .into_any_element()
            } else {
                // Folded: one quiet line that opens the decision.
                let focus_handle = window
                    .use_keyed_state((row_id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
                    .read(cx)
                    .clone();
                let is_focused = focus_handle.is_focused(window);
                let state = state.clone();
                let id = id.clone();
                Pressable::new(row_id.clone())
                    .accessibility_label(decision.title.clone())
                    .aria_expanded(false)
                    .track_focus(&focus_handle)
                    .on_click(move |_, _, cx| {
                        state.update(cx, |state, cx| {
                            if let Some(row) = state.row(&id).filter(|_| !moved_on) {
                                row.open = true;
                            }
                            cx.notify();
                        })
                    })
                    .justify_start()
                    .w_full()
                    .text_sheet_title()
                    .font_normal()
                    .text_color(quiet)
                    .hover(|style| style.text_color(ink))
                    .when(is_focused, |this| this.focus_ring_style(window, cx))
                    .child(div().min_w_0().truncate().child(decision.title.clone()))
                    .into_any_element()
            };

            let body = (row.open || opened > 0.).then(|| {
                let actions = match row.answered.clone() {
                    Some(_) if row.skipped => {
                        let entered = Presence::new(part(format!("{id}-answered")), true)
                            .transition(over(CONFIRM_IN, Easing::Linear))
                            .sample(window, cx)
                            .progress;
                        unanswered_note(Unanswered::Skipped, cx)
                            .h(px(32.))
                            .opacity(entered)
                            .into_any_element()
                    }
                    None if moved_on => {
                        unanswered_note(unanswered.unwrap_or(Unanswered::MovedOn), cx)
                            .h(px(32.))
                            .into_any_element()
                    }
                    Some(answer) => {
                        let entered = if decision.answered.is_some() {
                            1.
                        } else {
                            Presence::new(part(format!("{id}-answered")), true)
                                .transition(over(CONFIRM_IN, Easing::Linear))
                                .sample(window, cx)
                                .progress
                        };
                        // The list's status line announces the answer; the
                        // row shows it.
                        h_flex()
                            .h(px(32.))
                            .gap_1p5()
                            .opacity(entered)
                            .text_color(success)
                            .child(Icon::new(AssetIcon::CheckmarkFilled).size(px(16.)))
                            .child(answer)
                            .into_any_element()
                    }
                    None => {
                        let pick = |answer: DecisionAnswer, label: SharedString| {
                            let state = state.clone();
                            let on_decide = on_decide.clone();
                            let id = id.clone();
                            move |_: &isonomic_ui::ClickEvent, window: &mut Window, cx: &mut App| {
                                state.update(cx, |state, cx| {
                                    if let Some(row) = state.row(&id) {
                                        row.answered = Some(label.clone());
                                    }
                                    state.announced = Some(format!("Answered: {label}").into());
                                    let id = id.clone();
                                    let timer = cx.spawn(async move |this, cx| {
                                        cx.background_executor().timer(CONFIRM).await;
                                        _ = this.update(cx, |state, cx| {
                                            state.finish(&id);
                                            cx.notify();
                                        });
                                    });
                                    state.timers.push(timer);
                                    cx.notify();
                                });
                                if let Some(on_decide) = &on_decide {
                                    on_decide(&id, answer, window, cx);
                                }
                            }
                        };
                        // Each button is named with its decision, so that
                        // one row's "Yes" is not mistaken for another's.
                        let title = decision.title.clone();
                        let name = move |label: &str| -> SharedString {
                            if title.is_empty() {
                                label.to_string().into()
                            } else {
                                format!("{label}: {title}").into()
                            }
                        };
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new((row_id.clone(), "primary"))
                                    .primary()
                                    .border_t_1()
                                    .border_color(highlight)
                                    .h(px(32.))
                                    .min_w_0()
                                    .max_w_full()
                                    .truncate_label(true)
                                    .text_label()
                                    .label(decision.primary.clone())
                                    .accessibility_label(name(&decision.primary))
                                    .disabled(writing)
                                    .when(!writing, |this| {
                                        this.on_click(pick(
                                            DecisionAnswer::Primary,
                                            decision.primary,
                                        ))
                                    }),
                            )
                            .child(
                                Button::new((row_id.clone(), "secondary"))
                                    .outline()
                                    .h(px(32.))
                                    .min_w_0()
                                    .max_w_full()
                                    .truncate_label(true)
                                    .text_label()
                                    .label(decision.secondary.clone())
                                    .accessibility_label(name(&decision.secondary))
                                    .disabled(writing)
                                    .when(!writing, |this| {
                                        this.on_click(pick(
                                            DecisionAnswer::Secondary,
                                            decision.secondary,
                                        ))
                                    }),
                            )
                            .when(on_skip.is_some(), |this| {
                                let skip_row = skip_row.clone();
                                let id = id.clone();
                                let skip_name = name("Skip");
                                this.child(
                                    Button::new((row_id.clone(), "skip"))
                                        .ghost()
                                        .h(px(32.))
                                        .text_label()
                                        .label("Skip")
                                        .accessibility_label(skip_name)
                                        .on_click(move |_, window, cx| skip_row(&id, window, cx)),
                                )
                            })
                            .into_any_element()
                    }
                };
                MotionReveal::new(
                    part(format!("{id}-body")),
                    opened,
                    v_flex()
                        .w_full()
                        .opacity(opened)
                        .when_some(decision.detail, |this, detail| {
                            this.child(
                                div()
                                    .pt_1()
                                    .text_color(quiet)
                                    .child(pending_line(detail, writing, 0.8)),
                            )
                        })
                        .child(div().pt_4().child(actions))
                        .into_any_element(),
                )
            });

            let escape_row = (on_skip.is_some() && row.open && row.answered.is_none()).then(|| {
                let skip_row = skip_row.clone();
                let id = id.clone();
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    if event.keystroke.key == "escape" {
                        skip_row(&id, window, cx);
                        cx.stop_propagation();
                    }
                }
            });
            let content = v_flex()
                .when_some(escape_row, |this, escape| this.on_key_down(escape))
                .w_full()
                .px_5()
                .py_4()
                .when(!first, |this| this.border_t_1().border_color(line))
                .opacity(visible)
                .child(title)
                .children(body);
            // Only a row on its way out needs measuring; the rest lay out as is.
            items.push(if row.gone {
                MotionReveal::new(part(format!("{id}-row")), stays, content.into_any_element())
                    .into_any_element()
            } else {
                content.into_any_element()
            });
        }
        let is_empty = items.is_empty();

        let caught_up = transition(
            part("caught-up".into()),
            if waiting == 0 { 1.0_f32 } else { 0. },
            over(300, ease()),
            window,
            cx,
        );
        let head_color = if moved_on && waiting > 0 {
            quiet
        } else {
            readable(
                look::mix(warning, success, caught_up),
                look::ink::tray(cx),
                cx,
            )
        };
        let empty = Presence::new(part("empty".into()), is_empty)
            .transition(over(420, ease()).delay(Duration::from_millis(300)))
            .sample(window, cx);

        inset_shell(cx)
            .min_w_0()
            .relative()
            .overflow_hidden()
            .id(self.id)
            .track_focus(&focus)
            .max_w(px(440.))
            .text_color(ink)
            .text_body_large()
            .child(
                h_flex()
                    .gap_2p5()
                    .h(px(44.))
                    .text_label()
                    .text_body_large()
                    .px_4()
                    .text_color(head_color)
                    .child(
                        Icon::new(if waiting > 0 {
                            AssetIcon::WarningAltFilled
                        } else {
                            AssetIcon::CheckmarkFilled
                        })
                        .size(px(16.))
                        .text_color(head_color),
                    )
                    .child(match unanswered {
                        Some(why) if waiting > 0 => SharedString::from(why.label()),
                        _ if frozen => SharedString::from("Answered"),
                        _ => heading(waiting),
                    }),
            )
            .child(panel(cx).min_w_0().overflow_hidden().children(items).when(
                is_empty && empty.should_render(),
                |this| {
                    this.child(
                        div()
                            .px_4()
                            .py_3()
                            .opacity(empty.progress)
                            .text_color(quiet)
                            .child(EMPTY),
                    )
                },
            ))
            // The status line: it announces the last answer as soon as it is
            // picked, and keeps saying it after the row has left.
            .when_some(announced, |this, announced| {
                this.child(
                    div()
                        .id(part("announced".into()))
                        .role(Role::Status)
                        .aria_label(announced)
                        .absolute()
                        .top_0()
                        .left_0()
                        .size(px(1.))
                        .overflow_hidden(),
                )
            })
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(decisions: &[QuickDecision]) -> ListState {
        let mut state = ListState::default();
        state.sync(decisions);
        state
    }

    #[test]
    fn a_decision_answered_from_outside_is_frozen_and_kept() {
        let decisions = [
            QuickDecision::new("a", "Ship it?")
                .answers("Ship", "Hold")
                .answered(Some(DecisionAnswer::Secondary))
                .collapsed(true),
            QuickDecision::new("b", "Tell the team?"),
        ];
        let mut state = state(&decisions);
        let row = state.row(&"a".into()).unwrap().clone();
        assert!(row.open && !row.gone && !row.skipped);
        assert_eq!(row.answered.as_deref(), Some("Hold"));
        assert_eq!(state.waiting(), 1);
        // Drawing again keeps it as it was, even after a finish.
        state.finish(&"a".into());
        state.sync(&decisions);
        let row = state.row(&"a".into()).unwrap();
        assert!(!row.gone);
        assert_eq!(row.answered.as_deref(), Some("Hold"));
    }

    #[test]
    fn headings_count_what_is_waiting() {
        assert_eq!(heading(0).as_ref(), "All caught up");
        assert_eq!(heading(1).as_ref(), "1 needs your input");
        assert_eq!(heading(12).as_ref(), "12 need your input");
    }

    #[test]
    fn an_answered_decision_stops_waiting_before_it_leaves() {
        let mut state = state(&[QuickDecision::new("a", "A"), QuickDecision::new("b", "B")]);
        state.row(&"a".into()).unwrap().answered = Some("Yes".into());
        assert_eq!(state.waiting(), 1);
        assert!(!state.rows[0].1.gone);
    }

    #[test]
    fn finishing_opens_the_next_folded_decision() {
        let mut state = state(&[
            QuickDecision::new("a", "A"),
            QuickDecision::new("b", "B").collapsed(true),
            QuickDecision::new("c", "C").collapsed(true),
        ]);
        state.row(&"a".into()).unwrap().answered = Some("Yes".into());
        state.finish(&"a".into());
        assert!(state.rows[0].1.gone);
        assert!(state.rows[1].1.open);
        assert!(!state.rows[2].1.open);
    }

    #[test]
    fn syncing_again_keeps_what_was_answered() {
        let decisions = [QuickDecision::new("a", "A")];
        let mut state = state(&decisions);
        state.row(&"a".into()).unwrap().answered = Some("No".into());
        state.sync(&decisions);
        assert_eq!(state.rows.len(), 1);
        assert_eq!(state.waiting(), 0);
    }
}
