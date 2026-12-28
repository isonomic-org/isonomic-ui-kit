// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Handoff swimlanes: who does what in an agent run and where work changes
//! hands. A lane per person, agent and tool, handoffs as arrows, approvals
//! as diamonds that can be approved in place.

use std::{cell::Cell, rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ElementId, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, canvas, div, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _,
    px,
};

use crate::common::{dashed_wire, panel, pixel_mark, round_corners, wire_light, wire_stroke};

type TaskHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type SelectHandler = Rc<dyn Fn(Option<&SharedString>, &mut Window, &mut App)>;

/// Width of the lane names, and of the marks alone on narrow screens.
const NAMES_W: f32 = 156.;
const MARKS_W: f32 = 48.;
/// Below this width the lanes show only their marks.
const NARROW: f32 = 520.;
/// A box's narrowest and widest, and the gaps between columns.
const BOX_MIN: f32 = 84.;
const BOX_MAX: f32 = 168.;
const GAP_MIN: f32 = 16.;
const GAP: f32 = 30.;
const BOX_H: f32 = 40.;
const DIAMOND: f32 = 26.;
const CIRCLE: f32 = 18.;
/// The width of a column that holds only markers: a start, an end or an approval.
const MARK_COL: f32 = 28.;
/// The space between a marker and the name under it.
const LABEL_GAP: f32 = 2.;
/// The height of an approval's name tag: a caption line in a hairline border.
const GATE_LABEL_H: f32 = 18.;
/// The height of a start's or an end's name: one caption line.
const MARK_LABEL_H: f32 = 16.;
/// The widest a start's or an end's name may run before it is cut short.
const MARK_LABEL_W: f32 = 96.;
const PAD: f32 = 16.;

/// Who a lane is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LaneKind {
    /// The full pixel mark, in ink.
    Person,
    /// Its own pixel mark in its colour.
    #[default]
    Agent,
    /// A grey mark.
    Tool,
}

/// One row: a person, an agent or a tool.
#[derive(Clone, Debug)]
pub struct SwimLane {
    id: SharedString,
    name: SharedString,
    kind: LaneKind,
    role: Option<SharedString>,
    color: Option<Hsla>,
    description: Option<SharedString>,
}

impl SwimLane {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: LaneKind::Agent,
            role: None,
            color: None,
            description: None,
        }
    }

    pub fn kind(mut self, kind: LaneKind) -> Self {
        self.kind = kind;
        self
    }

    /// What it does, under its name.
    pub fn role(mut self, role: impl Into<SharedString>) -> Self {
        self.role = Some(role.into());
        self
    }

    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// More about it, in its card.
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }
}

/// Where a task is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TaskStatus {
    #[default]
    Queued,
    Active,
    Waiting,
    Done,
    Failed,
    Skipped,
}

impl TaskStatus {
    fn words(self) -> &'static str {
        match self {
            TaskStatus::Queued => "Queued",
            TaskStatus::Active => "Running",
            TaskStatus::Waiting => "Waiting",
            TaskStatus::Done => "Done",
            TaskStatus::Failed => "Failed",
            TaskStatus::Skipped => "Skipped",
        }
    }
}

/// What a task is drawn as.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TaskKind {
    /// A box.
    #[default]
    Task,
    /// An approval diamond.
    Gate,
    /// The run's start circle.
    Start,
    /// The run's end circle.
    End,
}

/// Something that happens, in one lane.
#[derive(Clone, Debug)]
pub struct SwimTask {
    id: SharedString,
    lane: SharedString,
    title: SharedString,
    status: TaskStatus,
    kind: TaskKind,
    after: Option<Vec<SharedString>>,
    duration: Option<SharedString>,
    detail: Option<SharedString>,
}

impl SwimTask {
    pub fn new(
        id: impl Into<SharedString>,
        lane: impl Into<SharedString>,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            lane: lane.into(),
            title: title.into(),
            status: TaskStatus::Queued,
            kind: TaskKind::Task,
            after: None,
            duration: None,
            detail: None,
        }
    }

    pub fn status(mut self, status: TaskStatus) -> Self {
        self.status = status;
        self
    }

    pub fn kind(mut self, kind: TaskKind) -> Self {
        self.kind = kind;
        self
    }

    /// The tasks that hand over to this one. By default the one before it
    /// in the list; an empty list starts a new branch.
    pub fn after(mut self, after: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.after = Some(after.into_iter().map(Into::into).collect());
        self
    }

    pub fn duration(mut self, duration: impl Into<SharedString>) -> Self {
        self.duration = Some(duration.into());
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// A task resolved to its lane, its column and who hands over to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// Index into the tasks given.
    pub source: usize,
    pub lane: usize,
    pub col: usize,
    /// Indices into the placed tasks.
    pub from: Vec<usize>,
}

/// Leave out tasks in lanes that don't exist, repeated ids and handovers
/// from ids that don't exist or come later (which cuts loops), and give each
/// task its column: one past the furthest task that hands over to it.
pub fn place(lanes: &[SwimLane], tasks: &[SwimTask]) -> Vec<Placed> {
    let mut placed: Vec<Placed> = Vec::new();
    let mut ids: Vec<&SharedString> = Vec::new();
    for (source, task) in tasks.iter().enumerate() {
        let Some(lane) = lanes.iter().position(|l| l.id == task.lane) else {
            continue;
        };
        if ids.contains(&&task.id) {
            continue;
        }
        let from: Vec<usize> = match &task.after {
            None => placed.len().checked_sub(1).into_iter().collect(),
            Some(after) => {
                let mut from = Vec::new();
                for id in after {
                    if let Some(ix) = ids.iter().position(|i| *i == id)
                        && !from.contains(&ix)
                    {
                        from.push(ix);
                    }
                }
                from
            }
        };
        let col = from.iter().map(|f| placed[*f].col + 1).max().unwrap_or(0);
        ids.push(&task.id);
        placed.push(Placed {
            source,
            lane,
            col,
            from,
        });
    }
    // Two tasks in one lane and column move apart.
    for i in 0..placed.len() {
        while placed[..i]
            .iter()
            .any(|p| p.lane == placed[i].lane && p.col == placed[i].col)
        {
            let bump = placed[i].col + 1;
            placed[i].col = bump;
        }
        // Keep every handover pointing forward after a bump.
        let col = placed[i].col;
        for j in i + 1..placed.len() {
            if placed[j].from.contains(&i) && placed[j].col <= col {
                placed[j].col = col + 1;
            }
        }
    }
    placed
}

