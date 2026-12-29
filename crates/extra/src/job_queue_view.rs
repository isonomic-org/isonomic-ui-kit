// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Job queue view: the work waiting, the workers taking it, and how deep the backlog has run.
//!
//! A header names the queue, says it is live, and holds Pause and a stepper
//! for how many workers take work. Under it a stat row reads waiting,
//! running, throughput and the 95th-percentile wait. The body shows the
//! waiting jobs as chips beside the worker lanes, each lane with the job it
//! is on and how far along, and the done and failed counters. A chart
//! along the bottom draws the queue's depth over time, with the stretches
//! where it ran deeper than the workers could take shaded.

use std::rc::Rc;

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    App, Bounds, ElementId, FocusHandle, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div, fill, point,
    prelude::FluentBuilder as _, px, relative, size,
};

use crate::common::{EscapeLetsGoExt as _, Tone, resting_shadow};

/// One worker slot.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkerSlot {
    /// Identifies it.
    pub id: SharedString,
    /// Its name.
    pub name: SharedString,
    /// The job it's on and how far along, from 0 to 1.
    pub job: Option<(SharedString, f32)>,
    /// Whether it takes work at all.
    pub online: bool,
}

impl WorkerSlot {
    /// Create a free worker.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            job: None,
            online: true,
        }
    }

    /// Put it on a job.
    pub fn busy(mut self, job: impl Into<SharedString>, progress: f32) -> Self {
        self.job = Some((job.into(), progress.clamp(0., 1.)));
        self
    }

    /// Take it offline.
    pub fn offline(mut self) -> Self {
        self.online = false;
        self
    }
}

/// One waiting job.
#[derive(Debug, Clone, PartialEq)]
pub struct WaitingJob {
    /// Identifies it.
    pub id: SharedString,
    /// What it is.
    pub label: SharedString,
    /// How long it has waited, in seconds.
    pub waited_secs: u32,
    /// Whether it jumps the queue.
    pub urgent: bool,
}

impl WaitingJob {
    /// Create a job.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        waited_secs: u32,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            waited_secs,
            urgent: false,
        }
    }

    /// Mark it urgent.
    pub fn urgent(mut self) -> Self {
        self.urgent = true;
        self
    }
}

/// Write a wait short: "40s", "3m", "1h 5m".
pub fn waited_words(secs: u32) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m", secs / 60),
        _ => format!("{}h {}m", secs / 3600, (secs % 3600) / 60),
    }
}

/// A rough wait for the job at `position` in the queue, in seconds, given
/// free workers and the typical job length.
pub fn expected_wait(position: usize, workers: usize, typical_secs: u32) -> Option<u32> {
    (workers > 0).then(|| (position / workers) as u32 * typical_secs)
}

/// The wait that 95 in 100 waiting jobs stay under, in seconds.
pub fn wait_p95(waits: &[u32]) -> Option<u32> {
    if waits.is_empty() {
        return None;
    }
    let mut sorted = waits.to_vec();
    sorted.sort_unstable();
    let at = ((sorted.len() as f32 * 0.95).ceil() as usize).clamp(1, sorted.len()) - 1;
    Some(sorted[at])
}

/// A round top for the depth chart's axis, at least `peak`.
fn axis_top(peak: u32) -> u32 {
    let peak = peak.max(4);
    let step = match peak {
        0..=8 => 2,
        9..=40 => 4,
        41..=200 => 20,
        _ => 100,
    };
    peak.div_ceil(step) * step
}

type JobHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type PauseHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type CountHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// Waiting work, worker slots and backlog depth.
#[derive(IntoElement)]
pub struct JobQueueView {
    id: ElementId,
    style: StyleRefinement,
    name: Option<SharedString>,
    workers: Vec<WorkerSlot>,
    jobs: Vec<WaitingJob>,
    depth: Vec<u32>,
    typical_secs: u32,
    throughput: Option<u32>,
    done: u32,
    failed: u32,
    span_secs: u32,
    paused: Option<bool>,
    on_front: Option<JobHandler>,
    on_cancel: Option<JobHandler>,
    on_pause: Option<PauseHandler>,
    on_workers: Option<CountHandler>,
}

