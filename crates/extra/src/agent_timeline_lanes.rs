// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent timeline lanes: one lane per assistant, with its tasks as blocks, the handoffs between lanes and the decisions taken.
//!
//! Time runs left to right with ticks counted back from now ("−10m"). Each
//! assistant's tasks are blocks along its lane with the apps they used as
//! icons, coloured by how they ended; a task waiting on someone ends in a
//! "Needs you" chip. A handoff is a dashed line from one lane down or up to
//! another at the moment work changed hands, and a decision is a small
//! diamond just under the bar of the lane that took it. A line marks now. Selecting a block or a
//! decision names it in the timeline's description.

use std::{cell::Cell, rc::Rc};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, h_flex, look, v_flex,
};
use isonomic_ui::{
    App, Div, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Window, canvas, div, linear_color_stop, linear_gradient, prelude::FluentBuilder as _,
    px, relative,
};

use crate::common::{
    KeyStopExt as _, Tone, pixel_mark, resting_shadow, round_corners, stretch, wire_stroke,
};

/// One task on a lane.
#[derive(Debug, Clone, PartialEq)]
pub struct LaneTask {
    /// Identifies it.
    pub id: SharedString,
    /// The lane's id.
    pub lane: SharedString,
    /// When it started, in seconds.
    pub start: u32,
    /// When it ended, or `None` while running.
    pub end: Option<u32>,
    /// What it was.
    pub label: SharedString,
    /// How it went.
    pub tone: Tone,
    /// What it worked on, as an icon before its label.
    pub icon: Option<CatalogIcon>,
    /// The apps it used, as icons before its label.
    pub apps: Vec<CatalogIcon>,
}