/// The run's state as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    NotStarted,
    Running,
    Waiting,
    Done,
    Failed,
}

impl RunState {
    pub fn words(self) -> &'static str {
        match self {
            RunState::NotStarted => "Not started",
            RunState::Running => "Running",
            RunState::Waiting => "Waiting for you",
            RunState::Done => "Done",
            RunState::Failed => "Failed",
        }
    }
}

/// A failed task whose work was handed on no longer fails the run.
pub fn run_state(tasks: &[SwimTask], placed: &[Placed]) -> RunState {
    let status = |p: &Placed| tasks[p.source].status;
    let handed_on = |ix: usize| placed.iter().any(|p| p.from.contains(&ix));
    if placed
        .iter()
        .enumerate()
        .any(|(ix, p)| status(p) == TaskStatus::Failed && !handed_on(ix))
    {
        return RunState::Failed;
    }
    if placed.iter().any(|p| status(p) == TaskStatus::Waiting) {
        return RunState::Waiting;
    }
    if placed.iter().any(|p| status(p) == TaskStatus::Active) {
        return RunState::Running;
    }
    let settled = |s: TaskStatus| {
        matches!(
            s,
            TaskStatus::Done | TaskStatus::Skipped | TaskStatus::Failed
        )
    };
    let real: Vec<&Placed> = placed
        .iter()
        .filter(|p| !matches!(tasks[p.source].kind, TaskKind::Start | TaskKind::End))
        .collect();
    if !real.is_empty() && real.iter().all(|p| settled(status(p))) {
        return RunState::Done;
    }
    if real.iter().any(|p| settled(status(p))) {
        return RunState::Running;
    }
    RunState::NotStarted
}

/// Columns' left edges and the box width for the room there is.
pub fn columns(cols: usize, room: f32) -> (Vec<f32>, f32) {
    if cols == 0 {
        return (Vec::new(), BOX_MAX);
    }
    let n = cols as f32;
    let gap_room = (n - 1.).max(0.) * GAP;
    let mut w = ((room - gap_room) / n).clamp(BOX_MIN, BOX_MAX);
    let mut gap = if n > 1. {
        ((room - w * n) / (n - 1.)).max(GAP_MIN)
    } else {
        0.
    };
    if w * n + gap * (n - 1.) > room {
        gap = GAP_MIN;
        w = ((room - gap * (n - 1.)) / n).max(24.);
    }
    let used = w * n + gap * (n - 1.);
    let start = ((room - used) / 2.)
        .max(0.)
        .min(if n > 1. { 0. } else { room });
    ((0..cols).map(|c| start + c as f32 * (w + gap)).collect(), w)
}

/// How tall a marker stands with its name under it; a box is not a marker.
fn marker_stack(kind: TaskKind, labeled: bool) -> f32 {
    let (size, label) = match kind {
        TaskKind::Task => return 0.,
        TaskKind::Gate => (DIAMOND, GATE_LABEL_H),
        TaskKind::Start | TaskKind::End => (CIRCLE, MARK_LABEL_H),
    };
    if labeled {
        size + LABEL_GAP + label
    } else {
        size
    }
}

/// Columns' left edges and the box width, where the columns marked narrow
/// hold only markers and take [`MARK_COL`], leaving the rest of the room to
/// the columns with boxes.
pub fn fitted_columns(narrow: &[bool], room: f32) -> (Vec<f32>, f32) {
    let marks = narrow.iter().filter(|n| **n).count() as f32;
    let wide = narrow.len() as f32 - marks;
    if wide == 0. || marks == 0. {
        return columns(narrow.len(), room);
    }
    let n = narrow.len() as f32;
    let gaps = (n - 1.).max(0.);
    let fixed = marks * MARK_COL;
    let mut w = ((room - fixed - gaps * GAP) / wide).clamp(BOX_MIN, BOX_MAX);
    let mut gap = if gaps > 0. {
        ((room - fixed - w * wide) / gaps).clamp(GAP_MIN, GAP * 2.)
    } else {
        0.
    };
    if fixed + w * wide + gap * gaps > room {
        gap = GAP_MIN;
        w = ((room - fixed - gap * gaps) / wide).max(24.);
    }
    let mut lefts = Vec::with_capacity(narrow.len());
    let mut x = 0.;
    for is_narrow in narrow {
        lefts.push(x);
        x += if *is_narrow { MARK_COL } else { w } + gap;
    }
    (lefts, w)
}

/// One run as swimlanes.
#[derive(IntoElement)]
pub struct HandoffSwimlanes {
    id: ElementId,
    lanes: Vec<SwimLane>,
    tasks: Vec<SwimTask>,
    title: Option<SharedString>,
    lane_height: f32,
    on_select: Option<SelectHandler>,
    on_approve: Option<TaskHandler>,
    on_reject: Option<TaskHandler>,
    style: StyleRefinement,
}

