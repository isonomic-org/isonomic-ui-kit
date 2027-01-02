// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Step trail: the steps an agent works through, as one quiet line.
//!
//! Finished steps show a check and their time. The step being worked on says
//! what it is doing, with a live timer, and opens into its sub-steps. A step
//! that needs a person waits with "Needs you", which opens Approve and
//! Decline. What comes next is faded, and a step that needs approval says so
//! before it is reached.
//!
//! A flat trail is a check-list in a quiet grey box: no raised card, no
//! thread between the steps, solid checks, under a "Steps" label. Under the
//! steps a trail can list what it found, each with its sources, and the
//! files it made.

use isonomic_ui::component::look::corner;
use isonomic_ui::component::spinner::Spinner;
use std::{
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, ThemeStyled as _,
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    h_flex, look, v_flex,
};
use isonomic_ui::{
    App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Task, Window,
    div, prelude::FluentBuilder as _, px, relative, white,
};

use crate::common::{pending_line, resting_shadow};

/// How often a running step's timer redraws.
const TICK: Duration = Duration::from_millis(500);
/// Sub-step lists longer than this fold around the one being worked on.
const FOLD_OVER: usize = 6;
/// How many sub-steps a folded list shows.
const FOLDED_ROWS: usize = 5;
/// Sub-step details longer than this keep their end.
const DETAIL_CHARS: usize = 22;

/// Where a step stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrailState {
    /// Finished.
    Done,
    /// Being worked on.
    Running,
    /// Still to come.
    Pending,
    /// Waiting for a person to approve it.
    Waiting,
    /// Stopped with an error.
    Failed,
    /// A person said no.
    Declined,
}

/// Where a sub-step stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubstepState {
    /// Finished.
    Done,
    /// Being worked on.
    Running,
    /// Still to come.
    Pending,
}

/// Something the agent did inside a step.
#[derive(Debug, Clone)]
pub struct TrailSubstep {
    title: SharedString,
    state: SubstepState,
    detail: Option<SharedString>,
}

impl TrailSubstep {
    /// Create a finished sub-step. Say what happened: "Found the stale rate".
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            state: SubstepState::Done,
            detail: None,
        }
    }

    /// Set where the sub-step stands.
    pub fn state(mut self, state: SubstepState) -> Self {
        self.state = state;
        self
    }

    /// Add a short fact on the right: a file, a count, a change.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// One step of the trail.
#[derive(Clone)]
pub struct TrailStep {
    id: SharedString,
    title: SharedString,
    state: TrailState,
    took: Option<Duration>,
    status: Option<SharedString>,
    started: Option<Instant>,
    /// A line of detail under the title, in any state.
    status_line: Option<SharedString>,
    gate: bool,
    ask: Option<SharedString>,
    icon: Option<IconName>,
    substeps: Vec<TrailSubstep>,
}

impl TrailStep {
    /// Create a step. Keep the id stable: opening and closing follow it.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            state: TrailState::Pending,
            took: None,
            status: None,
            started: None,
            status_line: None,
            gate: false,
            ask: None,
            icon: None,
            substeps: Vec::new(),
        }
    }

    /// Set where the step stands.
    pub fn state(mut self, state: TrailState) -> Self {
        self.state = state;
        self
    }

    /// Mark the step done, with how long it took.
    pub fn done(mut self, took: Duration) -> Self {
        self.state = TrailState::Done;
        self.took = Some(took);
        self
    }

    /// Mark the step running: what it does now, in one word, and when it
    /// started, for the live timer. Keep the same instant between renders.
    pub fn running(mut self, status: impl Into<SharedString>, started: Instant) -> Self {
        self.state = TrailState::Running;
        self.status = Some(status.into());
        self.started = Some(started);
        self
    }

    /// A one-line status under the title, such as where a plan stands on a
    /// step: "Use a USB drive or the local network". It shows in any state
    /// and starts no timer; a running step without [`Self::running`]'s start
    /// shows its marker and this line, and no elapsed time.
    pub fn status(mut self, line: impl Into<SharedString>) -> Self {
        self.status_line = Some(line.into());
        self
    }

    /// The elapsed time the step shows: only a running step with a start.
    fn elapsed(&self) -> Option<Duration> {
        self.started
            .filter(|_| self.state == TrailState::Running)
            .map(|at| at.elapsed())
    }

    /// Say the step needs approval before it runs.
    pub fn gate(mut self, gate: bool) -> Self {
        self.gate = gate;
        self
    }

    /// Say what a waiting step asks a person to approve.
    pub fn ask(mut self, ask: impl Into<SharedString>) -> Self {
        self.ask = Some(ask.into());
        self
    }

    /// Show the tool or system the step works in.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Add a sub-step.
    pub fn substep(mut self, substep: TrailSubstep) -> Self {
        self.substeps.push(substep);
        self
    }
}

