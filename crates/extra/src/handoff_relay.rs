// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Handoff relay: a task passed from worker to worker, as a stepper over a live log.
//!
//! The header names the relay and the task on it, with the time and cost
//! so far; pressing the task steps to the next one. Under it the workers
//! stand in a row as steps joined by a line: the ones the task has passed
//! are done, the one on it now is lit, the rest wait. Pressing a later
//! worker, or dropping a dragged step on it, pushes the task on to it. The
//! log lists each handover with what went along and what got lost on the
//! way, with Add back on a lost item. A footer says who is on the task and
//! what it is doing, with Restart and Pause.

use std::rc::Rc;

use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::{self, corner};
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    App, AppContext as _, ElementId, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Render, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};

use crate::common::{EscapeLetsGoExt as _, KeyStopExt as _, Tone, resting_shadow};

/// A step's tile.
const TILE: f32 = 38.;
/// The width a step's column takes, for its name under the tile.
const STEP_W: f32 = 84.;

/// One worker of the relay.
#[derive(Debug, Clone)]
pub struct RelayWorker {
    id: SharedString,
    name: SharedString,
    model: Option<SharedString>,
    about: Option<SharedString>,
    cost: Option<f64>,
}

impl RelayWorker {
    /// Create a worker.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            about: None,
            cost: None,
        }
    }

    /// Name the model behind it.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Say what it is for, in a sentence.
    pub fn about(mut self, about: impl Into<SharedString>) -> Self {
        self.about = Some(about.into());
        self
    }

    /// Say what it has cost so far, in dollars.
    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = Some(cost);
        self
    }
}

/// Where a task stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayTaskStatus {
    /// Not picked up yet.
    Todo,
    /// A worker is on it.
    Working,
    /// Through the relay and fine.
    Done,
    /// Through, but someone should look.
    Warning,
}

/// A task that travels down the relay.
#[derive(Clone)]
pub struct RelayTask {
    id: SharedString,
    title: SharedString,
    icon: Option<IconName>,
    status: RelayTaskStatus,
    worker: Option<SharedString>,
    note: Option<SharedString>,
}

impl RelayTask {
    /// Create a task that waits to be picked up.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            status: RelayTaskStatus::Todo,
            worker: None,
            note: None,
        }
    }

    /// Show a mark before the title.
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Set where it stands.
    pub fn status(mut self, status: RelayTaskStatus) -> Self {
        self.status = status;
        self
    }

    /// Say which worker is on it, and what it is doing in a word.
    pub fn with(mut self, worker: impl Into<SharedString>, note: impl Into<SharedString>) -> Self {
        self.status = RelayTaskStatus::Working;
        self.worker = Some(worker.into());
        self.note = Some(note.into());
        self
    }

    /// The task's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

/// What kind of thing went along.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    /// A file.
    File,
    /// A source looked at.
    Source,
    /// A fact found.
    Fact,
    /// A decision taken.
    Decision,
    /// Anything else.
    Note,
}

/// One thing handed over, or lost on the way.
#[derive(Debug, Clone)]
pub struct HandoffItem {
    id: SharedString,
    label: SharedString,
    kind: ItemKind,
    lost: Option<SharedString>,
}

impl HandoffItem {
    /// Create an item that went along.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: ItemKind::Note,
            lost: None,
        }
    }

    /// Say what kind of thing it is.
    pub fn kind(mut self, kind: ItemKind) -> Self {
        self.kind = kind;
        self
    }

    /// Mark it lost on the way, and why.
    pub fn lost(mut self, why: impl Into<SharedString>) -> Self {
        self.lost = Some(why.into());
        self
    }

    /// The item's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

/// One handover from a worker to another.
#[derive(Debug, Clone)]
pub struct Handoff {
    id: SharedString,
    from: SharedString,
    to: SharedString,
    task: SharedString,
    items: Vec<HandoffItem>,
}

impl Handoff {
    /// Create a handover of `task` from one worker to another.
    pub fn new(
        id: impl Into<SharedString>,
        from: impl Into<SharedString>,
        to: impl Into<SharedString>,
        task: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            to: to.into(),
            task: task.into(),
            items: Vec::new(),
        }
    }

    /// Add something that went along, or was lost.
    pub fn item(mut self, item: HandoffItem) -> Self {
        self.items.push(item);
        self
    }

    /// Mark a lost item as passed on after all.
    pub fn restore(mut self, item: &str) -> Self {
        for found in self
            .items
            .iter_mut()
            .filter(|found| found.id.as_ref() == item)
        {
            found.lost = None;
        }
        self
    }

    /// The handover's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