impl HandoffSwimlanes {
    pub fn new(
        id: impl Into<ElementId>,
        lanes: impl IntoIterator<Item = SwimLane>,
        tasks: impl IntoIterator<Item = SwimTask>,
    ) -> Self {
        Self {
            id: id.into(),
            lanes: lanes.into_iter().collect(),
            tasks: tasks.into_iter().collect(),
            title: None,
            lane_height: 60.,
            on_select: None,
            on_approve: None,
            on_reject: None,
            style: StyleRefinement::default(),
        }
    }

    /// The heading, "Handoffs" by default, and the accessible name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Height of a lane, 48 at least.
    pub fn lane_height(mut self, height: f32) -> Self {
        self.lane_height = height.max(48.);
        self
    }

    /// A task's card opened, or `None` when it closed.
    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Shows Approve in the card of a waiting gate.
    pub fn on_approve(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_approve = Some(Rc::new(handler));
        self
    }

    /// Shows Reject next to Approve.
    pub fn on_reject(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reject = Some(Rc::new(handler));
        self
    }
}

impl Styled for HandoffSwimlanes {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Lane(usize),
    Task(usize),
}

#[derive(Default)]
struct Ui {
    open: Option<Target>,
    hovered: Option<usize>,
}

impl RenderOnce for HandoffSwimlanes {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let placed = place(&self.lanes, &self.tasks);
        let count = placed.len();
        let lanes = self.lanes.len();
        let state = run_state(&self.tasks, &placed);

        let ui = window.use_keyed_state(part("ui".into()), cx, |_, _| Ui::default());
        let area = window
            .use_keyed_state(part("area".into()), cx, |_, _| {
                Rc::new(Cell::new(Bounds::<Pixels>::default()))
            })
            .read(cx)
            .clone();
        let width = area.get().size.width.to_f64() as f32;
        let width = if width > 0. { width } else { 900. };
        let narrow = width < NARROW;
        let names_w = if narrow {
            MARKS_W
        } else if width < 1000. {
            NAMES_W - 28.
        } else {
            NAMES_W
        };
        let cols = placed.iter().map(|p| p.col + 1).max().unwrap_or(0);
        // A column of markers alone (a start, an end, an approval) is narrow,
        // so the boxes get the room for their names.
        let mark_cols: Vec<bool> = (0..cols)
            .map(|c| {
                placed
                    .iter()
                    .filter(|p| p.col == c)
                    .all(|p| self.tasks[p.source].kind != TaskKind::Task)
            })
            .collect();
        let (lefts, box_w) = fitted_columns(&mark_cols, (width - names_w - PAD * 2.).max(0.));
        // A marker carries its name under it; every lane is tall enough
        // for the tallest marker and its name to sit inside it.
        let stack_of = |task: &SwimTask| marker_stack(task.kind, !task.title.is_empty());
        let tallest = placed
            .iter()
            .map(|p| stack_of(&self.tasks[p.source]))
            .fold(0., f32::max);
        let lane_h = self.lane_height.max(tallest + 8.);
        let height = lane_h * lanes.max(1) as f32;
        // A start's or an end's name goes on the side its lines leave
        // alone: above when every line runs to a lane below, else under.
        let name_above: Vec<bool> = (0..count)
            .map(|ix| {
                let task = &self.tasks[placed[ix].source];
                if !matches!(task.kind, TaskKind::Start | TaskKind::End) {
                    return false;
                }
                let own = placed[ix].lane;
                let lanes: Vec<usize> = placed[ix]
                    .from
                    .iter()
                    .map(|f| placed[*f].lane)
                    .chain(
                        placed
                            .iter()
                            .filter(|p| p.from.contains(&ix))
                            .map(|p| p.lane),
                    )
                    .collect();
                lanes.iter().any(|l| *l > own) && lanes.iter().all(|l| *l >= own)
            })
            .collect();

        let open = ui.read(cx).open.filter(|t| match t {
            Target::Lane(ix) => *ix < lanes,
            Target::Task(ix) => *ix < count,
        });
        let hovered = ui.read(cx).hovered.filter(|ix| *ix < count);
        let still = cx.reduce_motion();

        let theme = cx.theme().clone();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let card_bg = theme.background;
        let amber = theme.yellow;
        let red = theme.red;
        let blue = theme.blue;
        let palette = [
            theme.blue,
            theme.magenta,
            theme.green,
            theme.cyan,
            theme.red,
        ];
        let mut agents = 0;
        let lane_colors: Vec<Hsla> = self
            .lanes
            .iter()
            .map(|l| match (l.color, l.kind) {
                (Some(c), _) => c,
                (None, LaneKind::Person) => ink,
                (None, LaneKind::Tool) => quiet,
                (None, LaneKind::Agent) => {
                    agents += 1;
                    palette[(agents - 1) % palette.len()]
                }
            })
            .collect();

        // Where each task's shape sits, in the diagram's own space.
        let x0 = names_w + PAD;
        let shape = |ix: usize| -> (f32, f32, f32, f32) {
            let p = &placed[ix];
            let task = &self.tasks[p.source];
            let lane_top = p.lane as f32 * lane_h;
            let cy = lane_top + lane_h / 2.;
            // A marker and its name are centred in the lane together.
            let mut marker_top = lane_top + (lane_h - stack_of(task)) / 2.;
            if name_above[ix] && !task.title.is_empty() {
                marker_top += MARK_LABEL_H + LABEL_GAP;
            }
            let left = x0 + lefts[p.col];
            // A marker sits in the middle of its narrow column.
            let mid = |size: f32| {
                if mark_cols[p.col] {
                    left + (MARK_COL - size) / 2.
                } else {
                    left
                }
            };
            match task.kind {
                TaskKind::Task => (left, cy - BOX_H / 2., box_w, BOX_H),
                TaskKind::Gate => (mid(DIAMOND), marker_top, DIAMOND, DIAMOND),
                TaskKind::Start | TaskKind::End => (mid(CIRCLE), marker_top, CIRCLE, CIRCLE),
            }
        };
        let shapes: Vec<(f32, f32, f32, f32)> = (0..count).map(shape).collect();
        let status = |ix: usize| self.tasks[placed[ix].source].status;