/// Something the agent found, shown under "What it found".
#[derive(Debug, Clone, PartialEq)]
pub struct TrailFinding {
    text: SharedString,
    sources: Vec<SharedString>,
}

impl TrailFinding {
    /// Create a finding.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            sources: Vec::new(),
        }
    }

    /// Name a source it came from, shown as a chip after it.
    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        self.sources.push(source.into());
        self
    }
}

/// A file the agent made, shown under "Files it made".
#[derive(Debug, Clone, PartialEq)]
pub struct TrailFile {
    id: SharedString,
    name: SharedString,
    detail: Option<SharedString>,
}

impl TrailFile {
    /// Create a file row. The id comes back to `on_open_file`.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            detail: None,
        }
    }

    /// A short detail after the name, such as its size or kind.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// The section labels a flat trail draws.
pub const STEPS_LABEL: &str = "Steps";
/// The label above what the agent found.
pub const FOUND_LABEL: &str = "What it found";
/// The label above the files the agent made.
pub const FILES_LABEL: &str = "Files it made";

type StepHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// The steps an agent works through, with the one it is on opened up.
#[derive(IntoElement)]
pub struct StepTrail {
    id: ElementId,
    style: StyleRefinement,
    title: Option<SharedString>,
    agent: Option<SharedString>,
    steps: Vec<TrailStep>,
    on_approve: Option<StepHandler>,
    on_decline: Option<StepHandler>,
    writing: bool,
    flat: bool,
    findings: Vec<TrailFinding>,
    files: Vec<TrailFile>,
    on_open_file: Option<StepHandler>,
}

impl StepTrail {
    /// Create an empty trail.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: None,
            agent: None,
            steps: Vec::new(),
            on_approve: None,
            on_decline: None,
            writing: false,
            flat: false,
            findings: Vec::new(),
            files: Vec::new(),
            on_open_file: None,
        }
    }

    /// Draw the trail as a flat check-list: a quiet grey box with no
    /// shadow, no thread between steps, solid checks and section labels
    /// ("Steps", "What it found", "Files it made"). It fills the width it
    /// is given.
    pub fn flat(mut self, flat: bool) -> Self {
        self.flat = flat;
        self
    }

    /// Add something the agent found, under "What it found".
    pub fn finding(mut self, finding: TrailFinding) -> Self {
        self.findings.push(finding);
        self
    }

    /// Add a file the agent made, under "Files it made".
    pub fn file(mut self, file: TrailFile) -> Self {
        self.files.push(file);
        self
    }

    /// Run when a file under "Files it made" is clicked, with its id.
    pub fn on_open_file(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_file = Some(Rc::new(handler));
        self
    }

    /// Show a header with the task and how many steps are done.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Name who works on it, in the header.
    pub fn agent(mut self, agent: impl Into<SharedString>) -> Self {
        self.agent = Some(agent.into());
        self
    }

    /// Draw the trail while its input is still arriving: every title not
    /// known yet (empty) is a bar of its line's height, so the trail already
    /// has the size its text will give it. Nothing can be approved or
    /// declined until it is written.
    pub fn writing(mut self, writing: bool) -> Self {
        self.writing = writing;
        self
    }

    /// Add a step, in the order the agent walks them.
    pub fn step(mut self, step: TrailStep) -> Self {
        self.steps.push(step);
        self
    }

    /// Run when a waiting step is approved. With this or `on_decline`,
    /// "Needs you" opens Approve and Decline.
    pub fn on_approve(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_approve = Some(Rc::new(handler));
        self
    }

    /// Run when a waiting step is declined. Mark it declined in your data.
    pub fn on_decline(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decline = Some(Rc::new(handler));
        self
    }
}

