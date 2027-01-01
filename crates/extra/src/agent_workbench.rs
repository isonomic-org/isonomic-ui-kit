// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent workbench: one agent at work on one request.
//!
//! The person who asked sits on the left with their message, the agent in the
//! middle with its last three steps, the files it was given on the right, and
//! the tools it may call in a row below. Soft connectors join them, and a
//! light runs along the one in use: in from the person, or out to the files
//! or the tool the running step reaches.
//!
//! The agent, every tool and every file opens an info card below it with its
//! details and what it did for this request. One card is open at a time;
//! clicking outside it or pressing Escape closes it.
//!
//! Below 720px wide everything stacks in one column and the connectors step
//! aside.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::{Presence, Transition};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::shimmer::ShimmerText;
use isonomic_ui::component::spinner::Spinner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, ThemeStyled as _, avatar::Avatar, h_flex, look, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ClickEvent, Context, ElementId,
    EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    KeyDownEvent, MouseDownEvent, ParentElement as _, Pixels, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, canvas, deferred,
    div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{
    ease, ease_out, over, pixel_mark, round_corners, wire_light as light, wire_port as port,
    wire_stroke as stroke,
};

/// Narrower than this, everything stacks in one column.
pub const STACK_BELOW: f32 = 720.;
/// Most tools or files shown before the rest are summed up.
const MOST: usize = 4;
/// Rows in the work area.
const ROWS: usize = 3;
/// How long the light takes to run a line.
const LIGHT: Duration = Duration::from_millis(1400);

/// Who asked.
#[derive(Debug, Clone)]
pub struct WorkbenchUser {
    name: SharedString,
    message: SharedString,
}

/// A label and a value in an info card.
pub type Detail = (SharedString, SharedString);

/// The agent at work.
#[derive(Debug, Clone)]
pub struct WorkbenchAgent {
    id: SharedString,
    name: SharedString,
    subtitle: Option<SharedString>,
    details: Vec<Detail>,
}

/// A tool the agent may call.
#[derive(Debug, Clone)]
pub struct WorkbenchTool {
    id: SharedString,
    name: SharedString,
    icon: AssetIcon,
    color: Option<Hsla>,
    scope: Option<SharedString>,
    last: Option<SharedString>,
    when: Option<SharedString>,
    details: Vec<Detail>,
}

/// A file the agent was given.
#[derive(Debug, Clone)]
pub struct WorkbenchFile {
    id: SharedString,
    name: SharedString,
    icon: Option<AssetIcon>,
    color: Option<Hsla>,
    meta: Option<SharedString>,
    details: Vec<Detail>,
}

/// Where a step reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepAt {
    /// The person who asked.
    User,
    /// The files.
    Files,
    /// The tool with this id.
    Tool(SharedString),
}

/// Something the agent did or does.
#[derive(Debug, Clone)]
pub struct WorkbenchStep {
    id: SharedString,
    text: SharedString,
    at: Option<StepAt>,
    running: bool,
}

/// What an info card belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum WorkbenchTarget {
    /// The agent.
    Agent,
    /// The tool with this id.
    Tool(SharedString),
    /// The file with this id.
    File(SharedString),
}

/// What the workbench tells its owner.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkbenchEvent {
    /// An info card opened, or closed (`None`).
    Open(Option<WorkbenchTarget>),
}

/// How a tool stands for this request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolState {
    /// Not called yet.
    Ready,
    /// Being called now.
    Calling,
    /// Called for this request.
    Used,
}

/// The step that runs now, if any.
pub fn running_step(steps: &[WorkbenchStep], done: bool) -> Option<&WorkbenchStep> {
    if done {
        return None;
    }
    steps.iter().rev().find(|step| step.running)
}

/// How the tool with this id stands.
pub fn tool_state(steps: &[WorkbenchStep], done: bool, id: &str) -> ToolState {
    let reaches = |step: &WorkbenchStep| matches!(&step.at, Some(StepAt::Tool(t)) if t == id);
    if running_step(steps, done).is_some_and(reaches) {
        ToolState::Calling
    } else if steps.iter().any(reaches) {
        ToolState::Used
    } else {
        ToolState::Ready
    }
}

/// The steps the work area shows: the last three, newest first.
pub fn shown_steps(steps: &[WorkbenchStep]) -> Vec<&WorkbenchStep> {
    steps.iter().rev().take(ROWS).collect()
}

