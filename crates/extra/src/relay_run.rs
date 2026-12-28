// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relay run: one run passed from agent to agent, on a single card.
//!
//! The agents stand in a lane joined by thin segments that fill as the
//! baton passes. Agents that are done read in full ink, the one holding the
//! baton wears the accent, and the ones still to come rest dimmed until
//! pointed at. Under the lane, a log lists what happened with the time of
//! each step, and a footer says what the current agent is doing, with a
//! button to pause or resume the run.
//!
//! The [`handoff_relay`](crate::handoff_relay) board is the place to move
//! work between agents; this card only follows a run.

use std::rc::Rc;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, button::Button, h_flex, look,
    v_flex,
};
use isonomic_ui::{
    App, BoxShadow, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, div, point, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{pixel_mark, resting_shadow};

/// Width of the card.
const WIDTH: f32 = 400.;
/// Size of an agent's tile in the lane.
const TILE: f32 = 38.;
/// Height of one log row.
const ROW_H: f32 = 32.;
/// Height of the footer.
const FOOT_H: f32 = 44.;
/// Space between a tile and the segments either side of it.
const TILE_GAP: f32 = 6.;

/// One agent in the lane.
#[derive(Debug, Clone)]
pub struct RelayAgent {
    name: SharedString,
    role: Option<SharedString>,
}

impl RelayAgent {
    /// Create an agent by name.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            role: None,
        }
    }

    /// Say what the agent is for, written under its name.
    pub fn role(mut self, role: impl Into<SharedString>) -> Self {
        self.role = Some(role.into());
        self
    }
}

/// One step of the run, as a row of the log.
#[derive(Debug, Clone)]
pub struct RelayEvent {
    icon: IconName,
    text: SharedString,
    note: Option<SharedString>,
    time: SharedString,
}

impl RelayEvent {
    /// Create a step from its icon, what happened and when, already
    /// formatted ("0:42", "09:14").
    pub fn new(
        icon: IconName,
        text: impl Into<SharedString>,
        time: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon,
            text: text.into(),
            note: None,
            time: time.into(),
        }
    }

    /// Add a quieter note after the text.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }
}

/// Where an agent stands against the baton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayStage {
    /// Its part is done.
    Done,
    /// It holds the baton.
    Current,
    /// Its turn has not come yet.
    Upcoming,
}

/// Where the agent at `ix` stands when the agent at `current` holds the
/// baton. With no current agent every agent is done.
pub fn stage(ix: usize, current: Option<usize>) -> RelayStage {
    match current {
        None => RelayStage::Done,
        Some(at) if ix < at => RelayStage::Done,
        Some(at) if ix == at => RelayStage::Current,
        Some(_) => RelayStage::Upcoming,
    }
}

/// How full the half segments either side of the agent at `ix` are, as
/// (left, right). The segment after the current agent fills with
/// `progress`, its first half before its second.
pub fn segment_fill(ix: usize, current: Option<usize>, progress: f32) -> (f32, f32) {
    let progress = progress.clamp(0., 1.);
    let segment = |seg: usize| -> f32 {
        match current {
            None => 1.,
            Some(at) if seg < at => 1.,
            Some(at) if seg == at => progress,
            Some(_) => 0.,
        }
    };
    // The segment before this agent is number ix - 1, its second half.
    let left = if ix == 0 {
        0.
    } else {
        (segment(ix - 1) * 2. - 1.).clamp(0., 1.)
    };
    let right = (segment(ix) * 2.).clamp(0., 1.);
    (left, right)
}

type PauseHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// A run passed from agent to agent: a lane, a log and what is happening now.
#[derive(IntoElement)]
pub struct RelayRun {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    task: Option<SharedString>,
    elapsed: Option<SharedString>,
    cost: Option<SharedString>,
    agents: Vec<RelayAgent>,
    current: Option<usize>,
    progress: f32,
    events: Vec<RelayEvent>,
    doing: Option<SharedString>,
    paused: bool,
    on_pause: Option<PauseHandler>,
}