impl LaneTask {
    /// Create a task that finished well.
    pub fn new(
        id: impl Into<SharedString>,
        lane: impl Into<SharedString>,
        start: u32,
        end: u32,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            lane: lane.into(),
            start,
            end: Some(end.max(start)),
            label: label.into(),
            tone: Tone::Success,
            icon: None,
            apps: Vec::new(),
        }
    }

    /// Show what it worked on as an icon.
    pub fn icon(mut self, icon: CatalogIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Show the apps it used as icons before its label.
    pub fn apps(mut self, apps: impl IntoIterator<Item = CatalogIcon>) -> Self {
        self.apps = apps.into_iter().collect();
        self
    }

    /// Mark it as still running.
    pub fn running(mut self) -> Self {
        self.end = None;
        self.tone = Tone::Info;
        self
    }

    /// Set how it went.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// Work changing hands.
#[derive(Debug, Clone, PartialEq)]
pub struct LaneHandoff {
    /// When.
    pub at: u32,
    /// From which lane.
    pub from: SharedString,
    /// To which lane.
    pub to: SharedString,
}

/// A decision taken on a lane.
#[derive(Debug, Clone, PartialEq)]
pub struct LaneDecision {
    /// Identifies it.
    pub id: SharedString,
    /// The lane's id.
    pub lane: SharedString,
    /// When.
    pub at: u32,
    /// What was decided.
    pub label: SharedString,
}

/// The span the timeline covers: from the first start to the later of the
/// last event and now.
pub fn timeline_span(tasks: &[LaneTask], decisions: &[LaneDecision], now: u32) -> (u32, u32) {
    let start = tasks.iter().map(|t| t.start).min().unwrap_or(0);
    let end = tasks
        .iter()
        .map(|t| t.end.unwrap_or(now))
        .chain(decisions.iter().map(|d| d.at))
        .chain(std::iter::once(now))
        .max()
        .unwrap_or(start + 60);
    (start, end.max(start + 1))
}

type SelectHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// Lanes of assistants' work over time.
#[derive(IntoElement)]
pub struct AgentTimelineLanes {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    models: Vec<(SharedString, SharedString)>,
    lanes: Vec<(SharedString, SharedString)>,
    tasks: Vec<LaneTask>,
    handoffs: Vec<LaneHandoff>,
    decisions: Vec<LaneDecision>,
    now: u32,
    selected: Option<SharedString>,
    on_select: Option<SelectHandler>,
}

impl AgentTimelineLanes {
    /// Create lanes, each given as id and name, at a moment `now` in seconds.
    pub fn new(
        id: impl Into<ElementId>,
        lanes: Vec<(SharedString, SharedString)>,
        now: u32,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Agents".into(),
            models: Vec::new(),
            lanes,
            tasks: Vec::new(),
            handoffs: Vec::new(),
            decisions: Vec::new(),
            now,
            selected: None,
            on_select: None,
        }
    }

    /// Name the timeline.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Say which model a lane's assistant runs on.
    pub fn model(mut self, lane: impl Into<SharedString>, model: impl Into<SharedString>) -> Self {
        self.models.push((lane.into(), model.into()));
        self
    }

    /// Set the tasks.
    pub fn tasks(mut self, tasks: Vec<LaneTask>) -> Self {
        self.tasks = tasks;
        self
    }

    /// Set the handoffs.
    pub fn handoffs(mut self, handoffs: Vec<LaneHandoff>) -> Self {
        self.handoffs = handoffs;
        self
    }

    /// Set the decisions.
    pub fn decisions(mut self, decisions: Vec<LaneDecision>) -> Self {
        self.decisions = decisions;
        self
    }

    /// The selected task or decision.
    pub fn selected(mut self, id: Option<SharedString>) -> Self {
        self.selected = id;
        self
    }

    /// Run when a task or decision is clicked.
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl Styled for AgentTimelineLanes {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

// Keep the axis, bars and handoffs on the same scale even in a narrow card.
const TIMELINE_WIDTH: f32 = 900.;

fn reveal_delta(left: Pixels, right: Pixels, width: Pixels) -> Pixels {
    if left < px(0.) || right - left > width {
        -left
    } else if right > width {
        width - right
    } else {
        px(0.)
    }
}

const LANE: f32 = 50.;
const NAME: f32 = 200.;
/// A decision's mark, under its bar.
const MARK: f32 = 10.;
/// How tall a task is on its lane.
const BAR: f32 = 28.;

/// Where a handoff runs, in shares of the width: from the end of the work
/// it leaves, or straight off a task still going, to the work it starts.
fn handoff_ends(tasks: &[LaneTask], handoff: &LaneHandoff) -> (Option<u32>, Option<u32>) {
    let left = tasks
        .iter()
        .filter(|t| t.lane == handoff.from)
        .filter_map(|t| t.end)
        .filter(|end| *end <= handoff.at)
        .max();
    let still_going = tasks.iter().any(|t| {
        t.lane == handoff.from && t.start < handoff.at && t.end.is_none_or(|end| end > handoff.at)
    });
    let right = tasks
        .iter()
        .filter(|t| t.lane == handoff.to && t.start >= handoff.at)
        .map(|t| t.start)
        .min();
    (left.filter(|_| !still_going), right)
}

fn clock(secs: u32) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// How long before now a tick falls, as the axis writes it: "\u{2212}5m",
/// or seconds under a minute.
pub fn ago_words(secs: u32) -> String {
    if secs >= 60 {
        format!("\u{2212}{}m", secs / 60)
    } else {
        format!("\u{2212}{secs}s")
    }
}

/// A span as the header's chip writes it: "30m", "1h 5m", "45s".
pub fn span_words(secs: u32) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m", secs.div_ceil(60)),
        _ if secs % 3600 < 60 => format!("{}h", secs / 3600),
        _ => format!("{}h {}m", secs / 3600, (secs % 3600) / 60),
    }
}

