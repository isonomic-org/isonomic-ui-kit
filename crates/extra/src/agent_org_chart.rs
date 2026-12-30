// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent org chart: people and AI agents in one chart.
//!
//! People own agents, reporting lines run between them, and an agent that
//! needs a decision escalates up the lines to the person who owns it. Each
//! card shows who or what it is, what it works with and how it stands; a
//! person's card sums up whom they lead or which agents they own.
//!
//! An open escalation lights the line from the agent to its person in amber,
//! marks the agent as waiting and puts the request in the person's card.
//! Opening a card shows its details; with a request in it, Reply and Approve.
//!
//! Wide enough, the chart is a tree from the top down; [`AgentOrgChart::list`]
//! lays the same cards out as an indented list.
//!
//! Keys (one Tab stop): Up goes to whom the card reports to and Down to the
//! first one under it, Left and Right move along the same level, Home and End
//! jump to the top and the last card, Enter or Space opens the details and
//! Escape closes them.

use std::time::Duration;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::{Easing, Presence, transition};
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, avatar::Avatar, h_flex, look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, Bounds, ClickEvent, Context, ElementId, EventEmitter, FocusHandle, Focusable,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, Render, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _, px,
};

use crate::common::{ease, over, pixel_mark, round_corners};

/// Width of a card.
const CARD_W: f32 = 160.;
/// Height of a card: the 52px top and the 28px foot.
const CARD_H: f32 = 80.;
/// Height of a card's top part.
const TOP_H: f32 = 52.;
/// Space between cards side by side.
const GAP: f32 = 14.;
/// Space between levels of the tree.
const LEVEL_GAP: f32 = 36.;
/// Space between rows of the list.
const ROW_GAP: f32 = 8.;
/// How far each level of the list sits in.
const INDENT: f32 = 36.;
/// Width of a card's details.
const POP_W: f32 = 284.;

fn settle() -> Easing {
    Easing::cubic_bezier(0.32, 0.72, 0.0, 1.0).unwrap_or(Easing::Linear)
}

/// Whether a card is a person or an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrgKind {
    /// A person: a manager, a lead, the owner of agents.
    Person,
    /// An AI agent, owned by a person or run under another agent.
    Agent,
}

/// How an agent stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OrgStatus {
    /// At work.
    Working,
    /// Waiting on a person.
    Waiting,
    /// Nothing to do.
    #[default]
    Idle,
}

/// A tool an agent uses.
#[derive(Debug, Clone, PartialEq)]
pub struct OrgTool {
    name: SharedString,
    icon: AssetIcon,
}

/// One card in the chart.
#[derive(Debug, Clone, PartialEq)]
pub struct OrgNode {
    id: SharedString,
    kind: OrgKind,
    name: SharedString,
    parent: Option<SharedString>,
    role: Option<SharedString>,
    model: Option<SharedString>,
    tools: Vec<OrgTool>,
    status: OrgStatus,
    task: Option<SharedString>,
    color: Option<Hsla>,
}

/// An agent asking a person to decide something.
#[derive(Debug, Clone, PartialEq)]
pub struct OrgEscalation {
    id: SharedString,
    from: SharedString,
    to: Option<SharedString>,
    label: SharedString,
}

/// What the chart tells its owner.
#[derive(Debug, Clone, PartialEq)]
pub enum OrgEvent {
    /// A card's details opened, or closed (`None`).
    Open(Option<SharedString>),
    /// Approve was pressed on this escalation.
    Approve(SharedString),
    /// Reply was pressed on this escalation.
    Reply(SharedString),
}

/// The index of the card with this id.
fn find(nodes: &[OrgNode], id: &str) -> Option<usize> {
    nodes.iter().position(|node| node.id.as_ref() == id)
}

/// The index of the card a card reports to, if it is in the chart.
pub fn parent_of(nodes: &[OrgNode], ix: usize) -> Option<usize> {
    nodes[ix]
        .parent
        .as_ref()
        .and_then(|parent| find(nodes, parent))
}

/// The cards directly under a card, or the top cards for `None`.
pub fn children_of(nodes: &[OrgNode], ix: Option<usize>) -> Vec<usize> {
    (0..nodes.len())
        .filter(|&kid| parent_of(nodes, kid) == ix && Some(kid) != ix)
        .collect()
}

/// A card and everyone above it, nearest first.
pub fn chain(nodes: &[OrgNode], ix: usize) -> Vec<usize> {
    let mut out = vec![ix];
    let mut at = ix;
    while let Some(up) = parent_of(nodes, at) {
        if out.contains(&up) {
            break;
        }
        out.push(up);
        at = up;
    }
    out
}