impl Styled for StepTrail {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Default)]
struct TrailUi {
    /// Steps opened or closed by hand; the rest follow whether they run.
    opened: HashMap<SharedString, bool>,
    /// Steps whose long sub-step list is shown whole.
    unfolded: HashMap<SharedString, bool>,
    /// The waiting step whose answer row is open.
    answering: Option<SharedString>,
    ticker: Option<Task<()>>,
}

/// What a file row reads as to assistive technology: "Open close-note.md,
/// 4 KB".
fn file_words(name: &str, detail: Option<&SharedString>) -> String {
    match detail {
        Some(detail) => format!("Open {name}, {detail}"),
        None => format!("Open {name}"),
    }
}

/// A step's time in a few characters: "<1s", "8s", "1m 4s", "1h 2m".
fn took_words(duration: Duration) -> String {
    let secs = duration.as_secs();
    if secs == 0 {
        "<1s".into()
    } else if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m {}s", secs / 60, secs % 60)
    } else if secs < 86_400 {
        format!("{}h {}m", secs / 3600, secs % 3600 / 60)
    } else {
        format!("{}d {}h", secs / 86_400, secs % 86_400 / 3600)
    }
}

/// A long detail keeps its end, where the line number or count is.
fn detail_tail(detail: &str) -> String {
    let count = detail.chars().count();
    if count <= DETAIL_CHARS {
        detail.to_string()
    } else {
        let tail: String = detail.chars().skip(count - (DETAIL_CHARS - 1)).collect();
        format!("\u{2026}{tail}")
    }
}

/// Which sub-steps a folded list shows: `FOLDED_ROWS` around the running one,
/// as a range, with how many are hidden before and after.
fn fold_window(len: usize, running: Option<usize>) -> (usize, usize) {
    if len <= FOLD_OVER {
        return (0, len);
    }
    let focus = running.unwrap_or(len - 1);
    let start = focus.saturating_sub(FOLDED_ROWS / 2).min(len - FOLDED_ROWS);
    (start, start + FOLDED_ROWS)
}

impl RenderOnce for StepTrail {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let corner_sm = corner::sm(cx);
        let corner_md = corner::md(cx);
        let corner_full = corner::full(cx);
        let writing = self.writing;
        if writing {
            self.on_approve = None;
            self.on_decline = None;
        }
        let flat = self.flat;
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let accent = theme.blue;
        let active = crate::common::readable(accent, theme.background, cx);
        let warning = theme.warning;
        let danger = theme.danger;
        let radius = theme.radius;
        let radius_lg = theme.radius_lg;
        // "Needs you" keeps its amber tint and darkens it under the pointer.
        let (needs_hover, needs_held) =
            isonomic_ui::component::press_fills(warning.opacity(0.14), cx);
        let needs_look = ButtonCustomVariant::new(cx)
            .color(warning.opacity(0.7))
            .foreground(crate::common::readable(warning, fill.blend(needs_held), cx))
            .hover(needs_hover)
            .active(needs_held);