/// A step's words, with a stand-in for an empty one.
pub fn step_text(step: &WorkbenchStep, done: bool) -> SharedString {
    if !step.text.trim().is_empty() {
        step.text.clone()
    } else if step.running && !done {
        "Working…".into()
    } else {
        "Done".into()
    }
}

/// The agent's status in words.
pub fn agent_state(steps: &[WorkbenchStep], done: bool) -> &'static str {
    if done {
        "Done"
    } else if steps.is_empty() {
        "Ready"
    } else {
        "Working"
    }
}

/// "1 file", "3 files".
pub fn file_count(n: usize) -> String {
    if n == 1 {
        "1 file".into()
    } else {
        format!("{n} files")
    }
}

/// How many cards the tools row shows, and how many the last one sums up.
pub fn tool_spots(n: usize) -> (usize, usize) {
    if n <= MOST {
        (n, 0)
    } else {
        (MOST - 1, n - (MOST - 1))
    }
}

/// Where each card sat at the last paint, in window coordinates.
#[derive(Default)]
struct Spots {
    user: Option<Bounds<Pixels>>,
    agent: Option<Bounds<Pixels>>,
    files: Option<Bounds<Pixels>>,
    tools: Vec<Option<Bounds<Pixels>>>,
    rows: Vec<Option<Bounds<Pixels>>>,
}

#[derive(Clone, Copy)]
enum Slot {
    User,
    Agent,
    Files,
    Tool(usize),
    Row(usize),
}

/// An empty layer that notes where its parent sits.
fn note(spots: &Rc<RefCell<Spots>>, slot: Slot) -> impl IntoElement {
    let spots = spots.clone();
    canvas(
        move |bounds, _, _| {
            let mut spots = spots.borrow_mut();
            let grow = |list: &mut Vec<Option<Bounds<Pixels>>>, ix: usize| {
                if list.len() <= ix {
                    list.resize(ix + 1, None);
                }
                list[ix] = Some(bounds);
            };
            match slot {
                Slot::User => spots.user = Some(bounds),
                Slot::Agent => spots.agent = Some(bounds),
                Slot::Files => spots.files = Some(bounds),
                Slot::Tool(ix) => grow(&mut spots.tools, ix),
                Slot::Row(ix) => grow(&mut spots.rows, ix),
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// One agent at work on one request.
pub struct AgentWorkbench {
    user: WorkbenchUser,
    agent: WorkbenchAgent,
    tools: Vec<WorkbenchTool>,
    files: Vec<WorkbenchFile>,
    steps: Vec<WorkbenchStep>,
    reading: Option<SharedString>,
    done: bool,
    title: SharedString,
    open: Option<WorkbenchTarget>,
    /// The card last opened, kept while it fades out.
    shown: Option<WorkbenchTarget>,
    laps: usize,
    focus: FocusHandle,
    handles: Vec<(WorkbenchTarget, FocusHandle)>,
    width: Rc<Cell<f32>>,
    spots: Rc<RefCell<Spots>>,
}

/// A surface resting on the page.
fn card(cx: &App) -> isonomic_ui::Div {
    let hover = look::surface::resting_hover(cx);
    div()
        .relative()
        .min_w_0()
        .rounded(corner::xl(cx))
        .bg(cx.theme().background)
        .shadow(look::surface::resting(cx))
        .hover(move |s| s.shadow(hover))
}

/// A sunken well with a hairline edge.
fn well(cx: &App) -> isonomic_ui::Div {
    div()
        .bg(look::ink::wash(cx))
        .shadow(look::surface::well(cx))
}

/// The small rounded tile holding a logo or mark.
fn tile(size: f32, radius: f32, cx: &App) -> isonomic_ui::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(radius))
        .bg(cx.theme().background)
        .shadow(look::surface::resting(cx))
}

/// A name over a muted line, both cut short with an ellipsis.
fn who(name: SharedString, sub: Option<SharedString>, cx: &App) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .line_height(px(16.))
        .child(
            div()
                .truncate()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look::ink::strong(cx))
                .child(name),
        )
        .children(sub.map(|sub| {
            div()
                .truncate()
                .text_size(px(12.))
                .text_color(look::ink::muted(cx))
                .child(sub)
        }))
}