type AssignHandler = Rc<dyn Fn(&SharedString, &SharedString, &mut Window, &mut App)>;
type RestoreHandler = Rc<dyn Fn(&SharedString, &SharedString, &mut Window, &mut App)>;
type PauseHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type RestartHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Workers as steps over a live log of what each handed to the next.
#[derive(IntoElement)]
pub struct HandoffRelay {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    elapsed: Option<SharedString>,
    workers: Vec<RelayWorker>,
    tasks: Vec<RelayTask>,
    handoffs: Vec<Handoff>,
    paused: bool,
    on_assign: Option<AssignHandler>,
    on_restore: Option<RestoreHandler>,
    on_pause: Option<PauseHandler>,
    on_restart: Option<RestartHandler>,
}

impl HandoffRelay {
    /// Create an empty relay.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Handoff relay".into(),
            elapsed: None,
            workers: Vec::new(),
            tasks: Vec::new(),
            handoffs: Vec::new(),
            paused: false,
            on_assign: None,
            on_restore: None,
            on_pause: None,
            on_restart: None,
        }
    }

    /// Set the heading.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// How long the relay has run, as written, such as "1.3s".
    pub fn elapsed(mut self, elapsed: impl Into<SharedString>) -> Self {
        self.elapsed = Some(elapsed.into());
        self
    }

    /// Add a worker, in relay order.
    pub fn worker(mut self, worker: RelayWorker) -> Self {
        self.workers.push(worker);
        self
    }

    /// Add a task.
    pub fn task(mut self, task: RelayTask) -> Self {
        self.tasks.push(task);
        self
    }

    /// Add a handover, oldest first.
    pub fn handoff(mut self, handoff: Handoff) -> Self {
        self.handoffs.push(handoff);
        self
    }

    /// Whether the relay is paused. Pair it with `on_pause`.
    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }

    /// Run when a task is pushed on to a later worker: `(task, worker)`.
    /// Tasks only move down the relay, never back.
    pub fn on_assign(
        mut self,
        handler: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_assign = Some(Rc::new(handler));
        self
    }

    /// Offer "Add back" on lost items: `(handoff, item)`.
    pub fn on_restore(
        mut self,
        handler: impl Fn(&SharedString, &SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_restore = Some(Rc::new(handler));
        self
    }

    /// Run when Pause or Resume is pressed, with whether it is now paused.
    pub fn on_pause(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_pause = Some(Rc::new(handler));
        self
    }

    /// Run when Restart is pressed. Without it there is no Restart button.
    pub fn on_restart(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_restart = Some(Rc::new(handler));
        self
    }
}