        let ui = window.use_keyed_state(self.id.clone(), cx, |_, _| TrailUi::default());
        let any_running = self
            .steps
            .iter()
            .any(|step| step.state == TrailState::Running && step.started.is_some());
        // Keep the running timer moving while something runs.
        ui.update(cx, |ui, cx| {
            if any_running && ui.ticker.is_none() {
                ui.ticker = Some(cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor().timer(TICK).await;
                        if this.update(cx, |_, cx| cx.notify()).is_err() {
                            break;
                        }
                    }
                }));
            } else if !any_running {
                ui.ticker = None;
            }
        });
        let (opened, unfolded, answering) = {
            let ui = ui.read(cx);
            (ui.opened.clone(), ui.unfolded.clone(), ui.answering.clone())
        };
        let can_answer = self.on_approve.is_some() || self.on_decline.is_some();
        let done = self
            .steps
            .iter()
            .filter(|step| step.state == TrailState::Done)
            .count();
        let total = self.steps.len();

        let header = self.title.clone().map(|title| {
            h_flex()
                .gap_2()
                .px_4()
                .pt_3()
                .pb_2()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_medium()
                        .child(pending_line(title, writing, 0.5)),
                )
                .children(self.agent.clone().map(|agent| {
                    h_flex()
                        .flex_none()
                        .gap_1()
                        .px_1p5()
                        .rounded(corner_sm)
                        .bg(chip)
                        .text_caption()
                        .text_color(quiet)
                        .child(Icon::new(IconName::Bot).xsmall())
                        .child(agent)
                }))
                .child(
                    div()
                        .flex_none()
                        .text_caption()
                        .text_color(quiet)
                        .child(format!("{done}/{total}")),
                )
        });

        let rows = self.steps.iter().enumerate().map(|(ix, step)| {
            let last = ix + 1 == total;
            let has_subs = !step.substeps.is_empty();
            let open = has_subs
                && opened
                    .get(&step.id)
                    .copied()
                    .unwrap_or(step.state == TrailState::Running);
            let to_come = matches!(step.state, TrailState::Pending | TrailState::Declined);

            let marker = {
                let ring = div()
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(corner_full);
                match step.state {
                    // Flat: a solid check with a white tick.
                    TrailState::Done if flat => ring
                        .bg(accent)
                        .child(Icon::new(IconName::Check).xsmall().text_color(white())),
                    TrailState::Done => ring
                        .bg(accent.opacity(0.16))
                        .child(Icon::new(IconName::Check).xsmall().text_color(accent)),
                    TrailState::Running => ring
                        .border_2()
                        .border_color(accent.opacity(0.3))
                        .child(Spinner::new().xsmall().color(accent)),
                    // Waiting on a person: a dashed amber ring, empty.
                    TrailState::Waiting => {
                        ring.border(px(1.5)).border_dashed().border_color(warning)
                    }
                    TrailState::Failed => ring
                        .bg(danger)
                        .child(Icon::new(IconName::Close).xsmall().text_color(fill)),
                    TrailState::Declined => {
                        ring.child(div().w(px(8.)).h(px(1.5)).rounded(corner_full).bg(quiet))
                    }
                    TrailState::Pending if step.gate => {
                        ring.border_1().border_color(warning).child(
                            div()
                                .size(px(6.))
                                .rounded(corner_full)
                                .bg(warning.opacity(0.5)),
                        )
                    }
                    TrailState::Pending => ring.border_1().border_color(line),
                }
            };
            // The thread: a piece above the marker joins the step before, and
            // a piece below runs on to the next one.
            let thread_color = |done: bool| if done { accent } else { line };
            let before_done = ix > 0 && self.steps[ix - 1].state == TrailState::Done;
            // A flat list has no thread: the marker sits centred on its row.
            let line_before = div()
                .w(px(2.))
                .h(px(if flat { 7. } else { 8. }))
                .when(ix > 0 && !flat, |this| this.bg(thread_color(before_done)));
            let line_after = div()
                .w(px(2.))
                .flex_1()
                .min_h(px(if flat { 0. } else { 8. }))
                .when(!last && !flat, |this| {
                    this.bg(thread_color(step.state == TrailState::Done))
                });

            let right: Option<isonomic_ui::AnyElement> = match step.state {
                TrailState::Done => step.took.map(|took| {
                    div()
                        .text_caption()
                        .text_color(quiet)
                        .child(took_words(took))
                        .into_any_element()
                }),
                TrailState::Running => Some(
                    h_flex()
                        .gap_1p5()
                        .text_caption()
                        .children(
                            step.status
                                .clone()
                                .map(|status| div().text_color(active).font_medium().child(status)),
                        )
                        .children(step.elapsed().map(|took| {
                            let key = format!("trail-elapsed-{}", step.id);
                            div()
                                .debug_selector(|| key)
                                .text_color(quiet)
                                .child(took_words(took))
                        }))
                        .into_any_element(),
                ),
                TrailState::Waiting if can_answer => {
                    let ui = ui.clone();
                    let id = step.id.clone();
                    Some(
                        Button::new(("trail-needs", ix))
                            .custom(needs_look)
                            .xsmall()
                            .label("Needs you")
                            .on_click(move |_, _, cx| {
                                ui.update(cx, |ui, cx| {
                                    ui.answering = if ui.answering.as_ref() == Some(&id) {
                                        None
                                    } else {
                                        Some(id.clone())
                                    };
                                    cx.notify();
                                })
                            })
                            .into_any_element(),
                    )
                }
                TrailState::Waiting => Some(tag("Needs you", warning).into_any_element()),
                TrailState::Failed => Some(tag("Failed", danger).into_any_element()),
                TrailState::Declined => Some(
                    div()
                        .text_caption()
                        .text_color(quiet)
                        .child("Declined")
                        .into_any_element(),
                ),
                TrailState::Pending if step.gate => {
                    Some(tag("Approval", warning).into_any_element())
                }
                TrailState::Pending => None,
            };

            let head = h_flex()
                .id(("trail-step", ix))
                .h(px(if flat { 30. } else { 32. }))
                .gap_2()
                .min_w_0()
                .flex_1()
                .when(has_subs, |this| {
                    let ui = ui.clone();
                    let id = step.id.clone();
                    let running = step.state == TrailState::Running;
                    this.cursor_pointer().on_click(move |_, _, cx| {
                        ui.update(cx, |ui, cx| {
                            let now = ui.opened.get(&id).copied().unwrap_or(running);
                            ui.opened.insert(id.clone(), !now);
                            cx.notify();
                        })
                    })
                })
                .children(step.icon.clone().map(|icon| {
                    Icon::new(icon).small().text_color(if to_come {
                        quiet.opacity(0.6)
                    } else {
                        ink
                    })
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .when(to_come, |this| this.text_color(quiet))
                        .when(step.state == TrailState::Declined, |this| {
                            this.line_through()
                        })
                        .when(step.state == TrailState::Running, |this| this.font_medium())
                        .when(step.state == TrailState::Failed, |this| {
                            this.text_color(danger)
                        })
                        .child(pending_line(step.title.clone(), writing, 0.6)),
                )
                .children(right.map(|right| div().flex_none().max_w(relative(0.4)).child(right)));

            let branch = quiet.opacity(0.35);
            let substeps = open.then(|| {
                let running_sub = step
                    .substeps
                    .iter()
                    .position(|sub| sub.state == SubstepState::Running);
                let whole = unfolded.get(&step.id).copied().unwrap_or(false);
                let (from, to) = if whole {
                    (0, step.substeps.len())
                } else {
                    fold_window(step.substeps.len(), running_sub)
                };
                let folds = step.substeps.len() > FOLD_OVER;
                let toggle = |label: String, key: (&'static str, usize)| {
                    let ui = ui.clone();
                    let id = step.id.clone();
                    h_flex()
                        .id(key)
                        .h(px(24.))
                        .gap_2()
                        .cursor_pointer()
                        .text_caption()
                        .text_color(quiet)
                        .hover(|style| style.text_color(ink))
                        .child(div().w(px(16.)))
                        .child(label)
                        .on_click(move |_, _, cx| {
                            ui.update(cx, |ui, cx| {
                                let now = ui.unfolded.get(&id).copied().unwrap_or(false);
                                ui.unfolded.insert(id.clone(), !now);
                                cx.notify();
                            })
                        })
                };
                v_flex()
                    // The branch leaves the main thread in a curve and comes
                    // back to it in another.
                    .child(branch_curve(true, branch))
                    .when(from > 0, |this| {
                        this.child(toggle(format!("+{from} earlier"), ("trail-earlier", ix)))
                    })
                    .children(step.substeps[from..to].iter().map(|sub| {
                        let dot = match sub.state {
                            SubstepState::Done => quiet.opacity(0.6),
                            SubstepState::Running => accent,
                            SubstepState::Pending => line,
                        };
                        h_flex()
                            .h(px(26.))
                            .gap_2()
                            .text_body()
                            // The branch: a line down through the sub-steps,
                            // each one a dot on it.
                            .child(
                                div()
                                    .relative()
                                    .w(px(16.))
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        div()
                                            .absolute()
                                            .top_0()
                                            .bottom_0()
                                            .left(px(7.5))
                                            .w(px(1.))
                                            .bg(branch),
                                    )
                                    .child(
                                        div()
                                            .size(px(7.))
                                            .rounded(corner_full)
                                            .border_1()
                                            .border_color(fill)
                                            .bg(dot),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(match sub.state {
                                        SubstepState::Running => ink,
                                        _ => quiet,
                                    })
                                    .child(pending_line(sub.title.clone(), writing, 0.5)),
                            )
                            .children(sub.detail.as_ref().map(|detail| {
                                div()
                                    .flex_none()
                                    .text_color(quiet)
                                    .child(detail_tail(detail))
                            }))
                    }))
                    .when(to < step.substeps.len(), |this| {
                        this.child(toggle(
                            format!("+{} more", step.substeps.len() - to),
                            ("trail-more", ix),
                        ))
                    })
                    .when(folds && whole, |this| {
                        this.child(toggle("Show fewer".into(), ("trail-fewer", ix)))
                    })
                    .child(branch_curve(false, branch))
            });

            let answer = (step.state == TrailState::Waiting
                && answering.as_ref() == Some(&step.id))
            .then(|| {
                let approve = self.on_approve.clone();
                let decline = self.on_decline.clone();
                let (approve_id, decline_id) = (step.id.clone(), step.id.clone());
                let (ui_a, ui_d) = (ui.clone(), ui.clone());
                v_flex()
                    .gap_2()
                    .my_1()
                    .p_2p5()
                    .rounded(radius)
                    .bg(warning.opacity(0.08))
                    .border_1()
                    .border_color(warning.opacity(0.3))
                    .children(step.ask.clone().map(|ask| div().text_caption().child(ask)))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                Button::new(("trail-approve", ix))
                                    .primary()
                                    .xsmall()
                                    .label("Approve")
                                    .on_click(move |_, window, cx| {
                                        ui_a.update(cx, |ui, cx| {
                                            ui.answering = None;
                                            cx.notify();
                                        });
                                        if let Some(handler) = &approve {
                                            handler(&approve_id, window, cx);
                                        }
                                    }),
                            )
                            .child(
                                Button::new(("trail-decline", ix))
                                    .outline()
                                    .xsmall()
                                    .label("Decline")
                                    .on_click(move |_, window, cx| {
                                        ui_d.update(cx, |ui, cx| {
                                            ui.answering = None;
                                            cx.notify();
                                        });
                                        if let Some(handler) = &decline {
                                            handler(&decline_id, window, cx);
                                        }
                                    }),
                            ),
                    )
            });

            h_flex()
                .items_stretch()
                .gap_2p5()
                .child(
                    v_flex()
                        .flex_none()
                        .items_center()
                        .w(px(16.))
                        .child(line_before)
                        .child(marker)
                        .child(line_after),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(head)
                        .children(step.status_line.clone().map(|status_line| {
                            let key = format!("trail-line-{}", step.id);
                            div()
                                .debug_selector(|| key)
                                .mt(px(-6.))
                                .mb_1()
                                .min_w_0()
                                // One line: a long status ends in an ellipsis.
                                .truncate()
                                .text_caption()
                                .text_color(match step.state {
                                    TrailState::Running => ink,
                                    TrailState::Failed => danger,
                                    TrailState::Declined => quiet.opacity(0.6),
                                    _ => quiet,
                                })
                                .child(status_line)
                        }))
                        .children(substeps)
                        .children(answer),
                )
        });

        let label = |words: &'static str| {
            div()
                .pt_2()
                .pb_1()
                .text_label_small()
                .text_color(quiet)
                .child(words)
        };
        let findings = (!self.findings.is_empty()).then(|| {
            v_flex()
                .px_4()
                .pb_2()
                .child(label(FOUND_LABEL))
                .children(self.findings.iter().map(|finding| {
                    h_flex()
                        .flex_wrap()
                        .items_center()
                        .gap_1p5()
                        .py_1()
                        .child(div().min_w_0().child(finding.text.clone()))
                        .children(finding.sources.iter().map(|source| {
                            h_flex()
                                .flex_none()
                                .h(px(20.))
                                .gap_1()
                                .px_1p5()
                                .rounded(corner_md)
                                .bg(if flat { fill } else { chip })
                                .text_caption()
                                .text_color(quiet)
                                .child(Icon::new(IconName::Globe).xsmall())
                                .child(source.clone())
                        }))
                }))
        });
        let open_file = self.on_open_file.clone();
        let mut file_rows = Vec::with_capacity(self.files.len());
        for (ix, file) in self.files.iter().enumerate() {
            let id = file.id.clone();
            // A file that opens is a button: Tab reaches it, and Enter or
            // Space opens it as a click does.
            let opens = open_file.clone().map(|open| {
                let focus = window
                    .use_keyed_state(
                        ElementId::NamedChild(
                            self.id.clone().into(),
                            format!("file-{}", file.id).into(),
                        ),
                        cx,
                        |_, cx| cx.focus_handle().tab_stop(true),
                    )
                    .read(cx)
                    .clone();
                let ring = focus.is_focused(window) && window.last_input_was_keyboard();
                (open, focus, ring)
            });
            file_rows.push(
                h_flex()
                    .id(("trail-file", ix))
                    .h(px(30.))
                    .gap_2()
                    .min_w_0()
                    .rounded(corner_md)
                    .child(Icon::new(IconName::File).small().text_color(quiet))
                    .child(div().flex_1().min_w_0().truncate().child(file.name.clone()))
                    .children(file.detail.clone().map(|detail| {
                        div()
                            .flex_none()
                            .text_caption()
                            .text_color(quiet)
                            .child(detail)
                    }))
                    .when_some(opens, |this, (open, focus, ring)| {
                        this.role(Role::Button)
                            .aria_label(file_words(&file.name, file.detail.as_ref()))
                            .track_focus(&focus)
                            .when(ring, |this| this.focus_ring_style(window, cx))
                            .cursor_pointer()
                            .on_click(move |_, window, cx| open(&id, window, cx))
                    }),
            );
        }
        let files = (!self.files.is_empty()).then(|| {
            v_flex()
                .px_4()
                .pb_2()
                .child(label(FILES_LABEL))
                .children(file_rows)
        });

        v_flex()
            .id(self.id.clone())
            .w_full()
            .when(!flat, |this| {
                this.max_w(px(420.)).bg(fill).shadow(resting_shadow(cx))
            })
            .when(flat, |this| this.bg(look::ink::wash(cx)))
            .rounded(radius_lg)
            .text_color(ink)
            .text_body_large()
            .line_height(relative(1.3))
            .children(header)
            .child(
                v_flex()
                    .px_4()
                    .pb_2()
                    .when(self.title.is_none() && !flat, |this| this.pt_2())
                    .when(flat, |this| this.child(label(STEPS_LABEL)))
                    .children(rows)
                    .when(total == 0, |this| {
                        this.child(div().py_2().text_color(quiet).child("No steps yet"))
                    }),
            )
            .children(findings)
            .children(files)
            .refine_style(&self.style)
    }
}