/// Whom an escalation goes to: the person it names, or else the nearest
/// person above the agent.
pub fn escalation_target(nodes: &[OrgNode], escalation: &OrgEscalation) -> Option<usize> {
    if let Some(to) = &escalation.to {
        return find(nodes, to);
    }
    let from = find(nodes, &escalation.from)?;
    chain(nodes, from)
        .into_iter()
        .skip(1)
        .find(|&ix| nodes[ix].kind == OrgKind::Person)
}

/// The cards in reading order: each card, then everyone under it.
pub fn reading_order(nodes: &[OrgNode]) -> Vec<(usize, usize)> {
    fn walk(nodes: &[OrgNode], at: Option<usize>, depth: usize, out: &mut Vec<(usize, usize)>) {
        for kid in children_of(nodes, at) {
            if out.iter().any(|(seen, _)| *seen == kid) {
                continue;
            }
            out.push((kid, depth));
            walk(nodes, Some(kid), depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(nodes, None, 0, &mut out);
    out
}

/// What a person's foot says: whom they lead, or which agents they own.
pub fn foot_line(nodes: &[OrgNode], ix: usize) -> String {
    let kids = children_of(nodes, Some(ix));
    let people = kids
        .iter()
        .filter(|&&kid| nodes[kid].kind == OrgKind::Person)
        .count();
    let agents = kids.len() - people;
    match (people, agents) {
        (0, 0) => "No reports".into(),
        (0, 1) => "Owns 1 agent".into(),
        (0, n) => format!("Owns {n} agents"),
        (1, _) => "Leads 1 person".into(),
        (n, _) => format!("Leads {n} people"),
    }
}

/// The status an agent shows: waiting while it has an open escalation.
fn shown_status(nodes: &[OrgNode], ix: usize, escalations: &[OrgEscalation]) -> OrgStatus {
    if escalations
        .iter()
        .any(|esc| esc.from.as_ref() == nodes[ix].id.as_ref())
    {
        OrgStatus::Waiting
    } else {
        nodes[ix].status
    }
}

/// The bar's count: "3 people · 4/5 working".
pub fn count_line(nodes: &[OrgNode], escalations: &[OrgEscalation]) -> String {
    let people = nodes
        .iter()
        .filter(|node| node.kind == OrgKind::Person)
        .count();
    let agents = nodes.len() - people;
    let working = (0..nodes.len())
        .filter(|&ix| {
            nodes[ix].kind == OrgKind::Agent
                && shown_status(nodes, ix, escalations) == OrgStatus::Working
        })
        .count();
    format!(
        "{people} {} · {working}/{agents} working",
        if people == 1 { "person" } else { "people" }
    )
}

/// Where every card sits, and how big the chart is.
#[derive(Debug, Clone, PartialEq)]
pub struct OrgLayout {
    /// Top-left corner of each card, by index; cards outside the tree stay at
    /// the origin and are not drawn.
    pub at: Vec<(f32, f32)>,
    /// Whether each card is placed.
    pub placed: Vec<bool>,
    /// The chart's width.
    pub width: f32,
    /// The chart's height.
    pub height: f32,
}

/// Lay the cards out as a tree from the top down, or as an indented list.
pub fn layout(nodes: &[OrgNode], list: bool) -> OrgLayout {
    let mut at = vec![(0., 0.); nodes.len()];
    let mut placed = vec![false; nodes.len()];
    if list {
        let order = reading_order(nodes);
        let mut width: f32 = 0.;
        for (row, (ix, depth)) in order.iter().enumerate() {
            let x = *depth as f32 * INDENT;
            at[*ix] = (x, row as f32 * (CARD_H + ROW_GAP));
            placed[*ix] = true;
            width = width.max(x + CARD_W);
        }
        let rows = order.len() as f32;
        return OrgLayout {
            at,
            placed,
            width,
            height: (rows * (CARD_H + ROW_GAP) - ROW_GAP).max(0.),
        };
    }

    fn span(nodes: &[OrgNode], ix: usize, seen: &mut Vec<usize>) -> f32 {
        seen.push(ix);
        let kids: Vec<_> = children_of(nodes, Some(ix))
            .into_iter()
            .filter(|kid| !seen.contains(kid))
            .collect();
        if kids.is_empty() {
            return CARD_W;
        }
        let total: f32 = kids.iter().map(|&kid| span(nodes, kid, seen)).sum::<f32>()
            + GAP * (kids.len() - 1) as f32;
        total.max(CARD_W)
    }

    #[allow(clippy::too_many_arguments)]
    fn place(
        nodes: &[OrgNode],
        ix: usize,
        left: f32,
        depth: usize,
        at: &mut [(f32, f32)],
        placed: &mut [bool],
        deepest: &mut usize,
    ) {
        let mut seen = Vec::new();
        let width = span(nodes, ix, &mut seen);
        at[ix] = (
            left + (width - CARD_W) / 2.,
            depth as f32 * (CARD_H + LEVEL_GAP),
        );
        placed[ix] = true;
        *deepest = (*deepest).max(depth);
        let mut x = left;
        let kids = children_of(nodes, Some(ix));
        let inner: f32 = kids
            .iter()
            .map(|&kid| span(nodes, kid, &mut Vec::new()))
            .sum::<f32>()
            + GAP * kids.len().saturating_sub(1) as f32;
        x += (width - inner).max(0.) / 2.;
        for kid in kids {
            if placed[kid] {
                continue;
            }
            let kid_width = span(nodes, kid, &mut Vec::new());
            place(nodes, kid, x, depth + 1, at, placed, deepest);
            x += kid_width + GAP;
        }
    }

    let mut left = 0.;
    let mut deepest = 0;
    let roots = children_of(nodes, None);
    for root in &roots {
        let width = span(nodes, *root, &mut Vec::new());
        place(nodes, *root, left, 0, &mut at, &mut placed, &mut deepest);
        left += width + GAP;
    }
    OrgLayout {
        at,
        placed,
        width: (left - GAP).max(0.),
        height: if roots.is_empty() {
            0.
        } else {
            (deepest + 1) as f32 * (CARD_H + LEVEL_GAP) - LEVEL_GAP
        },
    }
}

/// The line from a card down to one under it, as points.
fn edge_points(from: (f32, f32), to: (f32, f32), list: bool) -> Vec<(f32, f32)> {
    if list {
        let x = from.0 + 18.;
        let y = to.1 + CARD_H / 2.;
        vec![(x, from.1 + CARD_H), (x, y), (to.0, y)]
    } else {
        let x = from.0 + CARD_W / 2.;
        let mid = from.1 + CARD_H + LEVEL_GAP / 2.;
        let end = to.0 + CARD_W / 2.;
        vec![(x, from.1 + CARD_H), (x, mid), (end, mid), (end, to.1)]
    }
}

/// The first `share` of a polyline's length.
fn partial(points: &[(f32, f32)], share: f32) -> Vec<(f32, f32)> {
    let lengths: Vec<f32> = points
        .windows(2)
        .map(|pair| ((pair[1].0 - pair[0].0).powi(2) + (pair[1].1 - pair[0].1).powi(2)).sqrt())
        .collect();
    let total: f32 = lengths.iter().sum();
    let mut left = total * share.clamp(0., 1.);
    let mut out = vec![points[0]];
    for (pair, length) in points.windows(2).zip(lengths) {
        if left >= length {
            out.push(pair[1]);
            left -= length;
            if left <= 0. {
                break;
            }
        } else {
            let t = if length > 0. { left / length } else { 0. };
            out.push((
                pair[0].0 + (pair[1].0 - pair[0].0) * t,
                pair[0].1 + (pair[1].1 - pair[0].1) * t,
            ));
            break;
        }
    }
    out
}

/// What a card reads as.
pub fn spoken(nodes: &[OrgNode], ix: usize, escalations: &[OrgEscalation]) -> String {
    let node = &nodes[ix];
    let mut parts = vec![node.name.to_string()];
    match node.kind {
        OrgKind::Person => {
            parts.extend(node.role.as_ref().map(|role| role.to_string()));
            parts.push(foot_line(nodes, ix));
            for esc in escalations {
                if escalation_target(nodes, esc) == Some(ix) {
                    let from = find(nodes, &esc.from)
                        .map(|from| nodes[from].name.to_string())
                        .unwrap_or_else(|| esc.from.to_string());
                    parts.push(format!("{from} asks: {}", esc.label));
                }
            }
        }
        OrgKind::Agent => {
            parts.push("agent".into());
            parts.extend(node.model.as_ref().map(|model| model.to_string()));
            parts.push(shown_status(nodes, ix, escalations).word().to_lowercase());
            if !node.tools.is_empty() {
                parts.push(format!(
                    "uses {}",
                    node.tools
                        .iter()
                        .map(|tool| tool.name.as_ref())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
    }
    parts.join(", ")
}

/// An org chart of people and their agents.
pub struct AgentOrgChart {
    nodes: Vec<OrgNode>,
    escalations: Vec<OrgEscalation>,
    title: SharedString,
    list: bool,
    viewport: crate::common::DiagramViewport,
    cursor: usize,
    open: Option<usize>,
    hovered: Option<usize>,
    focus: FocusHandle,
}

/// The round or square tile at the start of a card.
fn lead(node: &OrgNode, size: f32, busy: bool, still: bool, cx: &App) -> AnyElement {
    match node.kind {
        OrgKind::Person => div()
            .flex_none()
            .size(px(size))
            .rounded_full_style(cx)
            .overflow_hidden()
            .child(Avatar::new().name(node.name.clone()).with_size(px(size)))
            .into_any_element(),
        OrgKind::Agent => {
            let color = node.color.unwrap_or(cx.theme().info);
            let wash = if cx.theme().is_dark() { 0.16 } else { 0.11 };
            let cell = if size >= 24. { 3. } else { 1.75 };
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(size))
                .rounded(px(if size >= 24. { 8. } else { 3.5 }))
                .bg(color.opacity(wash))
                .border_1()
                .border_color(color.opacity(0.32))
                .child(pixel_mark(
                    ElementId::Name(format!("org-mark-{}-{size}", node.id).into()),
                    &node.name,
                    color,
                    busy,
                    still,
                    cell,
                ))
                .into_any_element()
        }
    }
}

/// White tiles for an agent's first three tools, then a count.
fn tool_tiles(tools: &[OrgTool], ring: Hsla, cx: &App) -> impl IntoElement {
    let (fill, ink) = (cx.theme().popover, cx.theme().popover_foreground);
    h_flex()
        .flex_none()
        .children(tools.iter().take(3).enumerate().map(|(i, tool)| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(18.))
                .when(i > 0, |this| this.ml(px(-5.)))
                .rounded(corner::sm(cx))
                .bg(fill)
                .border_1()
                .border_color(ring)
                .child(Icon::new(tool.icon).size(px(11.)).text_color(ink))
        }))
}

/// Paint a line through these points, in chart coordinates.
fn stroke(origin: Point<Pixels>, points: &[(f32, f32)], color: Hsla, window: &mut Window) {
    if points.len() < 2 {
        return;
    }
    let at = |(x, y): (f32, f32)| point(origin.x + px(x), origin.y + px(y));
    let mut path = PathBuilder::stroke(px(1.5));
    path.move_to(at(points[0]));
    for p in &points[1..] {
        path.line_to(at(*p));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// A small arrowhead at the end of a line, pointing along its last leg.
fn arrowhead(origin: Point<Pixels>, points: &[(f32, f32)], color: Hsla, window: &mut Window) {
    let [.., a, b] = points else {
        return;
    };
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2))
        .sqrt()
        .max(0.001);
    let (dx, dy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
    let at = |x: f32, y: f32| point(origin.x + px(x), origin.y + px(y));
    let tip = (b.0, b.1);
    let back = (tip.0 - dx * 5., tip.1 - dy * 5.);
    let mut head = PathBuilder::fill();
    head.add_polygon(
        &[
            at(tip.0, tip.1),
            at(back.0 - dy * 3.5, back.1 + dx * 3.5),
            at(back.0 + dy * 3.5, back.1 - dx * 3.5),
        ],
        true,
    );
    if let Ok(path) = head.build() {
        window.paint_path(path, color);
    }
}

/// A hollow dot where lines leave a card.
fn port(origin: Point<Pixels>, (x, y): (f32, f32), fill: Hsla, ring: Hsla, window: &mut Window) {
    use std::f32::consts::TAU;
    let center = point(origin.x + px(x), origin.y + px(y));
    let at = |r: f32, step: usize| {
        let angle = step as f32 / 24. * TAU;
        point(
            center.x + px(r * angle.cos()),
            center.y + px(r * angle.sin()),
        )
    };
    let mut dot = PathBuilder::fill();
    dot.add_polygon(&(0..24).map(|s| at(3.5, s)).collect::<Vec<_>>(), true);
    if let Ok(path) = dot.build() {
        window.paint_path(path, fill);
    }
    let mut edge = PathBuilder::stroke(px(1.5));
    edge.move_to(at(3., 0));
    for s in 1..=24 {
        edge.line_to(at(3., s));
    }
    if let Ok(path) = edge.build() {
        window.paint_path(path, ring);
    }
}

fn details_left(x: f32, chart: f32, view: f32, offset: f32, list: bool) -> f32 {
    let inset = if list {
        0.
    } else {
        (view - chart).max(0.) / 2.
    };
    let pan = offset.clamp((view - chart).min(0.), 0.);
    let local = (x + (CARD_W - POP_W) / 2.).clamp(0., (chart - POP_W).max(0.));
    (inset + pan + local).clamp(0., (view - POP_W).max(0.))
}

mod events;
mod render;
mod render_card;
mod render_details;
mod state;

#[cfg(test)]
mod tests;