impl RelayRun {
    /// Create a run with a title.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: title.into(),
            task: None,
            elapsed: None,
            cost: None,
            agents: Vec::new(),
            current: None,
            progress: 0.,
            events: Vec::new(),
            doing: None,
            paused: false,
            on_pause: None,
        }
    }

    /// Say what the run is working on, under the title.
    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }

    /// Set how long the run has taken, already formatted.
    pub fn elapsed(mut self, elapsed: impl Into<SharedString>) -> Self {
        self.elapsed = Some(elapsed.into());
        self
    }

    /// Set what the run has cost, already formatted.
    pub fn cost(mut self, cost: impl Into<SharedString>) -> Self {
        self.cost = Some(cost.into());
        self
    }

    /// Add an agent after the ones already added.
    pub fn agent(mut self, agent: RelayAgent) -> Self {
        self.agents.push(agent);
        self
    }

    /// Say which agent holds the baton, by position. Without one the run is
    /// finished and every agent reads as done.
    pub fn current(mut self, current: usize) -> Self {
        self.current = Some(current);
        self
    }

    /// How far the baton is towards the next agent, from 0 to 1.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = progress;
        self
    }

    /// Add a step to the log, after the ones already added.
    pub fn event(mut self, event: RelayEvent) -> Self {
        self.events.push(event);
        self
    }

    /// Say what the current agent is doing, in the footer.
    pub fn doing(mut self, doing: impl Into<SharedString>) -> Self {
        self.doing = Some(doing.into());
        self
    }

    /// Show the run as paused: the footer button offers to resume.
    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }

    /// Show a Pause button that calls this with the state the run should
    /// take: true to pause, false to resume.
    pub fn on_pause(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_pause = Some(Rc::new(handler));
        self
    }
}

impl Styled for RelayRun {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for RelayRun {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let corner_hair = corner::hair(cx);
        let corner_lg = corner::lg(cx);
        let corner_xl = corner::xl(cx);
        let corner_md = corner::md(cx);
        let theme = cx.theme();
        let ink = theme.foreground;
        let card = theme.background;
        let accent = theme.info;
        let radius_lg = theme.radius_lg;
        let strong = look::ink::strong(cx);
        let body = ink.opacity(0.61);
        let subtle = ink.opacity(0.45);
        let hairline = look::ink::hairline(cx);
        let well = look::ink::wash_strong(cx);
        let rail = ink.opacity(0.10);
        let baton = accent.opacity(0.5);
        let resting = resting_shadow(cx);
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        let head = v_flex()
            .debug_selector(|| "relay-run-head".into())
            .gap(px(2.))
            .pt(px(14.))
            .px_4()
            .child(
                div()
                    .text_label()
                    .line_height(px(16.))
                    .text_color(strong)
                    .child(self.title.clone()),
            )
            .child(
                h_flex()
                    .gap_2()
                    .text_caption()
                    .line_height(px(15.))
                    .text_color(subtle)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .children(self.task.clone()),
                    )
                    .children(
                        self.elapsed
                            .clone()
                            .map(|time| div().flex_none().child(time)),
                    )
                    .children(self.cost.clone().map(|cost| div().flex_none().child(cost))),
            );