        // Each handover as a line from the right of one shape to the left of
        // the next, bending in the gap between them.
        let edges: Vec<(usize, usize, Vec<(f32, f32)>)> = (0..count)
            .flat_map(|to| {
                let shapes = &shapes;
                placed[to].from.iter().map(move |from| {
                    let a = shapes[*from];
                    let b = shapes[to];
                    // A marker's name sits under it, so lines leave its edge.
                    let start = (a.0 + a.2, a.1 + a.3 / 2.);
                    let end = (b.0 - 2., b.1 + b.3 / 2.);
                    let mid = (start.0 + end.0) / 2.;
                    let mid = if (b.0 - start.0) > 40. {
                        b.0 - 12.
                    } else {
                        mid
                    };
                    let points = if (start.1 - end.1).abs() < 0.5 {
                        vec![start, end]
                    } else {
                        round_corners(&[start, (mid, start.1), (mid, end.1), end], 8.)
                    };
                    (*from, to, points)
                })
            })
            .collect();

        let lit = |from: usize, to: usize| hovered.is_none_or(|h| h == from || h == to);
        let lines_layer = {
            let edges = edges.clone();
            let dims: Vec<bool> = edges.iter().map(|(f, t, _)| !lit(*f, *t)).collect();
            // A handoff that has happened is a firm line; one still to come
            // is a fainter dashed one.
            let settled: Vec<bool> = edges
                .iter()
                .map(|(f, _, _)| matches!(status(*f), TaskStatus::Done | TaskStatus::Failed))
                .collect();
            let shades: Vec<Hsla> = settled
                .iter()
                .map(|settled| ink.opacity(if *settled { 0.4 } else { 0.2 }))
                .collect();
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let (ox, oy) = (bounds.left().to_f64() as f32, bounds.top().to_f64() as f32);
                    for (n, (_, _, points)) in edges.iter().enumerate() {
                        let color = if dims[n] {
                            shades[n].opacity(0.08)
                        } else {
                            shades[n]
                        };
                        let moved: Vec<(f32, f32)> =
                            points.iter().map(|(x, y)| (x + ox, y + oy)).collect();
                        if settled[n] {
                            wire_stroke(&moved, 1.25, color, window);
                        } else {
                            dashed_wire(&moved, 1.25, (4., 3.), color, window);
                        }
                        if let Some(end) = moved.last() {
                            let mut head = PathBuilder::fill();
                            head.move_to(point(px(end.0 + 2.), px(end.1)));
                            head.line_to(point(px(end.0 - 4.), px(end.1 - 3.5)));
                            head.line_to(point(px(end.0 - 4.), px(end.1 + 3.5)));
                            head.close();
                            if let Ok(path) = head.build() {
                                window.paint_path(path, color);
                            }
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
        };

        // A light runs along every handover happening now.
        let lights: Vec<AnyElement> = if still {
            Vec::new()
        } else {
            edges
                .iter()
                .enumerate()
                .filter(|(_, (from, to, _))| {
                    matches!(status(*to), TaskStatus::Active | TaskStatus::Waiting)
                        && !matches!(status(*from), TaskStatus::Queued)
                })
                .map(|(n, (_, to, points))| {
                    let to_task = &self.tasks[placed[*to].source];
                    let color = if to_task.kind == TaskKind::Gate {
                        amber
                    } else {
                        lane_colors[placed[*to].lane]
                    };
                    let points = points.clone();
                    div()
                        .absolute()
                        .inset_0()
                        .with_animation(
                            part(format!("light-{n}")),
                            Animation::new(Duration::from_millis(1_800)).repeat(),
                            move |this, t| {
                                let points = points.clone();
                                this.child(
                                    canvas(
                                        |_, _, _| {},
                                        move |bounds, _, window, _| {
                                            let (ox, oy) = (
                                                bounds.left().to_f64() as f32,
                                                bounds.top().to_f64() as f32,
                                            );
                                            let moved: Vec<(f32, f32)> = points
                                                .iter()
                                                .map(|(x, y)| (x + ox, y + oy))
                                                .collect();
                                            let run = (t * 1.4).min(1.);
                                            if run < 1. {
                                                wire_light(&moved, run, color, window);
                                            }
                                        },
                                    )
                                    .absolute()
                                    .inset_0(),
                                )
                            },
                        )
                        .into_any_element()
                })
                .collect()
        };

        let lane_of = |ix: usize| &self.lanes[placed[ix].lane];
        let describe_task = |ix: usize| -> String {
            let task = &self.tasks[placed[ix].source];
            let lane = lane_of(ix);
            let what = match task.kind {
                TaskKind::Gate => "approval, ",
                TaskKind::Start => "start, ",
                TaskKind::End => "end, ",
                TaskKind::Task => "",
            };
            format!(
                "{}, {what}{}, {}",
                task.title,
                lane.name,
                task.status.words()
            )
        };
        let names = |list: Vec<usize>| -> String {
            let names: Vec<String> = list
                .into_iter()
                .map(|ix| {
                    format!(
                        "{} ({})",
                        self.tasks[placed[ix].source].title,
                        lane_of(ix).name
                    )
                })
                .collect();
            names.join(", ")
        };

        let select = {
            let handler = self.on_select.clone();
            let ids: Vec<SharedString> = placed
                .iter()
                .map(|p| self.tasks[p.source].id.clone())
                .collect();
            Rc::new(
                move |t: Option<Target>, window: &mut Window, cx: &mut App| {
                    if let Some(handler) = &handler {
                        match t {
                            Some(Target::Task(ix)) => handler(Some(&ids[ix]), window, cx),
                            Some(Target::Lane(_)) => {}
                            None => handler(None, window, cx),
                        }
                    }
                },
            )
        };
        let toggle = {
            let ui = ui.clone();
            let select = select.clone();
            Rc::new(move |t: Target, window: &mut Window, cx: &mut App| {
                let now = ui.update(cx, |ui, cx| {
                    ui.open = if ui.open == Some(t) { None } else { Some(t) };
                    cx.notify();
                    ui.open
                });
                select(now, window, cx);
            })
        };
        let hover = {
            let ui = ui.clone();
            Rc::new(move |ix: usize, inside: bool, cx: &mut App| {
                ui.update(cx, |ui, cx| {
                    if inside {
                        ui.hovered = Some(ix);
                    } else if ui.hovered == Some(ix) {
                        ui.hovered = None;
                    }
                    cx.notify();
                });
            })
        };

        // Lane names, then the shapes column by column, top to bottom: the
        // order Tab takes.
        let lane_rows: Vec<AnyElement> =
            self.lanes
                .iter()
                .enumerate()
                .map(|(ix, lane)| {
                    let toggle = toggle.clone();
                    let color = lane_colors[ix];
                    let busy = placed
                        .iter()
                        .any(|p| p.lane == ix && self.tasks[p.source].status == TaskStatus::Active);
                    // A person gets the full mark in ink.
                    let mark = if lane.kind == LaneKind::Person {
                        v_flex()
                            .flex_none()
                            .size(px(16.))
                            .items_center()
                            .justify_center()
                            .gap(px(1.5))
                            .children((0..3).map(|_| {
                                h_flex().gap(px(1.5)).children((0..3).map(|_| {
                                    div().size(px(3.)).rounded(corner::hair(cx)).bg(color)
                                }))
                            }))
                            .into_any_element()
                    } else {
                        pixel_mark(
                            part(format!("lane-mark-{ix}")),
                            &lane.name,
                            color,
                            busy,
                            still,
                            3.,
                        )
                    };
                    let empty = !placed.iter().any(|p| p.lane == ix);
                    let mut words = format!("{} lane", lane.name);
                    if let Some(role) = &lane.role {
                        words.push_str(&format!(", {role}"));
                    }
                    if empty {
                        words.push_str(", nothing to hand over yet");
                    }
                    h_flex()
                        .id(part(format!("lane-{ix}")))
                        .tab_index(0)
                        .absolute()
                        .left_0()
                        .top(px(ix as f32 * lane_h))
                        .w(px(names_w))
                        .h(px(lane_h))
                        .px_2()
                        .gap_2()
                        .rounded(corner::lg(cx))
                        .cursor_pointer()
                        .hover(|this| this.bg(ink.opacity(0.04)))
                        .active(|this| this.bg(ink.opacity(0.07)))
                        .focus_visible(|this| this.border_2().border_color(blue))
                        .role(Role::Button)
                        .aria_label(words)
                        .aria_expanded(open == Some(Target::Lane(ix)))
                        .on_click(move |_, window, cx| toggle(Target::Lane(ix), window, cx))
                        .child(mark)
                        .when(!narrow, |this| {
                            this.child(
                                v_flex()
                                    .min_w_0()
                                    .flex_1()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_label()
                                            .text_color(ink)
                                            .child(lane.name.clone()),
                                    )
                                    .children(lane.role.clone().map(|role| {
                                        div()
                                            .truncate()
                                            .text_caption()
                                            .text_color(quiet)
                                            .child(role)
                                    })),
                            )
                        })
                        .into_any_element()
                })
                .collect();

        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by_key(|ix| (placed[*ix].col, placed[*ix].lane));
        let task_els: Vec<AnyElement> = order
            .into_iter()
            .map(|ix| {
                let task = &self.tasks[placed[ix].source];
                let (left, top, w, h) = shapes[ix];
                let color = lane_colors[placed[ix].lane];
                let dim = hovered.is_some_and(|h| {
                    h != ix && !placed[ix].from.contains(&h) && !placed[h].from.contains(&ix)
                });
                let is_open = open == Some(Target::Task(ix));
                let toggle = toggle.clone();
                let hover = hover.clone();
                let tone = match task.status {
                    TaskStatus::Waiting => amber,
                    TaskStatus::Failed => red,
                    TaskStatus::Active => color,
                    _ => ink,
                };
                let base = div()
                    .id(part(format!("task-{ix}")))
                    .tab_index(0)
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .cursor_pointer()
                    .opacity(match (dim, task.status) {
                        (true, _) => 0.3,
                        (false, TaskStatus::Skipped) => 0.5,
                        _ => 1.,
                    })
                    .role(Role::Button)
                    .aria_label(describe_task(ix))
                    .aria_expanded(is_open)
                    .on_hover(move |inside, _, cx| hover(ix, *inside, cx))
                    .on_click(move |_, window, cx| toggle(Target::Task(ix), window, cx));
                match task.kind {
                    TaskKind::Task => {
                        let (fill, edge) = match task.status {
                            TaskStatus::Queued | TaskStatus::Skipped => {
                                (card_bg, ink.opacity(0.12))
                            }
                            TaskStatus::Active => (color.opacity(0.08), color.opacity(0.7)),
                            TaskStatus::Waiting => (amber.opacity(0.1), amber),
                            TaskStatus::Done => (ink.opacity(0.03), ink.opacity(0.18)),
                            TaskStatus::Failed => (red.opacity(0.08), red.opacity(0.7)),
                        };
                        let glyph = match task.status {
                            TaskStatus::Done => Some((CatalogIcon::CheckmarkFilled, quiet)),
                            TaskStatus::Failed => Some((CatalogIcon::ErrorFilled, red)),
                            TaskStatus::Waiting => Some((CatalogIcon::Hourglass, amber)),
                            _ => None,
                        };
                        let body = base
                            .w(px(w))
                            .h(px(h))
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .px_2()
                            .overflow_hidden()
                            .rounded(corner::lg(cx))
                            .bg(fill)
                            .border_1()
                            .border_color(if is_open { blue } else { edge })
                            .hover(|this| this.border_color(ink.opacity(0.4)))
                            .focus_visible(|this| this.border_2().border_color(blue))
                            .children(glyph.filter(|_| w >= 112.).map(|(icon, c)| {
                                div()
                                    .flex_none()
                                    .text_color(c)
                                    .child(Icon::new(icon).size(px(12.)))
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .line_clamp(2)
                                    .text_caption()
                                    .line_height(px(15.))
                                    .font_medium()
                                    .line_through_when(task.status == TaskStatus::Skipped)
                                    .text_color(if task.status == TaskStatus::Queued {
                                        quiet
                                    } else {
                                        ink
                                    })
                                    .child(task.title.clone()),
                            );
                        match task.status {
                            TaskStatus::Active if !still => {
                                // A band of the agent's colour sweeps across.
                                body.child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .bottom_0()
                                        .w(px(w * 0.5))
                                        .with_animation(
                                            part(format!("shimmer-{ix}")),
                                            Animation::new(Duration::from_millis(1_600)).repeat(),
                                            move |this, t| {
                                                this.left(px(-w * 0.5 + t * w * 1.5)).bg(
                                                    linear_gradient(
                                                        90.,
                                                        linear_color_stop(color.opacity(0.), 0.),
                                                        linear_color_stop(color.opacity(0.18), 1.),
                                                    ),
                                                )
                                            },
                                        ),
                                )
                                .into_any_element()
                            }
                            _ => body.into_any_element(),
                        }
                    }
                    TaskKind::Gate => {
                        let waiting = task.status == TaskStatus::Waiting;
                        let fill = match task.status {
                            TaskStatus::Waiting => amber.opacity(0.18),
                            TaskStatus::Done => ink.opacity(0.06),
                            TaskStatus::Failed => red.opacity(0.12),
                            _ => card_bg,
                        };
                        let edge = if is_open { blue } else { tone.opacity(0.8) };
                        let diamond = canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let c = bounds.center();
                                let r = px(DIAMOND / 2. - 1.);
                                let pts = [
                                    point(c.x, c.y - r),
                                    point(c.x + r, c.y),
                                    point(c.x, c.y + r),
                                    point(c.x - r, c.y),
                                ];
                                let mut body = PathBuilder::fill();
                                body.add_polygon(&pts, true);
                                if let Ok(path) = body.build() {
                                    window.paint_path(path, card_bg);
                                }
                                let mut wash = PathBuilder::fill();
                                wash.add_polygon(&pts, true);
                                if let Ok(path) = wash.build() {
                                    window.paint_path(path, fill);
                                }
                                let mut line = PathBuilder::stroke(px(1.5));
                                line.move_to(pts[0]);
                                for p in &pts[1..] {
                                    line.line_to(*p);
                                }
                                line.close();
                                if let Ok(path) = line.build() {
                                    window.paint_path(path, edge);
                                }
                            },
                        )
                        .absolute()
                        .inset_0();
                        let shape = div()
                            .relative()
                            .size(px(DIAMOND))
                            .flex_none()
                            .child(diamond);
                        let shape = if waiting && !still {
                            shape
                                .child(
                                    div()
                                        .absolute()
                                        .inset(px(5.))
                                        .rounded(corner::xs(cx))
                                        .with_animation(
                                            part(format!("breathe-{ix}")),
                                            Animation::new(Duration::from_millis(2_400)).repeat(),
                                            move |this, t| {
                                                let swell =
                                                    0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                                                this.bg(amber.opacity(0.35 * swell))
                                            },
                                        ),
                                )
                                .into_any_element()
                        } else {
                            shape.into_any_element()
                        };
                        // The approval's name hangs under the diamond, as
                        // wide as it needs, inside the lane.
                        base.h(px(h))
                            .w(px(w))
                            .rounded(corner::md(cx))
                            .focus_visible(|this| this.bg(blue.opacity(0.1)))
                            .child(shape)
                            .child(
                                div()
                                    .absolute()
                                    .top(px(h + LABEL_GAP))
                                    .left(px(w / 2. - 80.))
                                    .w(px(160.))
                                    .flex()
                                    .justify_center()
                                    .child(
                                        div()
                                            .px_1p5()
                                            .rounded(corner::md(cx))
                                            .border_1()
                                            .border_color(ink.opacity(0.1))
                                            .bg(card_bg)
                                            .whitespace_nowrap()
                                            .text_caption()
                                            .text_color(if waiting { amber } else { quiet })
                                            .child(task.title.clone()),
                                    ),
                            )
                            .into_any_element()
                    }
                    TaskKind::Start | TaskKind::End => {
                        let reached = matches!(task.status, TaskStatus::Done)
                            || (task.kind == TaskKind::Start && state != RunState::NotStarted)
                            || (task.kind == TaskKind::End && state == RunState::Done);
                        // A start or an end is a ring with its name beside
                        // it, above or under, cut short only past a few words.
                        let half = MARK_LABEL_W / 2.;
                        let above = name_above[ix];
                        base.h(px(h))
                            .w(px(w))
                            .rounded_full_style(cx)
                            .focus_visible(|this| this.bg(blue.opacity(0.1)))
                            .child(
                                div()
                                    .flex_none()
                                    .size(px(CIRCLE))
                                    .rounded_full_style(cx)
                                    .bg(if reached && task.kind == TaskKind::End {
                                        ink
                                    } else {
                                        card_bg
                                    })
                                    .border(px(if task.kind == TaskKind::End { 3. } else { 1.5 }))
                                    .border_color(if is_open {
                                        blue
                                    } else if reached {
                                        ink.opacity(0.8)
                                    } else {
                                        ink.opacity(0.3)
                                    }),
                            )
                            .when(!task.title.is_empty(), |this| {
                                this.child(
                                    div()
                                        .absolute()
                                        .top(px(if above {
                                            -MARK_LABEL_H - LABEL_GAP
                                        } else {
                                            h + LABEL_GAP
                                        }))
                                        .left(px(w / 2. - half))
                                        .w(px(MARK_LABEL_W))
                                        .flex()
                                        .justify_center()
                                        .child(
                                            div()
                                                .min_w_0()
                                                .truncate()
                                                .text_caption()
                                                .text_color(if reached { ink } else { quiet })
                                                .child(task.title.clone()),
                                        ),
                                )
                            })
                            .into_any_element()
                    }
                }
            })
            .collect();

