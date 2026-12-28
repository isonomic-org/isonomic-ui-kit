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

impl WorkbenchUser {
    /// A person and what they asked for.
    pub fn new(name: impl Into<SharedString>, message: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            message: message.into(),
        }
    }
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

impl WorkbenchAgent {
    /// An agent; its pixel mark comes from its id.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            subtitle: None,
            details: Vec::new(),
        }
    }

    /// The line under its name.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// A line in its info card.
    pub fn detail(
        mut self,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        self.details.push((label.into(), value.into()));
        self
    }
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

impl WorkbenchTool {
    /// A tool with its id, name and icon.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        icon: AssetIcon,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon,
            color: None,
            scope: None,
            last: None,
            when: None,
            details: Vec::new(),
        }
    }

    /// The icon's color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// What it may do and where, like "Read & send · work mail".
    pub fn scope(mut self, scope: impl Into<SharedString>) -> Self {
        self.scope = Some(scope.into());
        self
    }

    /// What it did last, and when.
    pub fn last(mut self, last: impl Into<SharedString>, when: impl Into<SharedString>) -> Self {
        self.last = Some(last.into());
        self.when = Some(when.into());
        self
    }

    /// A line in its info card.
    pub fn detail(
        mut self,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        self.details.push((label.into(), value.into()));
        self
    }

    /// The tool's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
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

impl WorkbenchFile {
    /// A file with its id and name; without an icon it shows a plain page.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon: None,
            color: None,
            meta: None,
            details: Vec::new(),
        }
    }

    /// Its icon and the icon's color.
    pub fn icon(mut self, icon: AssetIcon, color: Hsla) -> Self {
        self.icon = Some(icon);
        self.color = Some(color);
        self
    }

    /// A short note at the end of its row, like "48 KB".
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }

    /// A line in its info card.
    pub fn detail(
        mut self,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        self.details.push((label.into(), value.into()));
        self
    }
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

impl WorkbenchStep {
    /// A finished step.
    pub fn new(id: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            at: None,
            running: false,
        }
    }

    /// Where it reaches.
    pub fn at(mut self, at: StepAt) -> Self {
        self.at = Some(at);
        self
    }

    /// It reaches the tool with this id.
    pub fn tool(self, id: impl Into<SharedString>) -> Self {
        self.at(StepAt::Tool(id.into()))
    }

    /// Whether it still runs.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }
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

impl ToolState {
    /// The state in words.
    pub fn word(self) -> &'static str {
        match self {
            ToolState::Ready => "Ready",
            ToolState::Calling => "Calling",
            ToolState::Used => "Used",
        }
    }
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

impl EventEmitter<WorkbenchEvent> for AgentWorkbench {}

impl Focusable for AgentWorkbench {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AgentWorkbench {
    /// A workbench for this person and agent.
    pub fn new(user: WorkbenchUser, agent: WorkbenchAgent, cx: &mut Context<Self>) -> Self {
        Self {
            user,
            agent,
            tools: Vec::new(),
            files: Vec::new(),
            steps: Vec::new(),
            reading: None,
            done: false,
            title: "Agent at work".into(),
            open: None,
            shown: None,
            laps: 0,
            focus: cx.focus_handle(),
            handles: Vec::new(),
            width: Rc::new(Cell::new(0.)),
            spots: Rc::default(),
        }
    }

    /// The section's accessible name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// The tools it may call.
    pub fn tools(mut self, tools: Vec<WorkbenchTool>) -> Self {
        self.tools = tools;
        self
    }

    /// The files it was given.
    pub fn files(mut self, files: Vec<WorkbenchFile>) -> Self {
        self.files = files;
        self
    }

    /// What it did and does, oldest first.
    pub fn steps(mut self, steps: Vec<WorkbenchStep>) -> Self {
        self.steps = steps;
        self
    }

    /// Mark the run finished.
    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }

    /// Replace the steps.
    pub fn set_steps(&mut self, steps: Vec<WorkbenchStep>, cx: &mut Context<Self>) {
        self.steps = steps;
        cx.notify();
    }

    /// Replace the tools.
    pub fn set_tools(&mut self, tools: Vec<WorkbenchTool>, cx: &mut Context<Self>) {
        self.tools = tools;
        cx.notify();
    }

    /// Light up the file it reads now.
    pub fn set_reading(&mut self, reading: Option<SharedString>, cx: &mut Context<Self>) {
        self.reading = reading;
        cx.notify();
    }