/// How far the sub-steps' line sits right of the main thread: half the
/// marker column, the gap to the content, and half the dot column.
const BRANCH_SHIFT: f32 = 8. + 10. + 7.5;

/// A short curve between the main thread and the sub-steps' line: out of the
/// thread at the top of the branch, back into it at the bottom.
fn branch_curve(out: bool, color: Hsla) -> impl IntoElement {
    isonomic_ui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let left = f32::from(bounds.left());
            let top = f32::from(bounds.top());
            let h = f32::from(bounds.size.height);
            let branch = left + 7.5;
            let rail = branch - BRANCH_SHIFT;
            let (a, b) = if out {
                ((rail, top), (branch, top + h))
            } else {
                ((branch, top), (rail, top + h))
            };
            let points: Vec<(f32, f32)> = (0..=16)
                .map(|i| {
                    let t = i as f32 / 16.;
                    let u = 1. - t;
                    // An S from one line to the other, upright at both ends.
                    let x = u * u * u * a.0
                        + 3. * u * u * t * a.0
                        + 3. * u * t * t * b.0
                        + t * t * t * b.0;
                    let y = a.1 + (b.1 - a.1) * t;
                    (x, y)
                })
                .collect();
            crate::common::wire_stroke(&points, 1., color, window);
        },
    )
    .w(px(16.))
    .h(px(10.))
}