/// The handoffs at a lane, in time order and in words, so the arrows are not
/// the only place they show.
pub fn handoff_words(
    lanes: &[(SharedString, SharedString)],
    handoffs: &[LaneHandoff],
    lane: &str,
) -> String {
    let name = |id: &SharedString| {
        lanes
            .iter()
            .find(|(l, _)| l == id)
            .map(|(_, n)| n.to_string())
            .unwrap_or_else(|| id.to_string())
    };
    let mut touching: Vec<&LaneHandoff> = handoffs
        .iter()
        .filter(|h| h.from.as_ref() == lane || h.to.as_ref() == lane)
        .collect();
    touching.sort_by_key(|h| h.at);
    if touching.is_empty() {
        return "No handoffs".into();
    }
    touching
        .iter()
        .map(|h| {
            if h.from.as_ref() == lane {
                format!("Hands off to {} at {}", name(&h.to), clock(h.at))
            } else {
                format!("Takes over from {} at {}", name(&h.from), clock(h.at))
            }
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// A small word beside a lane's name.
fn lane_tag(words: &'static str, color: Hsla, fill: Hsla, cx: &App) -> Div {
    div()
        .flex_none()
        .px_1()
        .rounded(corner::sm(cx))
        .bg(fill)
        .text_color(color)
        .text_eyebrow()
        .child(words)
}

/// How many lanes are in a state, with a dot.
fn count_line(words: String, dot: Hsla, ink: Hsla) -> Div {
    h_flex()
        .gap_1p5()
        .text_caption()
        .text_color(ink)
        .child(div().size(px(6.)).rounded_full().bg(dot))
        .child(words)
}

/// Draw a line in short dashes.
fn dashed(line: &[(f32, f32)], color: Hsla, window: &mut Window) {
    let length: f32 = line
        .windows(2)
        .map(|pair| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1))
        .sum();
    let mut at = 0.;
    while at < length {
        let dash = stretch(line, at / length, ((at + 3.) / length).min(1.));
        wire_stroke(&dash, 1.25, color, window);
        at += 6.;
    }
}

impl RenderOnce for AgentTimelineLanes {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let scroll = window
            .use_keyed_state(part("scroll".into()), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = look::ink::hairline(cx);
        let accent = theme.primary;
        let still = cx.reduce_motion();
        let palette = look::data_palette(cx);
        let radius_lg = theme.radius_lg;

        let warn = Tone::Warning.color(cx);
        let live = Tone::Info.color(cx);

        let (start, end) = timeline_span(&self.tasks, &self.decisions, self.now);
        let span = (end - start) as f32;
        let share = |t: u32| (t.saturating_sub(start)) as f32 / span;
        let lane_ix = |id: &SharedString| self.lanes.iter().position(|(l, _)| l == id);
        let tick_every = if span <= 300. {
            60
        } else if span <= 1800. {
            300
        } else {
            600
        };
        // Ticks step back from now, so each reads as a round time ago.
        let ticks: Vec<u32> = (1..)
            .map(|n| n * tick_every)
            .take_while(|back| *back <= self.now.saturating_sub(start))
            .map(|back| self.now - back)
            .collect();

        let arrows: Vec<(f32, usize, usize, Option<f32>, Option<f32>)> = self
            .handoffs
            .iter()
            .filter_map(|h| {
                let (left, right) = handoff_ends(&self.tasks, h);
                Some((
                    share(h.at),
                    lane_ix(&h.from)?,
                    lane_ix(&h.to)?,
                    left.map(share),
                    right.map(share),
                ))
            })
            .collect();
        let waiting = |lane: &SharedString| {
            self.tasks
                .iter()
                .any(|t| &t.lane == lane && t.end.is_none() && t.tone == Tone::Warning)
        };
        let working = |lane: &SharedString| {
            self.tasks
                .iter()
                .any(|t| &t.lane == lane && t.end.is_none() && t.tone != Tone::Warning)
        };
        let running = self.lanes.iter().filter(|(id, _)| working(id)).count();
        let need_you = self.lanes.iter().filter(|(id, _)| waiting(id)).count();

        let lanes: Vec<_> = self
            .lanes
            .iter()
            .enumerate()
            .map(|(lane_no, (lane_id, name))| {
                // The track lays out tasks first, then decisions. Reveal only on
                // focus entry so users can still pan away from a focused task.
                let mut reveal = None;
                let mut focus = |key: String, index: usize, cx: &mut App| {
                    let state = window.use_keyed_state(part(key), cx, |_, cx| {
                        (cx.focus_handle().tab_stop(true), Cell::new(false))
                    });
                    let (handle, previous) = state.read(cx);
                    let focused = handle.is_focused(window);
                    if !previous.replace(focused) && focused {
                        reveal = Some(index);
                    }
                    handle.clone()
                };
                let blocks: Vec<_> = self
                    .tasks
                    .iter()
                    .filter(|t| &t.lane == lane_id)
                    .enumerate()
                    .map(|(index, task)| {
                        let to = task.end.unwrap_or(self.now);
                        let color = task.tone.color(cx);
                        let is_selected = self.selected.as_ref() == Some(&task.id);
                        // Finished work sits back; what is going on now, or
                        // went wrong, carries its colour.
                        let quiet_bar = task.end.is_some() && task.tone == Tone::Success;
                        let bar = if quiet_bar {
                            fill.blend(ink.opacity(if is_selected { 0.12 } else { 0.06 }))
                        } else {
                            fill.blend(color.opacity(if is_selected { 0.24 } else { 0.13 }))
                        };
                        let words = if quiet_bar { ink.opacity(0.75) } else { color };
                        let select = self.on_select.clone();
                        let id = task.id.clone();
                        let needs_you = task.end.is_none() && task.tone == Tone::Warning;
                        let apps: Vec<CatalogIcon> =
                            task.icon.iter().chain(task.apps.iter()).cloned().collect();
                        div()
                            .id(ElementId::NamedChild(
                                self.id.clone().into(),
                                format!("task-{}", task.id).into(),
                            ))
                            .absolute()
                            .top(px((LANE - BAR) / 2.))
                            .h(px(BAR))
                            .left(relative(share(task.start)))
                            .w(relative(((to - task.start) as f32 / span).max(0.01)))
                            .px_2()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .rounded(corner::md(cx))
                            .bg(bar)
                            .when(task.end.is_none() && !needs_you, |this| {
                                this.bg(linear_gradient(
                                    90.,
                                    linear_color_stop(fill.blend(color.opacity(0.04)), 0.),
                                    linear_color_stop(bar, 1.),
                                ))
                            })
                            .when(is_selected, |this| {
                                this.border_1().border_color(color.opacity(0.7))
                            })
                            .when(task.end.is_none(), |this| {
                                this.rounded_r(corner::xs(cx)).child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .bottom_0()
                                        .right_0()
                                        .w(px(2.))
                                        .rounded(corner::hair(cx))
                                        .bg(color),
                                )
                            })
                            .cursor_pointer()
                            .press_tint_on(bar, cx)
                            .track_focus(&focus(format!("task-focus-{}", task.id), index, cx))
                            .key_stop(cx)
                            .role(Role::Button)
                            .aria_label(format!(
                                "{}, {} to {}",
                                task.label,
                                clock(task.start),
                                task.end.map(clock).unwrap_or_else(|| "now".into())
                            ))
                            .aria_selected(is_selected)
                            .on_click(move |_, window, cx| {
                                if let Some(select) = &select {
                                    select(&id, window, cx);
                                }
                            })
                            .when(!apps.is_empty(), |this| {
                                this.child(h_flex().flex_none().gap_1().children(
                                    apps.into_iter().map(|icon| {
                                        Icon::new(icon).with_size(px(14.)).text_color(ink)
                                    }),
                                ))
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_body()
                                    .font_medium()
                                    .text_color(words)
                                    .child(task.label.clone()),
                            )
                            .when(needs_you, |this| {
                                this.child(
                                    h_flex()
                                        .flex_none()
                                        .gap_1()
                                        .mr(px(-4.))
                                        .h(px(20.))
                                        .px_1p5()
                                        .rounded(corner::sm(cx))
                                        .bg(fill)
                                        .shadow(resting_shadow(cx))
                                        .text_caption()
                                        .font_medium()
                                        .text_color(color)
                                        .child(
                                            Icon::new(CatalogIcon::WarningAltFilled)
                                                .with_size(px(11.))
                                                .text_color(color),
                                        )
                                        .child("Needs you"),
                                )
                            })
                    })
                    .collect();
                let diamonds: Vec<_> = self
                    .decisions
                    .iter()
                    .filter(|d| &d.lane == lane_id)
                    .enumerate()
                    .map(|(index, decision)| {
                        let is_selected = self.selected.as_ref() == Some(&decision.id);
                        let select = self.on_select.clone();
                        let id = decision.id.clone();
                        div()
                            .id(ElementId::NamedChild(
                                self.id.clone().into(),
                                format!("decision-{}", decision.id).into(),
                            ))
                            .absolute()
                            .top(px((LANE + BAR) / 2.))
                            .left(relative(share(decision.at)))
                            .ml(px(-(MARK + 4.) / 2.))
                            .w(px(MARK + 4.))
                            .h(px((LANE - BAR) / 2.))
                            .flex()
                            .justify_center()
                            .cursor_pointer()
                            .rounded(corner::xs(cx))
                            .press_tint(cx)
                            .track_focus(&focus(
                                format!("decision-focus-{}", decision.id),
                                blocks.len() + index,
                                cx,
                            ))
                            .key_stop(cx)
                            .role(Role::Button)
                            .aria_label(format!(
                                "Decision at {}: {}",
                                clock(decision.at),
                                decision.label
                            ))
                            .aria_selected(is_selected)
                            .on_click(move |_, window, cx| {
                                if let Some(select) = &select {
                                    select(&id, window, cx);
                                }
                            })
                            .child(
                                Icon::new(CatalogIcon::DiamondSolid)
                                    .with_size(px(MARK))
                                    .text_color(if is_selected { accent } else { quiet }),
                            )
                    })
                    .collect();
                h_flex()
                    .id(ElementId::NamedChild(
                        self.id.clone().into(),
                        format!("lane-{lane_id}").into(),
                    ))
                    .role(Role::Group)
                    .aria_label(name.clone())
                    .aria_description(handoff_words(&self.lanes, &self.handoffs, lane_id))
                    .h(px(LANE))
                    .child(
                        h_flex()
                            .w(px(NAME))
                            .flex_none()
                            .gap_2p5()
                            .pl_4()
                            .pr_3()
                            .child(pixel_mark(
                                ElementId::NamedChild(
                                    self.id.clone().into(),
                                    format!("mark-{lane_id}").into(),
                                ),
                                name,
                                palette[lane_no % palette.len()],
                                working(lane_id),
                                still,
                                4.,
                            ))
                            .child(
                                v_flex()
                                    .min_w_0()
                                    .child(
                                        h_flex()
                                            .gap_1p5()
                                            .child(
                                                div()
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_body_large()
                                                    .font_medium()
                                                    .child(name.clone()),
                                            )
                                            .when(waiting(lane_id), |this| {
                                                this.child(lane_tag(
                                                    "Needs you",
                                                    warn,
                                                    warn.opacity(0.13),
                                                    cx,
                                                ))
                                            })
                                            .when(!waiting(lane_id) && !working(lane_id), |this| {
                                                this.child(lane_tag(
                                                    "Idle",
                                                    quiet,
                                                    look::ink::wash_strong(cx),
                                                    cx,
                                                ))
                                            }),
                                    )
                                    .children(
                                        self.models.iter().find(|(id, _)| id == lane_id).map(
                                            |(_, model)| {
                                                div()
                                                    .truncate()
                                                    .text_body()
                                                    .text_color(quiet)
                                                    .child(model.clone())
                                            },
                                        ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .h_full()
                            .mr_4()
                            .border_b_1()
                            .border_color(line)
                            .when_some(reveal, |this, index| {
                                let scroll = scroll.clone();
                                this.on_children_prepainted(move |bounds, window, _| {
                                    let Some(target) = bounds.get(index) else {
                                        return;
                                    };
                                    let target = target.dilate(px(3.));
                                    let view = scroll.bounds();
                                    let delta = reveal_delta(
                                        target.left() - view.left(),
                                        target.right() - view.left(),
                                        view.size.width,
                                    );
                                    let mut offset = scroll.offset();
                                    let x =
                                        (offset.x + delta).clamp(-scroll.max_offset().x, px(0.));
                                    if x != offset.x {
                                        offset.x = x;
                                        scroll.set_offset(offset);
                                        window.request_animation_frame();
                                    }
                                })
                            })
                            .children(blocks)
                            .children(diamonds),
                    )
            })
            .collect();

        let detail = self
            .selected
            .as_ref()
            .and_then(|id| {
                self.tasks
                    .iter()
                    .find(|t| &t.id == id)
                    .map(|t| {
                        let lane = self
                            .lanes
                            .iter()
                            .find(|(l, _)| l == &t.lane)
                            .map(|(_, n)| n.clone())
                            .unwrap_or_default();
                        format!(
                            "{lane}: {} from {} to {}",
                            t.label,
                            clock(t.start),
                            t.end.map(clock).unwrap_or_else(|| "now".into())
                        )
                    })
                    .or_else(|| {
                        self.decisions.iter().find(|d| &d.id == id).map(|d| {
                            let lane = self
                                .lanes
                                .iter()
                                .find(|(l, _)| l == &d.lane)
                                .map(|(_, n)| n.clone())
                                .unwrap_or_default();
                            format!("{lane} decided at {}: {}", clock(d.at), d.label)
                        })
                    })
            })
            .unwrap_or_else(|| {
                format!(
                    "{} tasks, {} handoffs, {} decisions",
                    self.tasks.len(),
                    self.handoffs.len(),
                    self.decisions.len()
                )
            });

        let now_share = share(self.now);
        let lanes_count = self.lanes.len();
        let card = v_flex()
            .id(self.id.clone())
            // What is picked, or the counts, is read out rather than written
            // in a footer, which the original has none of.
            .role(Role::Group)
            .aria_label(self.title.clone())
            .aria_description(detail)
            .w_full()
            .min_w_0()
            .max_w(px(TIMELINE_WIDTH))
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body()
            .shadow(resting_shadow(cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_x_3()
                    .gap_y_1()
                    .py_2()
                    .px_4()
                    .min_h(px(44.))
                    .border_b_1()
                    .border_color(line)
                    .child(
                        h_flex()
                            .min_w_0()
                            .max_w_full()
                            .gap_2()
                            .child(
                                Icon::new(CatalogIcon::AiGenerate)
                                    .with_size(px(14.))
                                    .text_color(live),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_body_large()
                                    .font_medium()
                                    .child(self.title.clone()),
                            ),
                    )
                    .when(running > 0, |this| {
                        this.child(count_line(format!("{running} running"), live, quiet))
                    })
                    .when(need_you > 0, |this| {
                        let words = if need_you == 1 {
                            "1 needs you".to_string()
                        } else {
                            format!("{need_you} need you")
                        };
                        this.child(count_line(words, warn, warn))
                    })
                    .child(
                        div()
                            .ml_auto()
                            .flex_none()
                            .px_2()
                            .py_0p5()
                            .rounded(corner::md(cx))
                            .bg(look::ink::wash_strong(cx))
                            .text_caption()
                            .child(format!("Last {}", span_words(end - start))),
                    ),
            );
        let timeline = v_flex()
            .w(px(TIMELINE_WIDTH))
            .flex_none()
            .child(
                h_flex()
                    .h(px(28.))
                    .mt_1()
                    .child(div().w(px(NAME)).flex_none())
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .h_full()
                            .mr_4()
                            .children(ticks.iter().copied().filter(|t| share(*t) < 0.92).map(|t| {
                                div()
                                    .absolute()
                                    .top(px(7.))
                                    .left(relative(share(t)))
                                    .ml(px(-12.))
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(ago_words(self.now - t))
                            }))
                            .child(
                                div()
                                    .absolute()
                                    .top(px(6.))
                                    .right(relative(1. - now_share))
                                    .mr(px(-8.))
                                    .px_1p5()
                                    .rounded(corner::sm(cx))
                                    .bg(live.opacity(0.12))
                                    .text_color(live)
                                    .text_caption()
                                    .child("now"),
                            ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .pb_2()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(px(NAME))
                            .right_4()
                            .children(ticks.iter().map(|t| {
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(relative(share(*t)))
                                    .w(px(1.))
                                    .bg(line)
                            })),
                    )
                    .children(lanes)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(px(NAME))
                            .right_4()
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        for (at, from, to, left, right) in &arrows {
                                            if from == to {
                                                continue;
                                            }
                                            let across = |share: f32| {
                                                (bounds.origin.x + bounds.size.width * share)
                                                    .to_f64()
                                                    as f32
                                            };
                                            let down = |lane: usize| {
                                                bounds.origin.y.to_f64() as f32
                                                    + LANE * lane as f32
                                                    + LANE / 2.
                                            };
                                            let way = if to > from { 1. } else { -1. };
                                            let (x, a, b) = (across(*at), down(*from), down(*to));
                                            let half = BAR / 2. + 2.;
                                            let mut points = match left {
                                                Some(left) => vec![(across(*left) + 2., a), (x, a)],
                                                None => vec![(x, a + way * half)],
                                            };
                                            match right {
                                                Some(right) => points
                                                    .extend([(x, b), (across(*right) - 2., b)]),
                                                None => points.push((x, b - way * half)),
                                            }
                                            points.dedup_by(|a, b| {
                                                (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5
                                            });
                                            let route = round_corners(&points, 8.);
                                            dashed(&route, live.opacity(0.55), window);
                                        }
                                    },
                                )
                                .absolute()
                                .inset_0()
                                .size_full(),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .h(px(LANE * lanes_count as f32))
                                    .left(relative(now_share))
                                    .w(px(1.))
                                    .bg(live.opacity(0.6)),
                            ),
                    ),
            );
        card.child(
            div()
                .id(part("viewport".into()))
                .w_full()
                .min_w_0()
                .overflow_x_scroll()
                .track_scroll(&scroll)
                .child(timeline),
        )
        .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_reveals_the_approval_and_returns_to_the_first_task() {
        let width = px(360.);
        let end = px(TIMELINE_WIDTH - 16.);
        let approval = end - px((TIMELINE_WIDTH - NAME - 16.) * 640. / 1800.);
        // The icon, caption and approval badge share the same bar.
        assert!(end - approval >= px(230.));
        let shift = reveal_delta(approval, end, width);
        assert_eq!(end + shift, width);
        assert!(approval + shift >= px(0.));
        assert_eq!(reveal_delta(approval + shift, end + shift, width), px(0.));
        let first = px(NAME) + shift;
        assert_eq!(reveal_delta(first, first + px(182.), width), -first);
    }

    #[test]
    fn focus_leaves_wide_lanes_still_and_aligns_oversized_tasks_at_the_start() {
        assert_eq!(reveal_delta(px(NAME), px(884.), px(TIMELINE_WIDTH)), px(0.));
        assert_eq!(reveal_delta(px(80.), px(560.), px(360.)), px(-80.));
        assert_eq!(reveal_delta(px(410.), px(424.), px(360.)), px(-64.));
    }

    #[test]
    fn handoffs_are_told_from_each_lane_in_time_order() {
        let lanes = vec![
            ("plan".into(), "Planner".into()),
            ("write".into(), "Writer".into()),
        ];
        let handoffs = vec![
            LaneHandoff {
                at: 130,
                from: "write".into(),
                to: "plan".into(),
            },
            LaneHandoff {
                at: 65,
                from: "plan".into(),
                to: "write".into(),
            },
        ];
        assert_eq!(
            handoff_words(&lanes, &handoffs, "plan"),
            "Hands off to Writer at 1:05; Takes over from Writer at 2:10"
        );
        assert_eq!(handoff_words(&lanes, &[], "plan"), "No handoffs");
    }

    #[test]
    fn the_span_reaches_now_and_the_last_event() {
        let tasks = vec![
            LaneTask::new("a", "x", 30, 90, "A"),
            LaneTask::new("b", "y", 60, 0, "B").running(),
        ];
        let decisions = vec![LaneDecision {
            id: "d".into(),
            lane: "x".into(),
            at: 200,
            label: "go".into(),
        }];
        assert_eq!(timeline_span(&tasks, &decisions, 150), (30, 200));
        assert_eq!(timeline_span(&tasks, &[], 150), (30, 150));
    }

    #[test]
    fn a_handoff_leaves_finished_work_and_meets_the_next() {
        let tasks = vec![
            LaneTask::new("a", "x", 0, 70, "A"),
            LaneTask::new("b", "y", 80, 0, "B").running(),
            LaneTask::new("c", "z", 120, 200, "C"),
        ];
        let go = |at, from: &str, to: &str| LaneHandoff {
            at,
            from: from.to_string().into(),
            to: to.to_string().into(),
        };
        assert_eq!(
            handoff_ends(&tasks, &go(75, "x", "y")),
            (Some(70), Some(80))
        );
        assert_eq!(handoff_ends(&tasks, &go(115, "y", "z")), (None, Some(120)));
    }
}