        let stripes: Vec<AnyElement> = (0..lanes)
            .map(|ix| {
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(ix as f32 * lane_h))
                    .h(px(lane_h))
                    .when(ix > 0, |this| {
                        this.border_t_1().border_color(ink.opacity(0.06))
                    })
                    .into_any_element()
            })
            .collect();
        let empties: Vec<AnyElement> = (0..lanes)
            .filter(|ix| !placed.iter().any(|p| p.lane == *ix))
            .map(|ix| {
                div()
                    .absolute()
                    .left(px(x0))
                    .top(px(ix as f32 * lane_h))
                    .h(px(lane_h))
                    .flex()
                    .items_center()
                    .text_caption()
                    .text_color(quiet)
                    .child("Nothing to hand over yet")
                    .into_any_element()
            })
            .collect();

        let measure = canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
            .absolute()
            .inset_0();

        let diagram = {
            let ui = ui.clone();
            let select = select.clone();
            div()
                .id(part("lanes".into()))
                .test_support()
                .role(Role::Group)
                .aria_label(format!(
                    "{}, {}",
                    self.title.clone().unwrap_or("Handoffs".into()),
                    state.words()
                ))
                .relative()
                .w_full()
                .h(px(height))
                .overflow_hidden()
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" && ui.read(cx).open.is_some() {
                        ui.update(cx, |ui, cx| {
                            ui.open = None;
                            cx.notify();
                        });
                        select(None, window, cx);
                        cx.stop_propagation();
                    }
                })
                .child(measure)
                .children(stripes)
                .when(lanes == 0, |this| {
                    this.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_caption()
                            .text_color(quiet)
                            .child("Nothing to hand over yet"),
                    )
                })
                .child(lines_layer)
                .children(lights)
                .children(lane_rows)
                .children(empties)
                .children(task_els)
        };

        let close = {
            move |cx: &mut App| {
                ui.update(cx, |ui, cx| {
                    ui.open = None;
                    cx.notify();
                })
            }
        };
        let details = open.map(|t| {
            let body = v_flex()
                .gap_1()
                .p_3()
                .rounded(corner::xl(cx))
                .bg(ink.opacity(0.04));
            match t {
                Target::Lane(ix) => {
                    let lane = &self.lanes[ix];
                    let kind = match lane.kind {
                        LaneKind::Person => "Person",
                        LaneKind::Agent => "Agent",
                        LaneKind::Tool => "Tool",
                    };
                    let own: Vec<String> = placed
                        .iter()
                        .filter(|p| p.lane == ix)
                        .map(|p| {
                            let task = &self.tasks[p.source];
                            format!("{} ({})", task.title, task.status.words().to_lowercase())
                        })
                        .collect();
                    body.child(div().text_label().text_color(ink).child(lane.name.clone()))
                        .child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(match &lane.role {
                                    Some(role) => format!("{kind} · {role}"),
                                    None => kind.to_string(),
                                }),
                        )
                        .when_some(lane.description.clone(), |this, d| {
                            this.child(div().text_body().text_color(ink).child(d))
                        })
                        .child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(if own.is_empty() {
                                    "Nothing to hand over yet".to_string()
                                } else {
                                    own.join(" · ")
                                }),
                        )
                }
                Target::Task(ix) => {
                    let task = &self.tasks[placed[ix].source];
                    let from: Vec<usize> = placed[ix].from.clone();
                    let to: Vec<usize> = (0..count)
                        .filter(|j| placed[*j].from.contains(&ix))
                        .collect();
                    let mut facts = vec![
                        lane_of(ix).name.to_string(),
                        task.status.words().to_string(),
                    ];
                    if let Some(d) = &task.duration {
                        facts.push(d.to_string());
                    }
                    let waiting_gate =
                        task.kind == TaskKind::Gate && task.status == TaskStatus::Waiting;
                    let approve = self
                        .on_approve
                        .clone()
                        .filter(|_| waiting_gate)
                        .map(|handler| {
                            let id = task.id.clone();
                            let close = close.clone();
                            Button::new(part("approve".into()))
                                .primary()
                                .small()
                                .label("Approve")
                                .on_click(move |_, window, cx| {
                                    handler(&id, window, cx);
                                    close(cx);
                                })
                        });
                    let reject = self
                        .on_reject
                        .clone()
                        .filter(|_| waiting_gate)
                        .map(|handler| {
                            let id = task.id.clone();
                            let close = close.clone();
                            Button::new(part("reject".into()))
                                .ghost()
                                .small()
                                .label("Reject")
                                .on_click(move |_, window, cx| {
                                    handler(&id, window, cx);
                                    close(cx);
                                })
                        });
                    let actions = approve.is_some() || reject.is_some();
                    body.child(div().text_label().text_color(ink).child(task.title.clone()))
                        .child(
                            div()
                                .text_caption()
                                .text_color(match task.status {
                                    TaskStatus::Waiting => amber,
                                    TaskStatus::Failed => red,
                                    _ => quiet,
                                })
                                .child(facts.join(" · ")),
                        )
                        .when_some(task.detail.clone(), |this, d| {
                            this.child(div().text_body().text_color(ink).child(d))
                        })
                        .when(!from.is_empty(), |this| {
                            this.child(
                                div()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(format!("From {}", names(from))),
                            )
                        })
                        .when(!to.is_empty(), |this| {
                            this.child(
                                div()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(format!("Hands over to {}", names(to))),
                            )
                        })
                        .when(actions, |this| {
                            this.child(h_flex().gap_2().pt_1().children(approve).children(reject))
                        })
                }
            }
        });

        let tone = match state {
            RunState::Waiting => amber,
            RunState::Failed => red,
            RunState::Running => blue,
            _ => quiet,
        };
        // The state reads as a soft pill in its tone.
        let aside = h_flex()
            .id(part("state".into()))
            .gap_1p5()
            .px_2()
            .py_0p5()
            .rounded(corner::md(cx))
            .bg(tone.opacity(0.1))
            .role(Role::Status)
            .aria_label(state.words())
            .text_caption()
            .text_color(tone)
            .child(div().size(px(6.)).rounded_full_style(cx).bg(tone))
            .child(state.words());
        let head = div().text_body().text_color(quiet).child(format!(
            "{} {}, {} {}",
            lanes,
            if lanes == 1 { "lane" } else { "lanes" },
            count,
            if count == 1 { "step" } else { "steps" }
        ));

        // One flat card: the title line with the totals and the state, a
        // rule, then the lanes.
        panel(cx)
            .id(self.id.clone())
            .w_full()
            .v_flex()
            .child(
                h_flex()
                    .gap_3()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(ink.opacity(0.06))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_label()
                            .font_medium()
                            .child(self.title.clone().unwrap_or("Handoffs".into())),
                    )
                    .child(head)
                    .child(aside),
            )
            .child(
                v_flex()
                    .px_4()
                    .pt_2()
                    .pb_4()
                    .gap_3()
                    .child(diagram)
                    .children(details),
            )
            .refine_style(&self.style)
    }
}