/// A tool's state as a small tag.
fn tag(state: ToolState, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (bg, fg) = match state {
        ToolState::Ready => (look::ink::wash_strong(cx), look::ink::muted(cx)),
        ToolState::Calling => (theme.info.opacity(0.16), theme.info),
        ToolState::Used => (theme.success.opacity(0.16), theme.success),
    };
    div()
        .flex_none()
        .px(px(6.))
        .rounded(corner::sm(cx))
        .bg(bg)
        .text_color(crate::common::readable(fg, bg, cx))
        .text_size(px(11.))
        .line_height(px(18.))
        .font_weight(FontWeight::MEDIUM)
        .child(state.word())
}

/// The icon a step's line ends with.
fn step_logo(at: Option<&StepAt>, tools: &[WorkbenchTool], cx: &App) -> Option<AnyElement> {
    let (icon, color) = match at? {
        StepAt::Tool(id) => {
            let tool = tools.iter().find(|t| &t.id == id)?;
            (tool.icon, tool.color.unwrap_or(look::ink::icon(cx)))
        }
        StepAt::Files => (AssetIcon::Folder, cx.theme().info),
        StepAt::User => return None,
    };
    Some(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(14.))
            .child(Icon::new(icon).size(px(13.)).text_color(color))
            .into_any_element(),
    )
}

/// The check or spinner at the start of a step's line.
fn step_mark(running: bool, size: f32, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(16.))
        .child(if running {
            Spinner::new()
                .arc()
                .with_size(px(size))
                .color(theme.info)
                .into_any_element()
        } else {
            Icon::new(AssetIcon::Checkmark)
                .size(px(size))
                .text_color(theme.success)
                .into_any_element()
        })
        .into_any_element()
}

/// The connectors, from where the cards sat at this paint.
fn wires(spots: &Spots, tools: usize) -> Vec<(Vec<(f32, f32)>, WireEnd)> {
    let mut out = Vec::new();
    let (Some(agent), user, files) = (spots.agent, spots.user, spots.files) else {
        return out;
    };
    let mid = |b: Bounds<Pixels>| f32::from(b.origin.y + b.size.height / 2.);
    let left = |b: Bounds<Pixels>| f32::from(b.origin.x);
    let right = |b: Bounds<Pixels>| f32::from(b.origin.x + b.size.width);
    let across = |from: (f32, f32), to: (f32, f32)| {
        if (from.1 - to.1).abs() < 1. {
            vec![from, (to.0, from.1)]
        } else {
            let x = (from.0 + to.0) / 2.;
            round_corners(&[from, (x, from.1), (x, to.1), to], 10.)
        }
    };
    if let Some(user) = user {
        out.push((
            across((right(user), mid(user)), (left(agent), mid(agent))),
            WireEnd::User,
        ));
    }
    if let Some(files) = files {
        out.push((
            across((right(agent), mid(agent)), (left(files), mid(files))),
            WireEnd::Files,
        ));
    }
    let bottom = f32::from(agent.origin.y + agent.size.height);
    for (ix, spot) in spots.tools.iter().take(tools).enumerate() {
        let Some(tool) = spot else { continue };
        let x0 = left(agent) + f32::from(agent.size.width) * (ix + 1) as f32 / (tools + 1) as f32;
        let x1 = f32::from(tool.origin.x + tool.size.width / 2.);
        // A line that would only jog sideways a little drops straight down.
        let x0 = if (x0 - x1).abs() < 24. { x1 } else { x0 };
        let top = f32::from(tool.origin.y);
        let y = (bottom + top) / 2.;
        out.push((
            round_corners(&[(x0, bottom), (x0, y), (x1, y), (x1, top)], 10.),
            WireEnd::Tool(ix),
        ));
    }
    out
}

#[derive(Clone, Copy, PartialEq)]
enum WireEnd {
    User,
    Files,
    Tool(usize),
}

/// Set how much a flex child grows, from a zero basis.
fn grow(mut el: AnyElementDiv, by: f32) -> AnyElementDiv {
    el.style().flex_grow = Some(by);
    el.style().flex_shrink = Some(1.);
    el.style().flex_basis = Some(px(0.).into());
    el.style().min_size.width = Some(px(0.).into());
    el
}

type AnyElementDiv = isonomic_ui::Div;

mod render_agent;
mod render_pop;
mod state;

#[cfg(test)]
mod tests;
