// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent fleet: several agents side by side, each summing up its sub-agents.
//!
//! The bar on top adds up the whole fleet: agents, sub-agents, how many run,
//! how many need you and what it all costs. Every main agent is a card with
//! its status, task and a ring that shows how its sub-agents stand. Opening
//! one shows its sub-agents in a second column beside it, joined by branch
//! lines, while the other cards fade back; opening another swaps them.
//!
//! A sub-agent with tasks, a question for you or an error opens a small window
//! under its card with its tasks and, where it needs you, the answer buttons.
//!
//! Keys: every main agent is a Tab stop; Up and Down move between them, Home
//! and End jump to the ends, Enter or Space opens or folds the one with
//! focus, and Escape closes a sub-agent's window.

use std::time::Duration;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::{Presence, PressableExt as _, transition};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, PressTintExt as _, Sizable as _, StyledExt as _, ThemeStyled as _,
    h_flex, look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, ClickEvent, Context, ElementId, EventEmitter, FocusHandle, Focusable, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::common::{ease, ease_out, over, paint_share_ring};

/// Fixed height of a main agent's card.
const MAIN_H: f32 = 96.;
/// Fixed height of a sub-agent's card.
const SUB_H: f32 = 94.;
/// Space between sub-agent cards.
const SUB_GAP: f32 = 10.;
/// How far a nested sub-agent sits in from its parent.
const INDENT: f32 = 32.;
/// The gap between the main agents and their sub-agents, where the branch
/// lines run.
const COLUMN_GAP: f32 = 36.;
/// Space between main agent cards.
const MAIN_GAP: f32 = 8.;
/// Where a line meets a sub-agent's card, from its top.
const ELBOW: f32 = 22.;

/// Where an agent stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FleetStatus {
    /// Not started yet.
    #[default]
    Queued,
    /// At work.
    Running,
    /// Waiting for you to decide something.
    Waiting,
    /// Finished.
    Done,
    /// Stopped with an error.
    Failed,
    /// Stopped on purpose.
    Stopped,
}

/// One task a sub-agent worked through.
#[derive(Debug, Clone, PartialEq)]
pub struct FleetStep {
    /// What the task was.
    pub title: SharedString,
    /// Where it stands.
    pub status: FleetStatus,
    /// How long it took, such as "1m 12s".
    pub took: Option<SharedString>,
}

/// An agent of the fleet, main or sub.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FleetAgent {
    /// Unique in the fleet.
    pub id: SharedString,
    /// Its name.
    pub name: SharedString,
    /// What it was asked to do.
    pub task: SharedString,
    /// The model it runs on.
    pub model: Option<SharedString>,
    /// Where it stands.
    pub status: FleetStatus,
    /// Its own cost, in dollars.
    pub cost: f64,
    /// How long it has run.
    pub took: Option<Duration>,
    /// Marks of the tools it uses, shown as overlapping tiles.
    pub tools: Vec<AssetIcon>,
    /// The tasks it worked through.
    pub steps: Vec<FleetStep>,
    /// What a waiting agent needs you to decide.
    pub ask: Option<SharedString>,
    /// What went wrong for a failed agent.
    pub error: Option<SharedString>,
    /// Its sub-agents.
    pub children: Vec<FleetAgent>,
}

/// An answer given for a sub-agent that needs you or failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FleetAnswer {
    /// Go ahead with what it asked.
    Approve,
    /// Don't.
    Reject,
    /// Run it again.
    Retry,
    /// Leave it failed.
    Dismiss,
}

/// What the fleet reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FleetEvent {
    /// A main agent's tree was opened, or all were folded.
    Open(Option<SharedString>),
    /// An answer was given for a sub-agent.
    Answer(SharedString, FleetAnswer),
}

/// "$0.42", "$12.30".
pub fn format_cost(amount: f64) -> String {
    format!("${amount:.2}")
}