    /// Mark the run finished, or not.
    pub fn set_done(&mut self, done: bool, cx: &mut Context<Self>) {
        self.done = done;
        cx.notify();
    }

    /// The info card that is open.
    pub fn opened(&self) -> Option<&WorkbenchTarget> {
        self.open.as_ref()
    }

    /// The focus handle of the button that opens this target's card.
    pub fn handle_for(&mut self, target: &WorkbenchTarget, cx: &mut App) -> FocusHandle {
        if let Some((_, handle)) = self.handles.iter().find(|(t, _)| t == target) {
            return handle.clone();
        }
        let handle = cx.focus_handle().tab_stop(true);
        self.handles.push((target.clone(), handle.clone()));
        handle
    }

    fn toggle(&mut self, target: WorkbenchTarget, cx: &mut Context<Self>) {
        if self.open.as_ref() == Some(&target) {
            self.open = None;
        } else {
            self.open = Some(target.clone());
            self.shown = Some(target);
            self.laps += 1;
        }
        cx.emit(WorkbenchEvent::Open(self.open.clone()));
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        if self.open.take().is_some() {
            cx.emit(WorkbenchEvent::Open(None));
            cx.notify();
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "escape" {
            return;
        }
        let Some(target) = self.open.clone() else {
            return;
        };
        self.close(cx);
        let handle = self.handle_for(&target, cx);
        handle.focus(window, cx);
        cx.stop_propagation();
    }

    /// Where the card for this target opens from, at the last paint.
    fn opener(&self, target: &WorkbenchTarget) -> Option<Bounds<Pixels>> {
        let spots = self.spots.borrow();
        match target {
            WorkbenchTarget::Agent => spots.agent,
            WorkbenchTarget::Tool(id) => {
                let ix = self.tools.iter().position(|t| &t.id == id)?;
                spots.tools.get(ix).copied().flatten()
            }
            WorkbenchTarget::File(id) => {
                let ix = self.files.iter().position(|f| &f.id == id)?;
                spots.rows.get(ix).copied().flatten()
            }
        }
    }

    fn key(&self, part: impl std::fmt::Display, cx: &App) -> ElementId {
        let _ = cx;
        ElementId::Name(format!("awb-{}-{part}", self.agent.id).into())
    }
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
        .text_color(fg)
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

impl AgentWorkbench {
    fn render_user(&self, cx: &App) -> AnyElement {
        card(cx)
            .flex()
            .flex_col()
            .gap(px(10.))
            .pt(px(12.))
            .px(px(14.))
            .pb(px(14.))
            .child(note(&self.spots, Slot::User))
            .child(
                h_flex()
                    .gap(px(8.))
                    .min_w_0()
                    .child(
                        Avatar::new()
                            .name(self.user.name.clone())
                            .with_size(px(26.)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(self.user.name.clone()),
                    ),
            )
            .child(
                well(cx)
                    .py(px(8.))
                    .px(px(10.))
                    .rounded_tl(corner::sm(cx))
                    .rounded_tr(corner::container(cx))
                    .rounded_b(corner::container(cx))
                    .child(
                        div()
                            .text_body()
                            .text_color(cx.theme().foreground)
                            .line_clamp(4)
                            .text_ellipsis()
                            .child(self.user.message.clone()),
                    ),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn opener_button(
        &mut self,
        base: isonomic_ui::Div,
        id: ElementId,
        target: WorkbenchTarget,
        name: &SharedString,
        pop: Option<AnyElement>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let handle = self.handle_for(&target, cx);
        let focused = handle.is_focused(window);
        let expanded = self.open.as_ref() == Some(&target);
        let entity = cx.entity().downgrade();
        let (_, held) = isonomic_ui::component::press_fills(cx.theme().background, cx);
        base.id(id)
            .test_support()
            .track_focus(&handle)
            .role(Role::Button)
            .aria_label(format!("{name} details"))
            .aria_expanded(expanded)
            .cursor_pointer()
            .active(move |this| this.bg(held))
            .when(focused && window.last_input_was_keyboard(), |this| {
                this.focus_ring_style(window, cx)
            })
            .on_click(move |_: &ClickEvent, _, cx| {
                let target = target.clone();
                _ = entity.update(cx, |this, cx| this.toggle(target, cx));
            })
            .children(pop)
            .into_any_element()
    }

    fn render_agent(
        &mut self,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let running = running_step(&self.steps, self.done).map(|s| s.id.clone());
        let busy = running.is_some();
        let state = agent_state(&self.steps, self.done);
        let chip = h_flex()
            .flex_none()
            .h(px(22.))
            .px(px(8.))
            .rounded(corner::md(cx))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .map(|this| match state {
                "Done" => this
                    .gap(px(4.))
                    .bg(theme.success.opacity(0.16))
                    .text_color(theme.success)
                    .child(Icon::new(AssetIcon::Checkmark).size(px(12.))),
                "Working" => this
                    .gap(px(6.))
                    .bg(theme.info.opacity(0.16))
                    .text_color(theme.info)
                    .when(busy, |this| {
                        this.child(Spinner::new().arc().with_size(px(12.)).color(theme.info))
                    }),
                _ => this
                    .bg(look::ink::wash_strong(cx))
                    .text_color(look::ink::muted(cx)),
            })
            .child(state);

        let shown = shown_steps(&self.steps);
        let mut rows: Vec<AnyElement> = Vec::new();
        if shown.is_empty() {
            rows.push(
                h_flex()
                    .h(px(24.))
                    .text_color(look::ink::muted(cx))
                    .child("Waiting for a request")
                    .into_any_element(),
            );
        }
        for step in shown {
            let live = running.as_ref() == Some(&step.id);
            let came = Presence::new(self.key(format!("step-{}", step.id), cx), true)
                .transition(over(320, ease()))
                .sample(window, cx)
                .progress;
            let text = step_text(step, self.done);
            rows.push(
                h_flex()
                    .id(self.key(format!("row-{}", step.id), cx))
                    .role(Role::Label)
                    .aria_label(if live {
                        format!("{text}, running")
                    } else {
                        text.to_string()
                    })
                    .relative()
                    .top(px(-8. * (1. - came)))
                    .opacity(came)
                    .h(px(24.))
                    .gap(px(8.))
                    .min_w_0()
                    .child(step_mark(live, 12., cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(if live {
                                theme.foreground
                            } else {
                                look::ink::muted(cx)
                            })
                            .child(if live && !still {
                                ShimmerText::new(text)
                                    .id(self.key(format!("shine-{}", step.id), cx))
                                    .into_any_element()
                            } else {
                                text.into_any_element()
                            }),
                    )
                    .children(step_logo(step.at.as_ref(), &self.tools, cx))
                    .into_any_element(),
            );
        }

        let name = self.agent.name.clone();
        let base = card(cx)
            .flex()
            .flex_col()
            .gap(px(10.))
            .pt(px(12.))
            .px(px(14.))
            .pb(px(14.))
            .shadow(look::surface::floating(cx))
            .child(note(&self.spots, Slot::Agent))
            .child(
                h_flex()
                    .gap(px(8.))
                    .min_w_0()
                    .child(tile(26., 7., cx).child(pixel_mark(
                        self.key("mark", cx),
                        &self.agent.id,
                        theme.info,
                        busy,
                        still,
                        3.,
                    )))
                    .child(who(name.clone(), self.agent.subtitle.clone(), cx))
                    .child(chip),
            )
            .child(
                well(cx)
                    .id(self.key("work", cx))
                    .role(Role::Log)
                    .aria_label("Steps")
                    .flex()
                    .flex_col()
                    .h(px(24. * ROWS as f32 + 12.))
                    .py(px(6.))
                    .px(px(10.))
                    .rounded(corner::lg(cx))
                    .overflow_hidden()
                    .text_body()
                    .children(rows),
            );
        let id = self.key("agent", cx);
        let pop = self.render_pop(&WorkbenchTarget::Agent, window, cx);
        self.opener_button(base, id, WorkbenchTarget::Agent, &name, pop, window, cx)
    }

    fn render_files(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let (shown, more) = if self.files.len() <= MOST {
            (self.files.len(), 0)
        } else {
            (MOST - 1, self.files.len() - (MOST - 1))
        };
        let mut rows = Vec::new();
        for ix in 0..shown {
            let file = self.files[ix].clone();
            let target = WorkbenchTarget::File(file.id.clone());
            let reading = self.reading.as_ref() == Some(&file.id);
            let open = self.open.as_ref() == Some(&target);
            let fill = look::ink::wash(cx);
            let base = h_flex()
                .relative()
                .h(px(28.))
                .px(px(4.))
                .gap(px(8.))
                .rounded(corner::md(cx))
                .min_w_0()
                .hover(move |s| s.bg(fill))
                .when(open, |this| this.bg(fill))
                .when(reading, |this| this.bg(theme.info.opacity(0.14)))
                .child(note(&self.spots, Slot::Row(ix)))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(16.))
                        .child(
                            Icon::new(file.icon.unwrap_or(AssetIcon::Document))
                                .size(px(15.))
                                .text_color(file.color.unwrap_or(look::ink::muted(cx))),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .text_color(theme.foreground)
                        .child(file.name.clone()),
                )
                .children(file.meta.clone().map(|meta| {
                    div()
                        .flex_none()
                        .text_size(px(12.))
                        .line_height(px(20.))
                        .text_color(look::ink::muted(cx))
                        .child(meta)
                }));
            let id = self.key(format!("file-{}", file.id), cx);
            let pop = self.render_pop(&target, window, cx);
            rows.push(self.opener_button(base, id, target.clone(), &file.name, pop, window, cx));
        }
        card(cx)
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(px(12.))
            .px(px(10.))
            .pb(px(10.))
            .child(note(&self.spots, Slot::Files))
            .child(
                h_flex()
                    .gap(px(10.))
                    .px(px(4.))
                    .min_w_0()
                    .child(
                        tile(30., 8., cx).child(
                            Icon::new(AssetIcon::Folder)
                                .size(px(18.))
                                .text_color(theme.info),
                        ),
                    )
                    .child(who(
                        "Uploaded files".into(),
                        Some(file_count(self.files.len()).into()),
                        cx,
                    )),
            )
            .child(v_flex().children(rows).when(more > 0, |this| {
                this.child(
                    div()
                        .pl(px(28.))
                        .text_size(px(12.))
                        .line_height(px(24.))
                        .text_color(look::ink::muted(cx))
                        .child(format!("+{more} more")),
                )
            }))
            .into_any_element()
    }

    fn render_tool(
        &mut self,
        ix: usize,
        still: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tool = self.tools[ix].clone();
        let state = tool_state(&self.steps, self.done, &tool.id);
        let now = (state == ToolState::Calling)
            .then(|| running_step(&self.steps, self.done))
            .flatten()
            .map(|step| step_text(step, self.done));
        let what: AnyElement = match now {
            Some(text) if !still => ShimmerText::new(text)
                .id(self.key(format!("tool-shine-{}", tool.id), cx))
                .into_any_element(),
            Some(text) => text.into_any_element(),
            None => tool
                .last
                .clone()
                .unwrap_or_else(|| "Nothing yet".into())
                .into_any_element(),
        };
        let calling = state == ToolState::Calling;
        let base = card(cx)
            .flex()
            .flex_col()
            .gap(px(10.))
            .py(px(12.))
            .px(px(14.))
            .child(note(&self.spots, Slot::Tool(ix)))
            .child(
                h_flex()
                    .items_start()
                    .gap(px(10.))
                    .min_w_0()
                    .child(
                        tile(30., 8., cx).child(
                            Icon::new(tool.icon)
                                .size(px(17.))
                                .text_color(tool.color.unwrap_or(look::ink::icon(cx))),
                        ),
                    )
                    .child(who(tool.name.clone(), tool.scope.clone(), cx))
                    .child(tag(state, cx)),
            )
            .child(
                h_flex()
                    .h(px(20.))
                    .gap(px(8.))
                    .min_w_0()
                    .text_size(px(12.))
                    .line_height(px(20.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(if calling {
                                cx.theme().foreground
                            } else {
                                look::ink::muted(cx)
                            })
                            .child(what),
                    )
                    .when(!calling, |this| {
                        this.children(tool.when.clone().map(|when| {
                            div()
                                .flex_none()
                                .text_color(look::ink::faint(cx))
                                .child(when)
                        }))
                    }),
            );
        let target = WorkbenchTarget::Tool(tool.id.clone());
        let id = self.key(format!("tool-{}", tool.id), cx);
        let pop = self.render_pop(&target, window, cx);
        self.opener_button(base, id, target, &tool.name, pop, window, cx)
    }

    fn render_more(&self, from: usize, cx: &App) -> AnyElement {
        let rest = &self.tools[from..];
        card(cx)
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(10.))
            .py(px(12.))
            .px(px(14.))
            .child(
                h_flex().children(rest.iter().take(3).enumerate().map(|(i, tool)| {
                    tile(30., 8., cx)
                        .when(i > 0, |this| this.ml(px(-6.)))
                        .child(
                            Icon::new(tool.icon)
                                .size(px(17.))
                                .text_color(tool.color.unwrap_or(look::ink::icon(cx))),
                        )
                })),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(20.))
                    .text_color(look::ink::muted(cx))
                    .child(format!("+{} more tools", rest.len())),
            )
            .into_any_element()
    }

    /// The info card for this target, while it is open or fading out.
    fn render_pop(
        &self,
        target: &WorkbenchTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.shown.as_ref() != Some(target) {
            return None;
        }
        let present = self.open.as_ref() == Some(target);
        let sample = Presence::new(self.key(format!("pop-{}", self.laps), cx), present)
            .transition(if present {
                over(180, ease_out())
            } else {
                Transition::new(Duration::from_millis(130))
            })
            .sample(window, cx);
        if !sample.should_render() {
            return None;
        }
        let p = sample.progress;
        let theme = cx.theme().clone();
        let muted = look::ink::muted(cx);
        let ink = theme.foreground;

        let (head, details, label, lines): (AnyElement, Vec<Detail>, &str, Vec<WorkbenchStep>) =
            match target {
                WorkbenchTarget::Agent => (
                    h_flex()
                        .gap(px(10.))
                        .px(px(2.))
                        .child(tile(26., 7., cx).child(pixel_mark(
                            self.key("pop-mark", cx),
                            &self.agent.id,
                            theme.info,
                            false,
                            true,
                            3.,
                        )))
                        .child(who(
                            self.agent.name.clone(),
                            self.agent.subtitle.clone(),
                            cx,
                        ))
                        .into_any_element(),
                    self.agent.details.clone(),
                    "Steps",
                    self.steps.clone(),
                ),
                WorkbenchTarget::Tool(id) => {
                    let tool = self.tools.iter().find(|t| &t.id == id)?;
                    let state = tool_state(&self.steps, self.done, id);
                    (
                        h_flex()
                            .gap(px(10.))
                            .px(px(2.))
                            .child(
                                tile(30., 8., cx).child(
                                    Icon::new(tool.icon)
                                        .size(px(17.))
                                        .text_color(tool.color.unwrap_or(look::ink::icon(cx))),
                                ),
                            )
                            .child(who(tool.name.clone(), tool.scope.clone(), cx))
                            .child(tag(state, cx))
                            .into_any_element(),
                        tool.details.clone(),
                        "For this request",
                        self.steps
                            .iter()
                            .filter(|s| matches!(&s.at, Some(StepAt::Tool(t)) if t == id))
                            .cloned()
                            .collect(),
                    )
                }
                WorkbenchTarget::File(id) => {
                    let file = self.files.iter().find(|f| &f.id == id)?;
                    (
                        h_flex()
                            .gap(px(10.))
                            .px(px(2.))
                            .child(
                                tile(30., 8., cx).child(
                                    Icon::new(file.icon.unwrap_or(AssetIcon::Document))
                                        .size(px(17.))
                                        .text_color(file.color.unwrap_or(muted)),
                                ),
                            )
                            .child(who(file.name.clone(), file.meta.clone(), cx))
                            .into_any_element(),
                        file.details.clone(),
                        "",
                        Vec::new(),
                    )
                }
            };
        let running = running_step(&self.steps, self.done).map(|s| s.id.clone());
        let is_file = matches!(target, WorkbenchTarget::File(_));
        let opener = self.opener(target);
        let entity = cx.entity().downgrade();
        let pop = v_flex()
            .id(self.key("pop", cx))
            .role(Role::Dialog)
            .aria_label(match target {
                WorkbenchTarget::Agent => format!("{} details", self.agent.name),
                _ => "Details".into(),
            })
            .absolute()
            .top(relative(1.))
            .mt(px(if is_file { 6. } else { 8. } - 4. * (1. - p)))
            .map(|this| {
                if is_file {
                    this.left(px(-10.)).right(px(-10.))
                } else {
                    this.left_0().w_full()
                }
            })
            .opacity(p)
            .gap(px(10.))
            .p(px(12.))
            .rounded(corner::xl(cx))
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .shadow(look::surface::floating(cx))
            .cursor_default()
            .on_click(|_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(move |event: &MouseDownEvent, _, cx| {
                // A press on the button that opened it is that button's to
                // handle: it closes the card itself.
                if opener.is_some_and(|b| b.contains(&event.position)) {
                    return;
                }
                _ = entity.update(cx, |this, cx| this.close(cx));
            })
            .child(head)
            .when(!details.is_empty(), |this| {
                this.child(
                    well(cx)
                        .flex()
                        .flex_col()
                        .py(px(4.))
                        .px(px(10.))
                        .rounded(corner::lg(cx))
                        .text_size(px(12.))
                        .line_height(px(24.))
                        .children(details.into_iter().map(|(label, value)| {
                            h_flex()
                                .gap(px(16.))
                                .min_w_0()
                                .child(div().flex_none().text_color(muted).child(label))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_right()
                                        .text_color(ink)
                                        .child(value),
                                )
                        })),
                )
            })
            .when(!label.is_empty(), |this| {
                this.child(
                    v_flex()
                        .gap(px(2.))
                        .px(px(2.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(18.))
                                .text_color(muted)
                                .child(label),
                        )
                        .map(|this| {
                            if lines.is_empty() {
                                this.child(
                                    div()
                                        .text_size(px(12.))
                                        .line_height(px(24.))
                                        .text_color(muted)
                                        .child("Nothing yet"),
                                )
                            } else {
                                this.children(lines.iter().map(|step| {
                                    let live = running.as_ref() == Some(&step.id);
                                    h_flex()
                                        .h(px(24.))
                                        .gap(px(8.))
                                        .min_w_0()
                                        .text_size(px(12.))
                                        .text_color(if live { ink } else { muted })
                                        .child(step_mark(live, 11., cx))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .child(step_text(step, self.done)),
                                        )
                                }))
                            }
                        }),
                )
            });
        Some(deferred(pop).with_priority(1).into_any_element())
    }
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

impl Render for AgentWorkbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let still = cx.reduce_motion();
        let width = self.width.get();
        let stacked = width > 0. && width < STACK_BELOW;
        let (tool_count, rest) = tool_spots(self.tools.len());

        // Forget where things were: a card that is no longer drawn has no spot.
        {
            let mut spots = self.spots.borrow_mut();
            spots.tools.truncate(tool_count);
            spots.rows.truncate(self.files.len().min(MOST));
        }

        let user = self.render_user(cx);
        let agent = self.render_agent(still, window, cx);
        let files = self.render_files(window, cx);
        let mut tools: Vec<AnyElement> = (0..tool_count)
            .map(|ix| self.render_tool(ix, still, window, cx))
            .collect();
        if rest > 0 {
            tools.push(self.render_more(tool_count, cx));
        }
        let spots_shown = tools.len();

        // The line in use, and which way the light runs on it.
        let active = running_step(&self.steps, self.done).and_then(|step| match &step.at {
            Some(StepAt::User) => Some(WireEnd::User),
            Some(StepAt::Files) => Some(WireEnd::Files),
            Some(StepAt::Tool(id)) => self
                .tools
                .iter()
                .take(tool_count)
                .position(|t| &t.id == id)
                .map(WireEnd::Tool),
            None => None,
        });
        let phase = Rc::new(Cell::new(0.));
        let spots = self.spots.clone();
        let blue = theme.info;
        // Pale blue connectors, as the original draws them; the one in use
        // is a step stronger.
        let wire = blue.opacity(0.32);
        let fill = theme.background;
        let lights = active.is_some() && !still;
        let shared = phase.clone();
        let wire_layer = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let spots = spots.borrow();
                let t = shared.get();
                for (points, end) in wires(&spots, tool_count) {
                    let on = active == Some(end);
                    stroke(
                        &points,
                        1.25,
                        if on { blue.opacity(0.55) } else { wire },
                        window,
                    );
                    if on && lights {
                        light(&points, t, blue, window);
                    }
                    let ring = if on { blue } else { blue.opacity(0.4) };
                    if let (Some(a), Some(b)) = (points.first(), points.last()) {
                        port(*a, fill, ring, window);
                        port(*b, fill, ring, window);
                    }
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let wire_layer = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(wire_layer);
        let wire_layer = if lights {
            wire_layer
                .with_animation(
                    self.key("light", cx),
                    Animation::new(LIGHT).repeat(),
                    move |this, t| {
                        phase.set(t);
                        this
                    },
                )
                .into_any_element()
        } else {
            wire_layer.into_any_element()
        };

        let measured = self.width.clone();
        let entity = cx.entity().downgrade();
        let ruler = canvas(
            move |bounds, _, _| f32::from(bounds.size.width),
            move |_, now, window, cx| {
                let before = measured.get();
                measured.set(now);
                if (before < STACK_BELOW) != (now < STACK_BELOW) || before == 0. {
                    _ = entity.update(cx, |_, cx| cx.notify());
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let gap = 16.;
        let column = ((width - 2. * gap) / 3.).max(0.);
        let tools_row = if stacked {
            v_flex().gap(px(12.)).children(tools).into_any_element()
        } else if spots_shown <= 2 && width > 0. {
            h_flex()
                .justify_center()
                .items_start()
                .gap(px(gap))
                .children(tools.into_iter().map(|t| div().w(px(column)).child(t)))
                .into_any_element()
        } else {
            h_flex()
                .items_start()
                .gap(px(gap))
                .children(tools.into_iter().map(|t| grow(div(), 1.).child(t)))
                .into_any_element()
        };

        let stage = if stacked {
            v_flex()
                .gap(px(12.))
                .child(user)
                .child(agent)
                .child(files)
                .child(tools_row)
                .into_any_element()
        } else {
            v_flex()
                .relative()
                .gap(px(64.))
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(36.))
                        .child(grow(div(), 1.).child(user))
                        .child(grow(div(), 1.45).child(agent))
                        .child(grow(div(), 1.1).child(files)),
                )
                .child(tools_row)
                .child(wire_layer)
                .into_any_element()
        };

        let announce = running_step(&self.steps, self.done)
            .map(|step| step_text(step, self.done))
            .or_else(|| self.done.then(|| "Done".into()));
        div()
            .id(self.key("root", cx))
            .role(Role::Region)
            .aria_label(self.title.clone())
            .key_context("AgentWorkbench")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key_down))
            .relative()
            .w_full()
            .text_body()
            .text_color(theme.foreground)
            .child(ruler)
            .child(stage)
            .children(announce.map(|text| {
                div()
                    .id(self.key("announce", cx))
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .absolute()
                    .size(px(1.))
                    .overflow_hidden()
                    .opacity(0.)
                    .child(text)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> Vec<WorkbenchStep> {
        vec![
            WorkbenchStep::new("a", "Reading the brief").at(StepAt::Files),
            WorkbenchStep::new("b", "Checking the calendar").tool("calendar"),
            WorkbenchStep::new("c", "Writing the reply")
                .tool("mail")
                .running(true),
        ]
    }

    #[test]
    fn tools_say_how_they_stand() {
        let steps = run();
        assert_eq!(tool_state(&steps, false, "mail"), ToolState::Calling);
        assert_eq!(tool_state(&steps, false, "calendar"), ToolState::Used);
        assert_eq!(tool_state(&steps, false, "drive"), ToolState::Ready);
        // Once finished nothing is called any more.
        assert_eq!(tool_state(&steps, true, "mail"), ToolState::Used);
        assert_eq!(agent_state(&steps, false), "Working");
        assert_eq!(agent_state(&steps, true), "Done");
        assert_eq!(agent_state(&[], false), "Ready");
    }

    #[test]
    fn the_work_area_shows_the_last_three_newest_first() {
        let mut steps = run();
        steps.push(WorkbenchStep::new("d", ""));
        let shown: Vec<&str> = shown_steps(&steps).iter().map(|s| s.id.as_ref()).collect();
        assert_eq!(shown, ["d", "c", "b"]);
        assert_eq!(step_text(&steps[3], false), "Done");
        assert_eq!(
            step_text(&WorkbenchStep::new("e", " ").running(true), false),
            "Working…"
        );
    }

    #[test]
    fn many_tools_sum_up_in_the_last_spot() {
        assert_eq!(tool_spots(3), (3, 0));
        assert_eq!(tool_spots(4), (4, 0));
        assert_eq!(tool_spots(6), (3, 3));
        assert_eq!(file_count(1), "1 file");
        assert_eq!(file_count(3), "3 files");
    }
}