/// A small tinted label.
fn tag(label: &'static str, color: Hsla) -> impl IntoElement {
    div()
        .px_1p5()
        .rounded(px(4.))
        .bg(color.opacity(0.14))
        .text_label_small()
        .text_color(color)
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_short() {
        assert_eq!(took_words(Duration::from_millis(300)), "<1s");
        assert_eq!(took_words(Duration::from_secs(8)), "8s");
        assert_eq!(took_words(Duration::from_secs(64)), "1m 4s");
        assert_eq!(took_words(Duration::from_secs(3720)), "1h 2m");
        assert_eq!(took_words(Duration::from_secs(273_600)), "3d 4h");
    }

    #[test]
    fn a_status_line_starts_no_timer() {
        let running = TrailStep::new("copy", "Copy the files")
            .state(TrailState::Running)
            .status("Use a USB drive or the local network");
        assert_eq!(
            running.status_line.as_deref(),
            Some("Use a USB drive or the local network")
        );
        assert_eq!(running.elapsed(), None);
        let done = TrailStep::new("plan", "Plan")
            .done(Duration::from_secs(3))
            .status("Three files to move");
        assert_eq!(done.status_line.as_deref(), Some("Three files to move"));
        assert_eq!(done.elapsed(), None);
        // The live timer is still the running start's.
        let timed = TrailStep::new("sync", "Sync").running("Copying", Instant::now());
        assert!(timed.elapsed().is_some());
        assert_eq!(timed.status_line, None);
    }

    #[test]
    fn long_details_keep_their_end() {
        assert_eq!(detail_tail("rates.csv:42"), "rates.csv:42");
        let long = detail_tail("ledgers/2026/march/receivables.csv:1284");
        assert!(long.ends_with("receivables.csv:1284"));
        assert_eq!(long.chars().count(), DETAIL_CHARS);
    }

    #[test]
    fn long_lists_fold_around_the_running_one() {
        assert_eq!(fold_window(4, Some(1)), (0, 4));
        assert_eq!(fold_window(12, Some(6)), (4, 9));
        assert_eq!(fold_window(12, Some(0)), (0, 5));
        assert_eq!(fold_window(12, None), (7, 12));
    }

    struct Page(bool);

    impl isonomic_ui::Render for Page {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut isonomic_ui::Context<Self>,
        ) -> impl IntoElement {
            div().w(px(480.)).child(
                StepTrail::new("flat")
                    .flat(self.0)
                    .step(TrailStep::new("a", "Pull bank lines").done(Duration::from_secs(8)))
                    .step(TrailStep::new("b", "Match payments").state(TrailState::Running))
                    .finding(TrailFinding::new("Rent was paid twice").source("Bank feed"))
                    .file(TrailFile::new("note", "close-note.md").detail("4 KB")),
            )
        }
    }

    #[test]
    fn findings_and_files_keep_what_they_are_given() {
        let finding = TrailFinding::new("Rent paid twice")
            .source("Bank feed")
            .source("Ledger");
        assert_eq!(finding.sources, ["Bank feed", "Ledger"]);
        let file = TrailFile::new("n", "note.md").detail("4 KB");
        assert_eq!(file.detail.as_deref(), Some("4 KB"));
        let trail = StepTrail::new("t").flat(true).finding(finding).file(file);
        assert!(trail.flat);
        assert_eq!((trail.findings.len(), trail.files.len()), (1, 1));
        assert_eq!(
            (STEPS_LABEL, FOUND_LABEL, FILES_LABEL),
            ("Steps", "What it found", "Files it made")
        );
    }

    struct Files(Rc<std::cell::RefCell<Vec<SharedString>>>);

    impl isonomic_ui::Render for Files {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut isonomic_ui::Context<Self>,
        ) -> impl IntoElement {
            let opened = self.0.clone();
            div().w(px(480.)).child(
                StepTrail::new("files")
                    .file(TrailFile::new("note", "close-note.md").detail("4 KB"))
                    .on_open_file(move |id, _, _| opened.borrow_mut().push(id.clone())),
            )
        }
    }

    #[test]
    fn a_file_row_reads_as_opening_the_file() {
        assert_eq!(
            file_words("close-note.md", Some(&"4 KB".into())),
            "Open close-note.md, 4 KB"
        );
        assert_eq!(file_words("a.md", None), "Open a.md");
    }

    #[isonomic_ui::test]
    fn tab_and_enter_open_a_file(cx: &mut isonomic_ui::TestAppContext) {
        cx.update(isonomic_ui::init);
        let opened = Rc::new(std::cell::RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let opened = opened.clone();
            move |_, _| Files(opened)
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|window, cx| window.focus_next(cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        for key in ["enter", "space"] {
            let keystroke = isonomic_ui::Keystroke::parse(key).unwrap();
            cx.simulate_event(isonomic_ui::KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            // A keyboard click lands on key up.
            cx.simulate_event(isonomic_ui::KeyUpEvent { keystroke });
        }
        assert_eq!(*opened.borrow(), ["note", "note"]);
    }

    #[isonomic_ui::test]
    fn a_flat_trail_draws_with_its_sections(cx: &mut isonomic_ui::TestAppContext) {
        cx.update(isonomic_ui::init);
        for flat in [true, false] {
            let (_, cx) = cx.add_window_view(|_, _| Page(flat));
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }
}