impl JobQueueView {
    /// Create a view.
    pub fn new(id: impl Into<ElementId>, workers: Vec<WorkerSlot>, jobs: Vec<WaitingJob>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            name: None,
            workers,
            jobs,
            depth: Vec::new(),
            typical_secs: 60,
            throughput: None,
            done: 0,
            failed: 0,
            span_secs: 0,
            paused: None,
            on_front: None,
            on_cancel: None,
            on_pause: None,
            on_workers: None,
        }
    }

    /// The queue's name, quiet beside the heading.
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The backlog's depth over time, oldest first.
    pub fn depth(mut self, samples: Vec<u32>) -> Self {
        self.depth = samples;
        self
    }

    /// How long the depth samples cover, in seconds, for the chart's left label.
    pub fn depth_span(mut self, secs: u32) -> Self {
        self.span_secs = secs;
        self
    }

    /// How long a job usually takes, for the expected waits. One minute by default.
    pub fn typical(mut self, secs: u32) -> Self {
        self.typical_secs = secs.max(1);
        self
    }

    /// Jobs finished per minute. Worked out from the typical length when unset.
    pub fn throughput(mut self, per_minute: u32) -> Self {
        self.throughput = Some(per_minute);
        self
    }

    /// How many jobs have finished and how many failed.
    pub fn counts(mut self, done: u32, failed: u32) -> Self {
        self.done = done;
        self.failed = failed;
        self
    }

    /// Control whether the queue is paused. Pair it with `on_pause`.
    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = Some(paused);
        self
    }

    /// Run when a job is moved to the front.
    pub fn on_front(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_front = Some(Rc::new(handler));
        self
    }

    /// Run when a job is cancelled.
    pub fn on_cancel(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_cancel = Some(Rc::new(handler));
        self
    }

    /// Run when Pause or Resume is pressed, with whether it is now paused.
    pub fn on_pause(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_pause = Some(Rc::new(handler));
        self
    }

    /// Run when the stepper asks for more or fewer workers, with the new count.
    pub fn on_workers(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_workers = Some(Rc::new(handler));
        self
    }
}

impl Styled for JobQueueView {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct QueueState {
    paused: bool,
    wanted: Option<usize>,
}

fn stat(
    label: &'static str,
    value: String,
    of: Option<String>,
    line: Hsla,
    quiet: Hsla,
    first: bool,
) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .gap_0p5()
        .px_4()
        .when(!first, |this| this.border_l_1().border_color(line))
        .child(
            div()
                .text_label_small()
                .text_color(quiet)
                .child(label.to_uppercase()),
        )
        .child(
            h_flex()
                .items_baseline()
                .child(div().text_lg().child(value))
                .children(of.map(|of| div().text_color(quiet).child(of))),
        )
}

fn section_label(label: &'static str, count: String, quiet: Hsla, ink: Hsla) -> impl IntoElement {
    h_flex()
        .gap_1p5()
        .text_label_small()
        .text_color(quiet)
        .child(label)
        .child(div().text_color(ink).child(count))
}