impl Styled for HandoffRelay {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What a dragged task carries.
#[derive(Clone)]
struct DraggedTask {
    task: SharedString,
    title: SharedString,
    /// The step it is at; it may go to workers after this one.
    column: usize,
}

impl Render for DraggedTask {
    fn render(&mut self, _: &mut Window, cx: &mut isonomic_ui::Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_3()
            .py_1p5()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_body()
            .text_color(theme.foreground)
            .shadow_md()
            .child(self.title.clone())
    }
}

/// Which step a task is at: the worker on it, or past the last handover.
fn task_step(workers: &[RelayWorker], handoffs: &[Handoff], task: &RelayTask) -> Option<usize> {
    if let Some(worker) = &task.worker {
        return workers.iter().position(|w| &w.id == worker);
    }
    let last = handoffs
        .iter()
        .filter(|h| h.task == task.id)
        .filter_map(|h| workers.iter().position(|w| w.id == h.to))
        .max();
    match task.status {
        RelayTaskStatus::Done | RelayTaskStatus::Warning => Some(workers.len()),
        _ => last,
    }
}

/// Write a dollar sum short: "<$0.01", "$1.89".
fn cost_words(dollars: f64) -> String {
    if dollars < 0.01 {
        "<$0.01".into()
    } else {
        format!("${dollars:.2}")
    }
}

/// The carried items in a line: "brief.md, 12 sources".
fn carried_line(items: &[HandoffItem]) -> String {
    items
        .iter()
        .filter(|item| item.lost.is_none())
        .map(|item| item.label.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn kind_icon(kind: ItemKind) -> IconName {
    match kind {
        ItemKind::File => IconName::File,
        ItemKind::Source => IconName::BookOpen,
        ItemKind::Fact => IconName::Info,
        ItemKind::Decision => IconName::Check,
        ItemKind::Note => IconName::FileText,
    }
}

impl RenderOnce for HandoffRelay {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = window.use_keyed_state((self.id.clone(), "task"), cx, |_, _| 0usize);
        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let fill = theme.background;
        let line = theme.border;
        let chip = theme.muted;
        let radius_lg = theme.radius_lg;
        let warning = theme.warning;
        let info = Tone::Info.color(cx);
        let success = Tone::Success.color(cx);
        let child_id = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());

        // The task shown: the one picked, or the first a worker is on.
        let first_live = self
            .tasks
            .iter()
            .position(|t| t.worker.is_some())
            .unwrap_or(0);
        let at = shown.read(cx).checked_sub(1).unwrap_or(first_live);
        let at = at.min(self.tasks.len().saturating_sub(1));
        let task = self.tasks.get(at);
        let step = task.and_then(|t| task_step(&self.workers, &self.handoffs, t));
        let cost: f64 = self.workers.iter().filter_map(|w| w.cost).sum();

        let header = h_flex()
            .items_start()
            .gap_3()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_medium().child(self.title.clone()))
                    .children(task.map(|task| {
                        let shown = shown.clone();
                        let count = self.tasks.len();
                        h_flex()
                            .id(child_id("next-task".into()))
                            .gap_1()
                            .self_start()
                            .px_1()
                            .ml(px(-4.))
                            .rounded(corner::sm(cx))
                            .cursor_pointer()
                            .press_tint(cx)
                            .key_stop_inside(cx)
                            .role(Role::Button)
                            .aria_label(format!(
                                "Task {} of {count}: {}. Show the next task",
                                at + 1,
                                task.title
                            ))
                            .text_color(quiet)
                            .on_click({
                                let shown = shown.clone();
                                move |_, _, cx| {
                                    shown.update(cx, |shown, cx| {
                                        *shown = (at + 1) % count + 1;
                                        cx.notify();
                                    })
                                }
                            })
                            // Down and Up step through the tasks; Escape goes
                            // back to the one a worker is on.
                            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                                if event.keystroke.modifiers.modified() {
                                    return;
                                }
                                let next = match event.keystroke.key.as_str() {
                                    "down" | "right" => Some((at + 1) % count + 1),
                                    "up" | "left" => Some((at + count - 1) % count + 1),
                                    "escape" if *shown.read(cx) != 0 => Some(0),
                                    _ => None,
                                };
                                if let Some(next) = next {
                                    shown.update(cx, |shown, cx| {
                                        *shown = next;
                                        cx.notify();
                                    });
                                    cx.stop_propagation();
                                }
                            })
                            .child(div().truncate().child(task.title.clone()))
                            .when(count > 1, |this| {
                                this.child(
                                    div()
                                        .flex_none()
                                        .text_caption()
                                        .child(format!("{} of {count}", at + 1)),
                                )
                            })
                    })),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_3()
                    .text_color(quiet)
                    .children(self.elapsed.clone())
                    .child(cost_words(cost)),
            );

        // The workers as steps.
        let count = self.workers.len();
        let columns: Vec<_> = self
            .workers
            .iter()
            .enumerate()
            .map(|(ix, worker)| {
                let done = step.is_some_and(|s| ix < s);
                let current = step == Some(ix);
                let later = step.is_some_and(|s| ix > s && s < count);
                let can_push = later && self.on_assign.is_some();
                let assign = self.on_assign.clone();
                let drop_assign = self.on_assign.clone();
                let (tid, wid) = (
                    task.map(|t| t.id.clone()).unwrap_or_default(),
                    worker.id.clone(),
                );
                let drop_worker = worker.id.clone();
                let tile = div()
                    .id(child_id(format!("step-{}", worker.id)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(TILE))
                    .rounded(corner::container(cx))
                    .border_1()
                    .border_color(if current { info.opacity(0.5) } else { line })
                    .bg(if current { fill } else { chip.opacity(0.5) })
                    .when(current, |this| this.shadow(resting_shadow(cx)))
                    .text_color(if current {
                        info
                    } else if done {
                        success
                    } else {
                        quiet.opacity(0.5)
                    })
                    // A step of the relay; it is a button only where the
                    // task can be handed on to it.
                    .role(Role::Group)
                    .aria_label(format!(
                        "{}{}",
                        worker.name,
                        if done {
                            ", done"
                        } else if current {
                            ", working"
                        } else {
                            ", waiting"
                        }
                    ))
                    .when(can_push, |this| {
                        this.cursor_pointer()
                            .press_tint_on(chip.opacity(0.5), cx)
                            .key_stop(cx)
                            .role(Role::Button)
                            .aria_label(format!("Hand the task on to {}", worker.name))
                            .on_click(move |_, window, cx| {
                                if let Some(assign) = &assign {
                                    assign(&tid, &wid, window, cx);
                                }
                            })
                    })
                    .drag_over::<DraggedTask>(move |style, dragged, _, _| {
                        if ix > dragged.column {
                            style.border_color(info)
                        } else {
                            style
                        }
                    })
                    .on_drop(move |dragged: &DraggedTask, window, cx| {
                        if ix > dragged.column
                            && let Some(assign) = &drop_assign
                        {
                            assign(&dragged.task, &drop_worker, window, cx);
                        }
                    })
                    .when(current, |this| {
                        let dragged = DraggedTask {
                            task: task.map(|t| t.id.clone()).unwrap_or_default(),
                            title: task.map(|t| t.title.clone()).unwrap_or_default(),
                            column: ix,
                        };
                        this.on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
                    })
                    .child(Icon::new(if done { IconName::Check } else { IconName::Bot }).small());
                let column = v_flex()
                    .w(px(STEP_W))
                    .flex_none()
                    .items_center()
                    .gap_1()
                    .child(tile)
                    .child(
                        div()
                            .text_color(if current || done {
                                ink
                            } else {
                                fill.blend(look::ink::muted(cx))
                            })
                            .child(worker.name.clone()),
                    )
                    .children(worker.model.clone().map(|m| {
                        div()
                            .text_caption()
                            .text_color(if current || done {
                                quiet
                            } else {
                                crate::common::readable(quiet.opacity(0.5), fill, cx)
                            })
                            .truncate()
                            .child(m)
                    }));
                (column, done)
            })
            .collect();
        let mut steps = h_flex().items_start().justify_center();
        for (ix, (column, done)) in columns.into_iter().enumerate() {
            if ix > 0 {
                // The line runs from tile to tile, a hair short of each, over
                // the room the names leave around them.
                steps = steps.child(
                    div()
                        .flex_1()
                        .min_w(px(12.))
                        .mx(px(-(STEP_W - TILE) / 2. + 4.))
                        .mt(px(TILE / 2.))
                        .h(px(1.))
                        .bg(if done {
                            success.opacity(0.5)
                        } else {
                            look::ink::faint_mark(cx).opacity(0.6)
                        }),
                );
            }
            steps = steps.child(column);
        }

        // The log.
        let task_id = task.map(|t| t.id.clone());
        let entries: Vec<&Handoff> = self
            .handoffs
            .iter()
            .filter(|h| Some(&h.task) == task_id.as_ref())
            .collect();
        let name_of = |id: &SharedString| {
            self.workers
                .iter()
                .find(|w| &w.id == id)
                .map(|w| w.name.clone())
                .unwrap_or_else(|| id.clone())
        };
        let row =
            |icon: IconName, color: isonomic_ui::Hsla, text: String, aside: Option<String>| {
                h_flex()
                    .gap_2p5()
                    .min_h(px(30.))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(20.))
                            .rounded(corner::sm(cx))
                            .bg(chip)
                            .child(Icon::new(icon).xsmall().text_color(color)),
                    )
                    .child(div().flex_1().min_w_0().child(text))
                    .children(
                        aside.map(|a| div().flex_none().text_caption().text_color(quiet).child(a)),
                    )
            };
        let log = v_flex()
            .gap_0p5()
            .when_some(task, |this, task| {
                this.child(row(
                    IconName::Play,
                    info,
                    format!("Started on {}", task.title),
                    None,
                ))
            })
            .children(entries.iter().map(|h| {
                let carried = carried_line(&h.items);
                v_flex()
                    .child(row(
                        IconName::ArrowRight,
                        quiet,
                        format!(
                            "{} handed to {}{}",
                            name_of(&h.from),
                            name_of(&h.to),
                            if carried.is_empty() {
                                String::new()
                            } else {
                                format!(": {carried}")
                            }
                        ),
                        None,
                    ))
                    .children(h.items.iter().filter(|i| i.lost.is_some()).map(|item| {
                        let restore = self.on_restore.clone();
                        let (hid, iid) = (h.id.clone(), item.id.clone());
                        h_flex()
                            .pl(px(30.))
                            .gap_2()
                            .min_h(px(28.))
                            .text_caption()
                            .child(Icon::new(kind_icon(item.kind)).xsmall().text_color(warning))
                            .child(div().flex_1().min_w_0().text_color(warning).child(format!(
                                "Lost: {} \u{2013} {}",
                                item.label,
                                item.lost.clone().unwrap_or_default()
                            )))
                            .when(restore.is_some(), |this| {
                                this.child(
                                    Button::new(child_id(format!("restore-{}-{}", h.id, item.id)))
                                        .xsmall()
                                        .ghost()
                                        .label("Add back")
                                        .accessibility_label(format!("Add back {}", item.label))
                                        .on_click(move |_, window, cx| {
                                            if let Some(restore) = &restore {
                                                restore(&hid, &iid, window, cx);
                                            }
                                        }),
                                )
                            })
                    }))
            }))
            .when_some(
                task.filter(|t| t.status != RelayTaskStatus::Todo),
                |this, task| {
                    let (icon, color, text) = match task.status {
                        RelayTaskStatus::Working => (
                            IconName::LoaderCircle,
                            info,
                            format!(
                                "{}: {}",
                                task.worker.as_ref().map(&name_of).unwrap_or_default(),
                                task.note.clone().unwrap_or_default()
                            ),
                        ),
                        RelayTaskStatus::Warning => (
                            IconName::TriangleAlert,
                            warning,
                            "Through, needs a look".into(),
                        ),
                        _ => (IconName::CircleCheck, success, "Through the relay".into()),
                    };
                    this.child(row(icon, color, text, None))
                },
            )
            .when(task.is_none(), |this| {
                this.child(div().text_color(quiet).child("No tasks yet"))
            });

        // The footer.
        let on_task = task.and_then(|t| t.worker.as_ref()).map(&name_of);
        let footer = h_flex()
            .gap_2()
            .px_4()
            .py_2p5()
            .border_t_1()
            .border_color(line)
            .child(Icon::new(IconName::Bot).xsmall().text_color(info))
            .child(div().flex_1().min_w_0().truncate().text_color(quiet).child(
                match (&on_task, task) {
                    (Some(name), Some(task)) => format!(
                        "{name} \u{b7} {}",
                        task.note.clone().unwrap_or_else(|| "working".into())
                    ),
                    _ => "Nobody is on it".into(),
                },
            ))
            .children(self.on_restart.clone().map(|restart| {
                Button::new(child_id("restart".into()))
                    .ghost()
                    .small()
                    .icon(IconName::RotateCw)
                    .accessibility_label("Restart the relay")
                    .on_click(move |_, window, cx| restart(window, cx))
            }))
            .child({
                let on_pause = self.on_pause.clone();
                let paused = self.paused;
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
                        "Resume the relay"
                    } else {
                        "Pause the relay"
                    })
                    .on_click(move |_, window, cx| {
                        if let Some(handler) = &on_pause {
                            handler(!paused, window, cx);
                        }
                    })
            });

        v_flex()
            .id(self.id.clone())
            .escape_lets_go()
            .w_full()
            .max_w(px(460.))
            .rounded(radius_lg)
            .bg(fill)
            .text_color(ink)
            .text_body()
            .shadow(resting_shadow(cx))
            .child(v_flex().gap_5().p_4().child(header).child(steps))
            .child(
                div()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(line)
                    .min_h(px(140.))
                    .child(log),
            )
            .child(footer)
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workers() -> Vec<RelayWorker> {
        vec![
            RelayWorker::new("a", "A"),
            RelayWorker::new("b", "B"),
            RelayWorker::new("c", "C"),
        ]
    }

    #[test]
    fn the_line_leaves_out_what_was_lost() {
        let items = [
            HandoffItem::new("1", "brief.md"),
            HandoffItem::new("2", "Old rates").lost("Not in the export"),
            HandoffItem::new("3", "12 sources"),
        ];
        assert_eq!(carried_line(&items), "brief.md, 12 sources");
        let handoff = items
            .into_iter()
            .fold(Handoff::new("h", "a", "b", "t"), Handoff::item)
            .restore("2");
        assert_eq!(
            carried_line(&handoff.items),
            "brief.md, Old rates, 12 sources"
        );
    }

    #[test]
    fn a_task_stands_at_its_worker_or_past_its_last_handover() {
        let workers = workers();
        let handoffs = [Handoff::new("1", "a", "b", "t")];
        let on = RelayTask::new("t", "T").with("b", "Drafting");
        assert_eq!(task_step(&workers, &handoffs, &on), Some(1));
        let waiting = RelayTask::new("t", "T");
        assert_eq!(task_step(&workers, &handoffs, &waiting), Some(1));
        let done = RelayTask::new("t", "T").status(RelayTaskStatus::Done);
        assert_eq!(task_step(&workers, &handoffs, &done), Some(3));
        assert_eq!(cost_words(0.004), "<$0.01");
        assert_eq!(cost_words(1.889), "$1.89");
    }
}
