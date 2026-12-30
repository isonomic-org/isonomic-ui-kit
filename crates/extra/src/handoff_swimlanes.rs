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
    ActiveTheme as _, Icon, PressTintExt as _, Sizable as _, StyledExt as _, TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ElementId, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, canvas, div, fill, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _, px, size,
};

use crate::common::{
    TrackPressExt as _, dashed_wire, panel, pixel_mark, press_state, round_corners, wire_light,
    wire_stroke,
};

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

/// How tall a marker stands, an approval with its name under it; a box is
/// not a marker. A start or an end is a bare ring: its name is only spoken.
fn marker_stack(kind: TaskKind, labeled: bool) -> f32 {
    match kind {
        TaskKind::Task => 0.,
        TaskKind::Gate if labeled => DIAMOND + LABEL_GAP + GATE_LABEL_H,
        TaskKind::Gate => DIAMOND,
        TaskKind::Start | TaskKind::End => CIRCLE,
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

/// Scroll the diagram once fitting it would squeeze task labels below
/// their two-line minimum. Marker columns only need room for the symbol.
fn diagram_room(markers: &[bool], available: f32) -> f32 {
    let columns: f32 = markers
        .iter()
        .map(|&marker| if marker { MARK_COL } else { BOX_MIN })
        .sum();
    available.max(columns + markers.len().saturating_sub(1) as f32 * GAP_MIN)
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Lane(usize),
    Task(usize),
}

#[derive(Default)]
struct Ui {
    open: Option<Target>,
    hovered: Option<usize>,
    scroll: isonomic_ui::ScrollHandle,
    revealed: Cell<Option<(Target, f32, f32, f32)>>,
}

trait LineThrough {
    fn line_through_when(self, on: bool) -> Self;
}

mod render;
mod state;

#[cfg(test)]
mod tests;