impl RenderOnce for JobQueueView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| QueueState {
            paused: false,
            wanted: None,
        });
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill_color = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        let success = Tone::Success.color(cx);
        let danger = Tone::Danger.color(cx);
        let warning = theme.warning;
        let theme_yellow = theme.yellow;
        let violet = theme.magenta;
        let info = theme.info;
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        let paused = self.paused.unwrap_or(state.read(cx).paused);
        let online = self.workers.iter().filter(|w| w.online).count();
        let busy = self.workers.iter().filter(|w| w.job.is_some()).count();
        let wanted = state.read(cx).wanted.unwrap_or(online);
        let waits: Vec<u32> = self.jobs.iter().map(|j| j.waited_secs).collect();
        let p95 = wait_p95(&waits);
        let throughput = self
            .throughput
            .unwrap_or_else(|| (online as u32 * 60).div_ceil(self.typical_secs));

        // Header: name, live mark, Pause and the worker stepper.
        let pause_button = {
            let state = state.clone();
            let on_pause = self.on_pause.clone();
            Button::new(child_id("pause".into()))
                .outline()
                .small()
                .icon(if paused {
                    IconName::Play
                } else {
                    IconName::Pause
                })
                .label(if paused { "Resume" } else { "Pause" })
                .accessibility_label(if paused {
                    "Resume the queue"
                } else {
                    "Pause the queue"
                })
                .on_click(move |_, window, cx| {
                    let next = !paused;
                    state.update(cx, |state, cx| {
                        state.paused = next;
                        cx.notify();
                    });
                    if let Some(handler) = &on_pause {
                        handler(next, window, cx);
                    }
                })
        };
        let step = |delta: isize, icon: IconName, label: &'static str| {
            let state = state.clone();
            let on_workers = self.on_workers.clone();
            let max = self.workers.len();
            let next = wanted.saturating_add_signed(delta).min(max);
            Button::new(child_id(format!("workers-{label}")))
                .ghost()
                .xsmall()
                .icon(icon)
                .accessibility_label(format!("{label} a worker"))
                .disabled(next == wanted)
                .on_click(move |_, window, cx| {
                    state.update(cx, |state, cx| {
                        state.wanted = Some(next);
                        cx.notify();
                    });
                    if let Some(handler) = &on_workers {
                        handler(next, window, cx);
                    }
                })
        };
        let stepper = h_flex()
            .gap_1()
            .px_1()
            .h(px(30.))
            .rounded(radius)
            .border_1()
            .border_color(line)
            .child(step(-1, IconName::Minus, "Remove"))
            .child(
                div()
                    .min_w(px(18.))
                    .text_center()
                    .font_medium()
                    .child(wanted.to_string()),
            )
            .child(step(1, IconName::Plus, "Add"));
        let header = h_flex()
            .gap_2()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(line)
            .child(Icon::new(IconName::Menu).small().text_color(info))
            .child(div().font_medium().child("Queue"))
            .children(
                self.name
                    .clone()
                    .map(|name| div().text_color(quiet).truncate().child(name)),
            )
            .child(
                h_flex()
                    .gap_1()
                    .px_1p5()
                    .rounded(corner::sm(cx))
                    .bg(if paused { chip } else { info.opacity(0.12) })
                    .text_caption()
                    .text_color(if paused { quiet } else { info })
                    .child(div().size(px(6.)).rounded_full_style(cx).bg(if paused {
                        quiet
                    } else {
                        info
                    }))
                    .child(if paused { "Paused" } else { "Live" }),
            )
            .child(div().flex_1())
            .child(pause_button)
            .child(stepper);

        let stats = h_flex()
            .py_3()
            .border_b_1()
            .border_color(line)
            .child(stat(
                "Waiting",
                self.jobs.len().to_string(),
                None,
                line,
                quiet,
                true,
            ))
            .child(stat(
                "Running",
                busy.to_string(),
                Some(format!("/{online}")),
                line,
                quiet,
                false,
            ))
            .child(stat(
                "Throughput",
                throughput.to_string(),
                Some("/min".into()),
                line,
                quiet,
                false,
            ))
            .child(stat(
                "Wait p95",
                p95.map(waited_words).unwrap_or_else(|| "—".into()),
                None,
                line,
                quiet,
                false,
            ));

        // Each chip's actions hold a focus handle, so they show while the
        // keyboard is on them as well as under the pointer.
        let actions_focus: Vec<FocusHandle> = self
            .jobs
            .iter()
            .map(|job| {
                window
                    .use_keyed_state(
                        child_id(format!("actions-focus-{}", job.id)),
                        cx,
                        |_, cx| cx.focus_handle(),
                    )
                    .read(cx)
                    .clone()
            })
            .collect();
        // Each job's Cancel, where Down and Up land from the job above or
        // below.
        let cancel_focus: Vec<FocusHandle> = self
            .jobs
            .iter()
            .map(|job| {
                window
                    .use_keyed_state(child_id(format!("cancel-focus-{}", job.id)), cx, |_, cx| {
                        cx.focus_handle().tab_stop(true)
                    })
                    .read(cx)
                    .clone()
            })
            .collect();
        let walk_jobs = {
            let actions_focus = actions_focus.clone();
            let cancel_focus = cancel_focus.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let Some(at) = actions_focus
                    .iter()
                    .position(|h| h.contains_focused(window, cx))
                else {
                    return;
                };
                let next = match event.keystroke.key.as_str() {
                    "down" => (at + 1).min(cancel_focus.len().saturating_sub(1)),
                    "up" => at.saturating_sub(1),
                    _ => return,
                };
                if let Some(handle) = cancel_focus.get(next) {
                    handle.focus(window, cx);
                }
                cx.stop_propagation();
            }
        };

        // Down from the header's buttons goes to the first job's Cancel.
        let into_queue = {
            let first = cancel_focus.first().cloned();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if event.keystroke.key != "down" || event.keystroke.modifiers.modified() {
                    return;
                }
                if let Some(first) = &first {
                    first.focus(window, cx);
                    cx.stop_propagation();
                }
            }
        };

        // The waiting jobs, as chips in the order they will be taken.
        let queue = v_flex()
            .on_key_down(walk_jobs)
            .w(px(236.))
            .flex_none()
            .gap_2()
            .child(section_label(
                "QUEUE",
                self.jobs.len().to_string(),
                quiet,
                ink,
            ))
            .when(self.jobs.is_empty(), |this| {
                this.child(
                    div()
                        .text_caption()
                        .text_color(quiet)
                        .child("Nothing waiting"),
                )
            })
            .children(self.jobs.iter().enumerate().map(|(ix, job)| {
                let group: SharedString = format!("job-queue-chip-{}", job.id).into();
                let eta = expected_wait(ix, online.max(busy), self.typical_secs);
                // The job at the front has nowhere to move to, so it has no
                // such button.
                let front = (ix > 0).then(|| {
                    let on_front = self.on_front.clone();
                    let id = job.id.clone();
                    Button::new(child_id(format!("front-{}", job.id)))
                        .ghost()
                        .xsmall()
                        .icon(IconName::ArrowUp)
                        .accessibility_label(format!("Move to the front: {}", job.label))
                        .on_click(move |_, window, cx| {
                            if let Some(handler) = &on_front {
                                handler(&id, window, cx);
                            }
                        })
                });
                let cancel = {
                    let on_cancel = self.on_cancel.clone();
                    let id = job.id.clone();
                    Button::new(child_id(format!("cancel-{}", job.id)))
                        .track_focus(&cancel_focus[ix])
                        .ghost()
                        .xsmall()
                        .icon(IconName::Close)
                        .accessibility_label(format!("Cancel: {}", job.label))
                        .on_click(move |_, window, cx| {
                            if let Some(handler) = &on_cancel {
                                handler(&id, window, cx);
                            }
                        })
                };
                h_flex()
                    .id(child_id(format!("job-{}", job.id)))
                    .group(group.clone())
                    .gap_1p5()
                    .pl_2()
                    .pr_0p5()
                    .h(px(30.))
                    .rounded(radius)
                    .border_1()
                    .border_color(if job.urgent { warning } else { line })
                    .bg(fill_color)
                    .shadow(resting_shadow(cx))
                    .role(Role::Group)
                    .aria_label(format!(
                        "{}{}, waited {}{}",
                        job.label,
                        if job.urgent { ", urgent" } else { "" },
                        waited_words(job.waited_secs),
                        eta.map(|s| format!(", starts in about {}", waited_words(s)))
                            .unwrap_or_default()
                    ))
                    .child(
                        Icon::new(IconName::Asterisk)
                            .xsmall()
                            .flex_none()
                            .text_color(if job.urgent { warning } else { quiet }),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(job.label.clone()))
                    .child(
                        div()
                            .flex_none()
                            .text_caption()
                            .text_color(quiet)
                            .child(waited_words(job.waited_secs)),
                    )
                    // The actions stay out of sight until the chip is hovered
                    // or the keyboard is on one of them.
                    .child(
                        h_flex()
                            .flex_none()
                            .track_focus(&actions_focus[ix])
                            .when(!actions_focus[ix].contains_focused(window, cx), |this| {
                                this.opacity(0.).group_hover(group, |this| this.opacity(1.))
                            })
                            .children(front)
                            .child(cancel),
                    )
            }));

        // The worker lanes, each with the job it is on.
        let lanes = v_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(section_label(
                "WORKERS",
                format!("{busy}/{}", self.workers.len()),
                quiet,
                ink,
            ))
            .children(self.workers.iter().map(|worker| {
                let (state_word, job_el) = match (&worker.job, worker.online) {
                    (_, false) => ("off", None),
                    (None, true) => (if paused { "paused" } else { "idle" }, None),
                    (Some((job, progress)), true) => ("busy", Some((job.clone(), *progress))),
                };
                h_flex()
                    .id(child_id(format!("worker-{}", worker.id)))
                    .gap_2()
                    .h(px(44.))
                    .px_2()
                    .rounded(radius)
                    .border_1()
                    .border_color(line)
                    .bg(if worker.online { fill_color } else { chip })
                    .role(Role::Group)
                    .aria_label(match &job_el {
                        Some((job, progress)) => format!(
                            "{}, on {job}, {}% done",
                            worker.name,
                            (progress * 100.).round()
                        ),
                        None => format!("{}, {state_word}", worker.name),
                    })
                    .child(
                        Icon::new(IconName::Bot)
                            .small()
                            .flex_none()
                            .text_color(if worker.online { ink } else { quiet }),
                    )
                    .child(
                        div()
                            .w(px(76.))
                            .flex_none()
                            .truncate()
                            .text_color(if worker.online { ink } else { quiet })
                            .child(worker.name.clone()),
                    )
                    .child(match job_el {
                        Some((job, progress)) => h_flex()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h(px(30.))
                            .px_2()
                            .gap_1p5()
                            .rounded(corner::sm(cx))
                            .overflow_hidden()
                            .bg(chip)
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top_0()
                                    .bottom_0()
                                    .w(relative(progress))
                                    .bg(info.opacity(0.14)),
                            )
                            .child(
                                Icon::new(IconName::Asterisk)
                                    .xsmall()
                                    .flex_none()
                                    .text_color(quiet),
                            )
                            .child(div().flex_1().min_w_0().truncate().child(job))
                            .child(
                                div()
                                    .flex_none()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(format!("{}%", (progress * 100.).round())),
                            )
                            .into_any_element(),
                        None => div()
                            .flex_1()
                            .h(px(30.))
                            .px_2()
                            .flex()
                            .items_center()
                            .rounded(corner::sm(cx))
                            .border_1()
                            .border_dashed()
                            .border_color(line)
                            .text_caption()
                            .text_color(quiet)
                            .child(match state_word {
                                "off" => "Off",
                                "paused" => "Paused",
                                _ => "Waiting for work",
                            })
                            .into_any_element(),
                    })
            }));

        let counter =
            |label: &'static str, value: u32, icon: IconName, color: Hsla, number: Hsla| {
                v_flex()
                    .flex_1()
                    .gap_2()
                    .p_3()
                    .rounded(radius)
                    .border_1()
                    .border_color(line)
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(18.))
                                    .rounded(corner::sm(cx))
                                    .bg(color.opacity(0.14))
                                    .child(Icon::new(icon).xsmall().text_color(color)),
                            )
                            .child(div().text_label_small().text_color(quiet).child(label)),
                    )
                    .child(div().text_xl().text_color(number).child(value.to_string()))
            };
        let counters = v_flex()
            .w(px(96.))
            .flex_none()
            .gap_2()
            .pt(px(22.))
            .child(counter("DONE", self.done, IconName::Check, success, ink))
            .child(counter(
                "FAILED",
                self.failed,
                IconName::Close,
                danger,
                danger,
            ));

        // The depth chart.
        let samples = self.depth.clone();
        let peak = samples.iter().copied().max().unwrap_or(0);
        let top = axis_top(peak.max(online as u32));
        let capacity = online as u32;
        let latest = samples.last().copied().unwrap_or(0);
        let chart =
            (samples.len() > 1).then(|| {
                let axis = v_flex()
                    .h(px(120.))
                    .w(px(24.))
                    .flex_none()
                    .justify_between()
                    .text_caption()
                    .text_color(quiet)
                    .child(top.to_string())
                    .child((top / 2).to_string())
                    .child("0");
                let plot = canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, _, window, _| {
                        let w = f32::from(bounds.size.width);
                        let h = f32::from(bounds.size.height);
                        let n = samples.len();
                        let x = |i: usize| i as f32 / (n - 1) as f32 * w;
                        let y = |v: u32| h - v as f32 / top as f32 * h;
                        let at = |px_: f32, py: f32| bounds.origin + point(px(px_), px(py));
                        // Stretches deeper than the workers can take.
                        let mut i = 0;
                        while i < n {
                            if samples[i] > capacity {
                                let start = i;
                                while i < n && samples[i] > capacity {
                                    i += 1;
                                }
                                let x0 = x(start);
                                let x1 = x(i.min(n - 1));
                                window.paint_quad(fill(
                                    Bounds::new(at(x0, 0.), size(px((x1 - x0).max(2.)), px(h))),
                                    theme_yellow.opacity(0.1),
                                ));
                            } else {
                                i += 1;
                            }
                        }
                        // The middle grid line, dashed.
                        let mid = y(top / 2);
                        let mut dx = 0.;
                        while dx < w {
                            let mut dash = PathBuilder::stroke(px(1.));
                            dash.move_to(at(dx, mid));
                            dash.line_to(at((dx + 3.).min(w), mid));
                            if let Ok(path) = dash.build() {
                                window.paint_path(path, line);
                            }
                            dx += 6.;
                        }
                        let mut base = PathBuilder::stroke(px(1.));
                        base.move_to(at(0., h));
                        base.line_to(at(w, h));
                        if let Ok(path) = base.build() {
                            window.paint_path(path, line);
                        }
                        // The area and its edge.
                        let mut area = PathBuilder::fill();
                        area.move_to(at(0., h));
                        for (i, v) in samples.iter().enumerate() {
                            area.line_to(at(x(i), y(*v)));
                        }
                        area.line_to(at(w, h));
                        area.close();
                        if let Ok(path) = area.build() {
                            window.paint_path(path, violet.opacity(0.1));
                        }
                        let mut edge = PathBuilder::stroke(px(1.5));
                        edge.move_to(at(0., y(samples[0])));
                        for (i, v) in samples.iter().enumerate().skip(1) {
                            edge.line_to(at(x(i), y(*v)));
                        }
                        if let Ok(path) = edge.build() {
                            window.paint_path(path, violet);
                        }
                        let end = at(w, y(samples[n - 1]));
                        window.paint_quad(
                            fill(
                                Bounds::new(end - point(px(3.), px(3.)), size(px(6.), px(6.))),
                                violet,
                            )
                            .corner_radii(px(3.)),
                        );
                    },
                )
                .flex_1()
                .h(px(120.));
                v_flex()
                .id(child_id("depth".into()))
                .gap_2()
                .px_4()
                .pt_3()
                .pb_3()
                .border_t_1()
                .border_color(line)
                .role(Role::Image)
                .aria_label(format!(
                    "Queue depth over {} samples, peak {peak}, now {latest}, {capacity} workers",
                    self.depth.len()
                ))
                .child(div().text_label_small().text_color(quiet).child("QUEUE DEPTH"))
                .child(h_flex().gap_2().items_start().child(axis).child(plot))
                .child(
                    h_flex()
                        .pl(px(32.))
                        .justify_between()
                        .text_caption()
                        .text_color(quiet)
                        .child(if self.span_secs > 0 {
                            format!("{} ago", waited_words(self.span_secs))
                        } else {
                            "earlier".to_string()
                        })
                        .child("now"),
                )
            });

        v_flex()
            .id(self.id.clone())
            .escape_lets_go()
            .w_full()
            .max_w(px(780.))
            .rounded(radius_lg)
            .border_1()
            .border_color(line)
            .bg(fill_color)
            .text_color(ink)
            .text_body_large()
            .shadow(resting_shadow(cx))
            .child(header.on_key_down(into_queue))
            .child(stats)
            .child(
                h_flex()
                    .items_start()
                    .gap_4()
                    .px_4()
                    .py_3()
                    .child(queue)
                    .child(lanes)
                    .child(counters),
            )
            .children(chart)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_read_short_and_estimates_divide_by_workers() {
        assert_eq!(waited_words(40), "40s");
        assert_eq!(waited_words(180), "3m");
        assert_eq!(waited_words(3_900), "1h 5m");
        assert_eq!(expected_wait(0, 2, 60), Some(0));
        assert_eq!(expected_wait(5, 2, 60), Some(120));
        assert_eq!(expected_wait(3, 0, 60), None);
    }

    #[test]
    fn the_p95_wait_and_the_axis_top_round_sensibly() {
        assert_eq!(wait_p95(&[]), None);
        assert_eq!(wait_p95(&[5, 1, 9]), Some(9));
        let many: Vec<u32> = (1..=100).collect();
        assert_eq!(wait_p95(&many), Some(95));
        assert_eq!(axis_top(11), 12);
        assert_eq!(axis_top(1), 4);
        assert!(axis_top(23) >= 23);
    }
}