trait LineThrough {
    fn line_through_when(self, on: bool) -> Self;
}

impl<T: Styled> LineThrough for T {
    fn line_through_when(self, on: bool) -> Self {
        if on { self.line_through() } else { self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> (Vec<SwimLane>, Vec<SwimTask>) {
        (
            vec![
                SwimLane::new("you", "You").kind(LaneKind::Person),
                SwimLane::new("lead", "Lead"),
                SwimLane::new("coder", "Coder"),
                SwimLane::new("docs", "Docs"),
            ],
            vec![
                SwimTask::new("start", "you", "Start").kind(TaskKind::Start),
                SwimTask::new("plan", "lead", "Plan").status(TaskStatus::Done),
                SwimTask::new("fix", "coder", "Fix").status(TaskStatus::Active),
                SwimTask::new("notes", "docs", "Notes").after(["plan"]),
                SwimTask::new("ghost", "nobody", "Lost"),
                SwimTask::new("plan", "lead", "Again"),
                SwimTask::new("ok", "you", "Approve")
                    .kind(TaskKind::Gate)
                    .after(["fix", "notes", "later"]),
                SwimTask::new("end", "you", "Shipped").kind(TaskKind::End),
            ],
        )
    }

    #[test]
    fn tasks_are_placed_in_columns_by_their_handovers() {
        let (lanes, tasks) = run();
        let placed = place(&lanes, &tasks);
        assert_eq!(placed.len(), 6);
        let cols: Vec<usize> = placed.iter().map(|p| p.col).collect();
        assert_eq!(cols, vec![0, 1, 2, 2, 3, 4]);
        assert_eq!(placed[3].from, vec![1]);
        assert_eq!(placed[4].from, vec![2, 3]);
    }

    #[test]
    fn run_state_follows_the_tasks() {
        let (lanes, mut tasks) = run();
        let placed = place(&lanes, &tasks);
        assert_eq!(run_state(&tasks, &placed), RunState::Running);
        tasks[6] = tasks[6].clone().status(TaskStatus::Waiting);
        assert_eq!(run_state(&tasks, &placed), RunState::Waiting);
        // A failure that was handed on doesn't fail the run.
        tasks[2] = tasks[2].clone().status(TaskStatus::Failed);
        assert_eq!(run_state(&tasks, &placed), RunState::Waiting);
        tasks[6] = tasks[6]
            .clone()
            .status(TaskStatus::Failed)
            .kind(TaskKind::Task);
        let placed = place(&lanes, &tasks[..7]);
        assert_eq!(run_state(&tasks, &placed), RunState::Failed);
    }

    #[test]
    fn columns_share_the_room() {
        let (lefts, w) = columns(3, 600.);
        assert_eq!(lefts.len(), 3);
        assert!((w - BOX_MAX).abs() < 0.01);
        assert!((lefts[2] + w - 600.).abs() < 0.01);
        let (lefts, w) = columns(6, 300.);
        assert!(w < BOX_MIN);
        assert!(lefts[5] + w <= 300.5);
    }

    #[test]
    fn marker_columns_stay_narrow_and_boxes_get_the_room() {
        let narrow = [true, false, false, true, false, true];
        let (lefts, w) = fitted_columns(&narrow, 700.);
        let (_, even) = columns(narrow.len(), 700.);
        assert!(w > even, "boxes are wider than with even columns");
        assert!(lefts[5] + MARK_COL <= 700.5, "the last marker fits");
        assert_eq!(fitted_columns(&[false, false], 400.), columns(2, 400.));
    }
}