        let count = self.agents.len();
        let half = |fill: f32, visible: bool| {
            div().flex_1().h(px(1.5)).when(visible, |this| {
                this.rounded(corner_hair).bg(rail).child(
                    div()
                        .h_full()
                        .w(relative(fill))
                        .rounded(corner_hair)
                        .bg(baton),
                )
            })
        };
        let lane = h_flex()
            .debug_selector(|| "relay-run-lane".into())
            .items_start()
            .pt(px(30.))
            .pb(px(26.))
            .px_2()
            .children(self.agents.iter().enumerate().map(|(ix, agent)| {
                let stage = stage(ix, self.current);
                let (left, right) = segment_fill(ix, self.current, self.progress);
                let focus = window
                    .use_keyed_state(part(format!("agent-{ix}")), cx, |_, cx| {
                        cx.focus_handle().tab_stop(true)
                    })
                    .read(cx)
                    .clone();
                let mark_color = match stage {
                    RelayStage::Current => accent,
                    _ => ink.opacity(0.7),
                };
                let words = match stage {
                    RelayStage::Done => "done",
                    RelayStage::Current => "working",
                    RelayStage::Upcoming => "up next",
                };
                v_flex()
                    .id(part(format!("lane-{ix}")))
                    .debug_selector(move || format!("relay-run-agent-{ix}"))
                    .track_focus(&focus)
                    .role(Role::Group)
                    .aria_label(format!("{}, {words}", agent.name))
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .when(stage == RelayStage::Upcoming, |this| {
                        this.opacity(0.45).hover(|this| this.opacity(1.))
                    })
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(TILE_GAP))
                            .child(half(left, ix > 0))
                            .child(
                                div()
                                    .debug_selector(move || format!("relay-run-tile-{ix}"))
                                    .flex()
                                    .flex_none()
                                    .items_center()
                                    .justify_center()
                                    .size(px(TILE))
                                    .rounded(corner_lg)
                                    .bg(card)
                                    .border(px(0.5))
                                    .border_color(hairline)
                                    .shadow(resting.clone())
                                    .child(pixel_mark(
                                        part(format!("mark-{ix}")),
                                        &agent.name,
                                        mark_color,
                                        stage == RelayStage::Current && !self.paused,
                                        false,
                                        4.,
                                    )),
                            )
                            .child(half(right, ix + 1 < count)),
                    )
                    .child(
                        v_flex()
                            .w_full()
                            .items_center()
                            .text_caption()
                            .line_height(px(15.))
                            .child(
                                div()
                                    .max_w_full()
                                    .truncate()
                                    .text_color(strong)
                                    .child(agent.name.clone()),
                            )
                            .children(agent.role.clone().map(|role| {
                                div().max_w_full().truncate().text_color(subtle).child(role)
                            })),
                    )
                    .focus_visible(|this| {
                        this.rounded(corner_xl).shadow(vec![BoxShadow {
                            color: accent.opacity(0.7),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(0.),
                            spread_radius: px(2.),
                            inset: false,
                        }])
                    })
            }));

        let log = v_flex()
            .debug_selector(|| "relay-run-log".into())
            .px_4()
            .pb_2()
            .children(self.events.iter().enumerate().map(|(ix, event)| {
                h_flex()
                    .debug_selector(move || format!("relay-run-row-{ix}"))
                    .h(px(ROW_H))
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(20.))
                            .rounded(corner_md)
                            .bg(well)
                            .text_color(look::ink::icon(cx))
                            .child(Icon::new(event.icon.clone()).size(px(12.))),
                    )
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1p5()
                            .text_size(px(13.))
                            .line_height(px(16.))
                            .child(
                                div()
                                    .flex_none()
                                    .max_w_full()
                                    .truncate()
                                    .text_color(body)
                                    .child(event.text.clone()),
                            )
                            .children(event.note.clone().map(|note| {
                                div().min_w_0().truncate().text_color(subtle).child(note)
                            })),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_caption()
                            .line_height(px(15.))
                            .text_color(subtle)
                            .child(event.time.clone()),
                    )
            }));

        let holder = self
            .current
            .and_then(|ix| self.agents.get(ix).map(|agent| (ix, agent)));
        let pause = self.on_pause.clone().map(|handler| {
            let paused = self.paused;
            Button::new(part("pause".into()))
                .outline()
                .small()
                .h(px(28.))
                .icon(if paused {
                    IconName::Play
                } else {
                    IconName::Pause
                })
                .label(if paused { "Resume" } else { "Pause" })
                .on_click(move |_, window, cx| handler(!paused, window, cx))
        });
        let foot = h_flex()
            .debug_selector(|| "relay-run-foot".into())
            .h(px(FOOT_H))
            .gap_2()
            .px_4()
            .border_t(px(0.5))
            .border_color(hairline)
            .children(holder.map(|(ix, agent)| {
                pixel_mark(
                    part(format!("foot-mark-{ix}")),
                    &agent.name,
                    accent,
                    false,
                    true,
                    2.,
                )
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .line_height(px(16.))
                    .text_color(body)
                    .child(match (holder, self.doing.clone()) {
                        (Some((_, agent)), Some(doing)) => format!("{} \u{b7} {doing}", agent.name),
                        (Some((_, agent)), None) => agent.name.to_string(),
                        (None, Some(doing)) => doing.to_string(),
                        (None, None) => "Finished".to_string(),
                    }),
            )
            .children(pause);

        v_flex()
            .id(self.id.clone())
            .role(Role::Group)
            .aria_label(self.title.clone())
            .w_full()
            .max_w(px(WIDTH))
            .rounded(radius_lg + px(2.))
            .bg(card)
            .shadow(resting)
            .text_color(ink)
            .child(head)
            .child(lane)
            .when(!self.events.is_empty(), |this| this.child(log))
            .child(foot)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agents_before_the_baton_are_done_and_after_it_upcoming() {
        assert_eq!(stage(0, Some(1)), RelayStage::Done);
        assert_eq!(stage(1, Some(1)), RelayStage::Current);
        assert_eq!(stage(2, Some(1)), RelayStage::Upcoming);
        assert_eq!(stage(2, None), RelayStage::Done);
    }

    #[test]
    fn segments_fill_up_to_the_baton_then_with_its_progress() {
        // Agent 1 holds the baton, halfway to agent 2.
        assert_eq!(segment_fill(0, Some(1), 0.5), (0., 1.));
        assert_eq!(segment_fill(1, Some(1), 0.5), (1., 1.));
        assert_eq!(segment_fill(2, Some(1), 0.5), (0., 0.));
        // Three quarters of the way: the second half is half full.
        assert_eq!(segment_fill(2, Some(1), 0.75), (0.5, 0.));
        // A finished run fills every segment.
        assert_eq!(segment_fill(1, None, 0.), (1., 1.));
    }
}