/// "14m 06s", "42s", "1h 02m".
pub fn format_took(took: Duration) -> String {
    let secs = took.as_secs();
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

/// What the line under a main agent says about its sub-agents, and the share
/// of them that are done for its ring.
pub fn summary(agent: &FleetAgent) -> (String, f32) {
    let kids = &agent.children;
    let total = kids.len();
    if total == 0 {
        return (agent.status.word().to_string(), 0.);
    }
    let count = |status: FleetStatus| kids.iter().filter(|kid| kid.status == status).count();
    let done = count(FleetStatus::Done);
    let share = done as f32 / total as f32;
    let waiting = count(FleetStatus::Waiting);
    let failed = count(FleetStatus::Failed);
    let running = count(FleetStatus::Running);
    let line = if waiting > 0 {
        format!("{waiting} needs you")
    } else if failed > 0 {
        format!("{failed} failed")
    } else if done == total {
        format!("All {total} done")
    } else {
        format!("{running}/{total} running")
    };
    (line, share)
}

/// The bar's totals: agents, sub-agents, running, needing you, and cost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FleetTotals {
    /// Main agents.
    pub agents: usize,
    /// Sub-agents at every depth.
    pub subagents: usize,
    /// Agents running, main and sub.
    pub running: usize,
    /// Agents waiting for you, main and sub.
    pub waiting: usize,
    /// Everything together, in dollars.
    pub cost: f64,
}

/// Add up a fleet.
pub fn totals(agents: &[FleetAgent]) -> FleetTotals {
    fn walk(agents: &[FleetAgent], totals: &mut FleetTotals, depth: usize) {
        for agent in agents {
            if depth > 0 {
                totals.subagents += 1;
            }
            totals.running += usize::from(agent.status == FleetStatus::Running);
            totals.waiting += usize::from(agent.status == FleetStatus::Waiting);
            totals.cost += agent.cost;
            walk(&agent.children, totals, depth + 1);
        }
    }
    let mut out = FleetTotals {
        agents: agents.len(),
        subagents: 0,
        running: 0,
        waiting: 0,
        cost: 0.,
    };
    walk(agents, &mut out, 0);
    out
}

/// Several agents side by side, one tree open at a time.
pub struct AgentFleet {
    title: SharedString,
    agents: Vec<FleetAgent>,
    open: Option<SharedString>,
    /// The sub-agent whose window is open.
    popped: Option<SharedString>,
    /// The main agent the arrows are on.
    cursor: usize,
    focus: FocusHandle,
    /// One Tab stop per main agent.
    leads: Vec<FocusHandle>,
}

// The fade dims the decoration. Apply it to each text color before
// checking contrast, since fading the entire card also dims its labels.
#[derive(Clone, Copy)]
struct CardInk {
    fade: f32,
    surface: Hsla,
}

impl CardInk {
    fn new(fade: f32, clickable: bool, cx: &App) -> Self {
        let page = cx.theme().background;
        let surface = if clickable {
            crate::common::held_surface(page, page, cx)
        } else {
            page
        };
        Self { fade, surface }
    }

    fn label(self, ink: Hsla, cx: &App) -> Hsla {
        crate::common::readable(ink.opacity(self.fade), self.surface, cx)
    }

    fn badge(self, status: FleetStatus, cx: &App) -> (Hsla, Hsla, Hsla) {
        let (ink, fill) = status.colors(cx);
        let page = cx.theme().background;
        let row = crate::common::held_surface(page, page, cx);
        let mark = ink.opacity(self.fade);
        let fill = fill.opacity(self.fade);
        (
            mark,
            fill,
            crate::common::readable(mark, row.blend(fill), cx),
        )
    }
}

/// The status chip: a mark and the status in words.
fn status_chip(status: FleetStatus, colors: CardInk, cx: &App) -> impl IntoElement {
    let (ink, fill, text) = colors.badge(status, cx);
    let icon = |name: AssetIcon| {
        Icon::new(name)
            .size(px(12.))
            .text_color(ink)
            .into_any_element()
    };
    let mark: AnyElement = match status {
        FleetStatus::Running => isonomic_ui::component::spinner::Spinner::new()
            .with_size(px(11.))
            .color(ink)
            .into_any_element(),
        FleetStatus::Done => icon(AssetIcon::Checkmark),
        FleetStatus::Waiting => icon(AssetIcon::WarningAlt),
        FleetStatus::Failed => icon(AssetIcon::Close),
        FleetStatus::Queued => icon(AssetIcon::Time),
        FleetStatus::Stopped => icon(AssetIcon::Stop),
    };
    h_flex()
        .flex_none()
        .gap(px(4.))
        .h(px(18.))
        .pl(px(4.))
        .pr(px(6.))
        .rounded(corner::sm(cx))
        .bg(fill)
        .text_color(text)
        .text_badge()
        .child(mark)
        .child(status.word())
}

/// Overlapping tiles with the tools' marks.
fn tool_tiles(tools: &[AssetIcon], fade: f32, cx: &App) -> impl IntoElement {
    let card = cx.theme().background;
    h_flex()
        .flex_none()
        .children(tools.iter().take(3).enumerate().map(|(ix, tool)| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(16.))
                .opacity(fade)
                .when(ix > 0, |this| this.ml(px(-4.)))
                .rounded(corner::sm(cx))
                .bg(card)
                .shadow(look::surface::resting(cx))
                .text_color(look::ink::icon(cx))
                .child(Icon::new(*tool).size(px(10.)))
        }))
        .when(tools.len() > 3, |this| {
            this.child(
                div()
                    .ml(px(-4.))
                    .h(px(16.))
                    .min_w(px(16.))
                    .px(px(3.))
                    .rounded(corner::sm(cx))
                    .bg(card)
                    .shadow(look::surface::resting(cx))
                    .text_size(px(9.))
                    .line_height(px(16.))
                    .font_semibold()
                    .text_color(crate::common::readable(
                        cx.theme().muted_foreground.opacity(fade),
                        card,
                        cx,
                    ))
                    .child(format!("+{}", tools.len() - 3)),
            )
        })
}

/// Name, model and status: the top of every card.
fn card_top(agent: &FleetAgent, colors: CardInk, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    h_flex()
        .items_start()
        .gap(px(8.))
        .min_w_0()
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(22.))
                .opacity(colors.fade)
                .rounded(corner::md(cx))
                .bg(theme.background)
                .shadow(look::surface::resting(cx))
                .text_color(look::ink::icon(cx))
                .child(Icon::new(AssetIcon::Bot).size(px(13.))),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .font_medium()
                        .text_color(colors.label(look::ink::strong(cx), cx))
                        .child(agent.name.clone()),
                )
                .children(agent.model.clone().map(|model| {
                    div()
                        .truncate()
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(colors.label(theme.muted_foreground, cx))
                        .child(model)
                })),
        )
        .child(status_chip(agent.status, colors, cx))
}

fn task_line(agent: &FleetAgent, colors: CardInk, cx: &App) -> impl IntoElement {
    h_flex()
        .gap(px(6.))
        .min_w_0()
        .text_caption()
        .text_color(colors.label(look::ink::muted(cx), cx))
        .when(!agent.tools.is_empty(), |this| {
            this.child(tool_tiles(&agent.tools, colors.fade, cx))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(agent.task.clone()),
        )
}

fn cost_line(cost: f64, took: Option<Duration>, colors: CardInk, cx: &App) -> impl IntoElement {
    h_flex()
        .flex_none()
        .gap(px(4.))
        .text_size(px(11.))
        .line_height(px(16.))
        .child(
            div()
                .font_medium()
                .text_color(colors.label(cx.theme().foreground, cx))
                .child(format_cost(cost)),
        )
        .children(took.map(|took| {
            div()
                .text_color(colors.label(cx.theme().muted_foreground, cx))
                .child(format!("· {}", format_took(took)))
        }))
}

/// A small button inside a card or its window, a Tab stop of its own.
fn small_button(
    id: ElementId,
    label: &'static str,
    primary: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let focus = window
        .use_keyed_state(
            ElementId::Name(format!("{id}-focus").into()),
            cx,
            |_, cx| cx.focus_handle().tab_stop(true),
        )
        .read(cx)
        .clone();
    let ring = focus.is_focused(window) && window.last_input_was_keyboard();
    let on_click = std::rc::Rc::new(on_click);
    let on_key = on_click.clone();
    let key_focus = focus.clone();
    let theme = cx.theme();
    div()
        .id(id)
        .track_focus(&focus)
        .when(ring, |this| this.focus_ring_style(window, cx))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if key_focus.is_focused(window)
                && matches!(event.keystroke.key.as_str(), "enter" | "space")
            {
                on_key(&ClickEvent::default(), window, cx);
                cx.stop_propagation();
            }
        })
        .role(Role::Button)
        .aria_label(label)
        .flex()
        .items_center()
        .h(px(20.))
        .px(px(8.))
        .rounded(corner::sm(cx))
        .text_badge()
        .map(|this| {
            if primary {
                this.text_color(theme.background)
                    .press_tint_on(theme.foreground, cx)
                    .bg(theme.foreground)
            } else {
                this.shadow(look::surface::resting(cx))
                    .text_color(theme.foreground)
                    .press_tint_on(theme.background, cx)
                    .bg(theme.background)
            }
        })
        .pressable(true)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |event, window, cx| on_click(event, window, cx))
        .child(label)
}

/// How tall a sub-agent's card stands with its own sub-agents under it.
fn block_height(agent: &FleetAgent) -> f32 {
    SUB_H
        + agent
            .children
            .iter()
            .map(|kid| SUB_GAP + block_height(kid))
            .sum::<f32>()
}

/// Where the line meets each of `agents`, stacked from `first` down, and
/// whether that card is quiet.
fn elbows(agents: &[FleetAgent], first: f32) -> Vec<(f32, bool)> {
    let mut y = first;
    agents
        .iter()
        .map(|kid| {
            let at = (y + ELBOW, kid.status.quiet());
            y += block_height(kid) + SUB_GAP;
            at
        })
        .collect()
}

/// A branch line from `from` across to `bend`'s x, down to its y and on into
/// the card at `to_x`, with rounded corners.
fn branch_line(
    from: gpui::Point<gpui::Pixels>,
    bend: gpui::Point<gpui::Pixels>,
    to_x: gpui::Pixels,
    color: Hsla,
    window: &mut Window,
) {
    let r = px(6.);
    let mut path = PathBuilder::stroke(px(1.5));
    path.move_to(from);
    let dy = bend.y - from.y;
    if dy.abs() < px(1.) {
        path.line_to(point(to_x, bend.y));
    } else {
        let down = if dy > px(0.) { r } else { -r };
        if bend.x - from.x > r {
            path.line_to(point(bend.x - r, from.y));
            path.curve_to(point(bend.x, from.y + down), point(bend.x, from.y));
        }
        path.line_to(point(bend.x, bend.y - down));
        path.curve_to(point(bend.x + r, bend.y), point(bend.x, bend.y));
        path.line_to(point(to_x, bend.y));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// The small ring where a line leaves a card.
fn port(at: gpui::Point<gpui::Pixels>, fill: Hsla, ring: Hsla, window: &mut Window) {
    let r = px(3.);
    let points: Vec<_> = (0..16)
        .map(|i| {
            let a = i as f32 / 16. * std::f32::consts::TAU;
            point(at.x + r * a.cos(), at.y + r * a.sin())
        })
        .collect();
    let mut dot = PathBuilder::fill();
    dot.add_polygon(&points, true);
    if let Ok(path) = dot.build() {
        window.paint_path(path, fill);
    }
    let mut edge = PathBuilder::stroke(px(1.5));
    edge.move_to(points[0]);
    for p in points.iter().skip(1) {
        edge.line_to(*p);
    }
    edge.line_to(points[0]);
    if let Ok(path) = edge.build() {
        window.paint_path(path, ring);
    }
}

mod render_sub;
mod render_window;
mod state;

#[cfg(test)]
mod tests;
