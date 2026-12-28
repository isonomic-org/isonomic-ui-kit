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
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, canvas, div, point,
    prelude::FluentBuilder as _, px,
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

impl OrgStatus {
    /// The status in words.
    pub fn word(self) -> &'static str {
        match self {
            Self::Working => "Working",
            Self::Waiting => "Waiting",
            Self::Idle => "Idle",
        }
    }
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

impl OrgNode {
    fn new(kind: OrgKind, id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            kind,
            name: name.into(),
            parent: None,
            role: None,
            model: None,
            tools: Vec::new(),
            status: OrgStatus::Idle,
            task: None,
            color: None,
        }
    }

    /// A person.
    pub fn person(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self::new(OrgKind::Person, id, name)
    }

    /// An agent.
    pub fn agent(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self::new(OrgKind::Agent, id, name)
    }

    /// Whom it reports to: a manager, an owner or the agent it runs under.
    /// Without one it sits at the top.
    pub fn parent(mut self, parent: impl Into<SharedString>) -> Self {
        self.parent = Some(parent.into());
        self
    }

    /// A person's role.
    pub fn role(mut self, role: impl Into<SharedString>) -> Self {
        self.role = Some(role.into());
        self
    }

    /// The model an agent runs on.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// A tool the agent uses. The first three show as tiles, then a count.
    pub fn tool(mut self, name: impl Into<SharedString>, icon: AssetIcon) -> Self {
        self.tools.push(OrgTool {
            name: name.into(),
            icon,
        });
        self
    }

    /// How the agent stands.
    pub fn status(mut self, status: OrgStatus) -> Self {
        self.status = status;
        self
    }

    /// What the agent is doing.
    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }

    /// The agent's colour, for its tile and mark.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// The card's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

/// An agent asking a person to decide something.
#[derive(Debug, Clone, PartialEq)]
pub struct OrgEscalation {
    id: SharedString,
    from: SharedString,
    to: Option<SharedString>,
    label: SharedString,
}

impl OrgEscalation {
    /// `from` asks the nearest person above it.
    pub fn new(
        id: impl Into<SharedString>,
        from: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            to: None,
            label: label.into(),
        }
    }

    /// Ask someone further up instead.
    pub fn to(mut self, to: impl Into<SharedString>) -> Self {
        self.to = Some(to.into());
        self
    }

    /// The escalation's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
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
    cursor: usize,
    open: Option<usize>,
    hovered: Option<usize>,
    focus: FocusHandle,
}

impl EventEmitter<OrgEvent> for AgentOrgChart {}

impl Focusable for AgentOrgChart {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AgentOrgChart {
    /// A chart of these cards.
    pub fn new(nodes: Vec<OrgNode>, cx: &mut Context<Self>) -> Self {
        let cursor = reading_order(&nodes).first().map_or(0, |(ix, _)| *ix);
        Self {
            nodes,
            escalations: Vec::new(),
            title: "Org chart".into(),
            list: false,
            cursor,
            open: None,
            hovered: None,
            focus: cx.focus_handle().tab_stop(true),
        }
    }

    /// The name in the bar. Defaults to "Org chart".
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// Lay the cards out as an indented list instead of a tree.
    pub fn list(mut self, list: bool) -> Self {
        self.list = list;
        self
    }

    /// Start with these escalations open.
    pub fn escalations(mut self, escalations: Vec<OrgEscalation>) -> Self {
        self.escalations = escalations;
        self
    }

    /// Replace the open escalations. A new one travels up the lines.
    pub fn set_escalations(&mut self, escalations: Vec<OrgEscalation>, cx: &mut Context<Self>) {
        self.escalations = escalations;
        cx.notify();
    }

    /// Replace the cards.
    pub fn set_nodes(&mut self, nodes: Vec<OrgNode>, cx: &mut Context<Self>) {
        self.nodes = nodes;
        self.cursor = self.cursor.min(self.nodes.len().saturating_sub(1));
        self.open = None;
        self.hovered = None;
        cx.notify();
    }

    /// The card whose details are open.
    pub fn opened(&self) -> Option<&SharedString> {
        self.open.map(|ix| &self.nodes[ix].id)
    }

    /// The card the keyboard is on.
    pub fn cursor(&self) -> Option<&SharedString> {
        self.nodes.get(self.cursor).map(|node| &node.id)
    }

    fn toggle(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.cursor = ix;
        self.open = if self.open == Some(ix) {
            None
        } else {
            Some(ix)
        };
        cx.emit(OrgEvent::Open(self.opened().cloned()));
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.nodes.is_empty() {
            return;
        }
        let order = reading_order(&self.nodes);
        let lay = layout(&self.nodes, self.list);
        let here = self.cursor;
        // Cards on the same level, left to right.
        let level = |ix: usize| {
            let depth = order
                .iter()
                .find(|(seen, _)| *seen == ix)
                .map_or(0, |(_, depth)| *depth);
            let mut row: Vec<usize> = order
                .iter()
                .filter(|(_, d)| *d == depth)
                .map(|(ix, _)| *ix)
                .collect();
            row.sort_by(|a, b| lay.at[*a].0.total_cmp(&lay.at[*b].0));
            row
        };
        let up = parent_of(&self.nodes, here);
        let down = children_of(&self.nodes, Some(here)).first().copied();
        let sideways = |step: isize| {
            let row = level(here);
            let pos = row.iter().position(|ix| *ix == here)? as isize + step;
            row.get(usize::try_from(pos).ok()?).copied()
        };
        let (back, forth, left, right) = if self.list {
            let pos = order.iter().position(|(ix, _)| *ix == here).unwrap_or(0);
            (
                pos.checked_sub(1).map(|p| order[p].0),
                order.get(pos + 1).map(|(ix, _)| *ix),
                up,
                down,
            )
        } else {
            (up, down, sideways(-1), sideways(1))
        };
        let target = match event.keystroke.key.as_str() {
            "escape" if self.open.is_some() => {
                self.open = None;
                cx.emit(OrgEvent::Open(None));
                cx.notify();
                cx.stop_propagation();
                return;
            }
            "up" => back,
            "down" => forth,
            "left" => left,
            "right" => right,
            "home" => order.first().map(|(ix, _)| *ix),
            "end" => order.last().map(|(ix, _)| *ix),
            "enter" | "space" => {
                self.toggle(here, cx);
                cx.stop_propagation();
                return;
            }
            _ => return,
        };
        if let Some(target) = target {
            self.cursor = target;
            if self.open.is_some() {
                self.open = None;
                cx.emit(OrgEvent::Open(None));
            }
        }
        cx.notify();
        cx.stop_propagation();
    }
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

impl AgentOrgChart {
    fn render_card(
        &self,
        ix: usize,
        (x, y): (f32, f32),
        lit: &[usize],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let node = &self.nodes[ix];
        let theme = cx.theme().clone();
        let still = cx.reduce_motion();
        let amber = theme.warning;
        let status = shown_status(&self.nodes, ix, &self.escalations);
        let asks: Vec<&OrgEscalation> = self
            .escalations
            .iter()
            .filter(|esc| escalation_target(&self.nodes, esc) == Some(ix))
            .collect();
        let asking = node.kind == OrgKind::Agent
            && self
                .escalations
                .iter()
                .any(|esc| esc.from.as_ref() == node.id.as_ref());
        // The ring marks the keyboard cursor, so a click alone draws none.
        let focused =
            self.focus.is_focused(window) && window.last_input_was_keyboard() && self.cursor == ix;
        let on = lit.contains(&ix);
        let dim = !lit.is_empty() && !on;
        let fade = transition(
            ElementId::Name(format!("org-dim-{}", node.id).into()),
            if dim { 0.45_f32 } else { 1. },
            over(240, ease()),
            window,
            cx,
        );
        let lift = transition(
            ElementId::Name(format!("org-lift-{}", node.id).into()),
            if on && !self.list { 1.0_f32 } else { 0. },
            over(240, ease()),
            window,
            cx,
        );
        let order = reading_order(&self.nodes)
            .iter()
            .position(|(seen, _)| *seen == ix)
            .unwrap_or(0);
        let grown = Presence::new(ElementId::Name(format!("org-in-{}", node.id).into()), true)
            .transition(over(360, settle()).delay(Duration::from_millis(60 * order.min(12) as u64)))
            .sample(window, cx)
            .progress;

        // Opaque, so the shadow underneath does not show through the tray.
        let tray = theme.background.blend(theme.secondary);
        let surface = theme.background;
        let muted = look::ink::muted(cx);
        let sub_text = match node.kind {
            OrgKind::Person => node.role.clone(),
            OrgKind::Agent => node.model.clone(),
        };

        let top =
            h_flex()
                .relative()
                .h(px(TOP_H))
                .px(px(10.))
                .gap(px(9.))
                .rounded(corner::container(cx))
                .bg(surface)
                .shadow(look::surface::resting(cx))
                .when(!asks.is_empty(), |this| {
                    this.bg(look::mix(surface, amber, 0.08))
                        .border_1()
                        .border_color(amber.opacity(0.35))
                })
                .when(node.kind == OrgKind::Agent && asks.is_empty(), |this| {
                    let color = node.color.unwrap_or(theme.info);
                    this.bg(look::mix(surface, color, 0.05))
                        .border_1()
                        .border_color(color.opacity(0.26))
                })
                .child(
                    div()
                        .relative()
                        .flex_none()
                        .child(lead(node, 30., status == OrgStatus::Working, still, cx))
                        .when(asking || !asks.is_empty(), |this| {
                            let size = if node.kind == OrgKind::Person { 7. } else { 9. };
                            let edge = if node.kind == OrgKind::Person {
                                0.
                            } else {
                                -2.
                            };
                            this.child(
                                div()
                                    .absolute()
                                    .top(px(edge))
                                    .right(px(edge))
                                    .size(px(size))
                                    .rounded_full_style(cx)
                                    .bg(amber)
                                    .border_2()
                                    .border_color(surface),
                            )
                        }),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(13.))
                                .line_height(px(17.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look::ink::strong(cx))
                                .child(node.name.clone()),
                        )
                        .children(sub_text.map(|sub| {
                            div().truncate().text_caption().text_color(muted).child(sub)
                        })),
                );

        let foot =
            match node.kind {
                OrgKind::Person => {
                    let first_ask = asks.first().map(|esc| {
                        find(&self.nodes, &esc.from)
                            .map(|from| self.nodes[from].name.clone())
                            .unwrap_or_else(|| esc.from.clone())
                    });
                    match first_ask {
                        Some(from) => h_flex()
                            .gap(px(6.))
                            .flex_1()
                            .min_w_0()
                            .text_color(amber)
                            .font_weight(FontWeight::MEDIUM)
                            .child(div().min_w_0().truncate().child(format!("{from} asks")))
                            .child(div().flex_none().ml_auto().child("\u{2192}"))
                            .into_any_element(),
                        None => {
                            let kids = children_of(&self.nodes, Some(ix));
                            h_flex()
                                .gap(px(6.))
                                .min_w_0()
                                .when(!kids.is_empty(), |this| {
                                    this.child(h_flex().flex_none().gap(px(2.)).children(
                                        kids.iter().take(3).map(|&kid| {
                                            lead(&self.nodes[kid], 14., false, true, cx)
                                        }),
                                    ))
                                })
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if kids.is_empty() {
                                            look::ink::faint(cx)
                                        } else {
                                            theme.muted_foreground
                                        })
                                        .child(foot_line(&self.nodes, ix)),
                                )
                                .into_any_element()
                        }
                    }
                }
                OrgKind::Agent => h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(tool_tiles(&node.tools, tray, cx))
                    .when(node.tools.len() > 3, |this| {
                        this.child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(muted)
                                .child(format!("+{}", node.tools.len() - 3)),
                        )
                    })
                    .when(node.tools.is_empty(), |this| {
                        this.child(div().text_color(look::ink::faint(cx)).child("No tools"))
                    })
                    .child(
                        div()
                            .flex_none()
                            .ml_auto()
                            .font_weight(FontWeight::MEDIUM)
                            .map(|this| match status {
                                OrgStatus::Waiting => this
                                    .h(px(18.))
                                    .mr(px(-4.))
                                    .px(px(5.))
                                    .rounded(corner::sm(cx))
                                    .bg(amber.opacity(0.14))
                                    .line_height(px(18.))
                                    .text_color(amber),
                                OrgStatus::Idle => this.text_color(look::ink::faint(cx)),
                                OrgStatus::Working => this.text_color(theme.muted_foreground),
                            })
                            .child(status.word()),
                    )
                    .into_any_element(),
            };

        let entity = cx.entity().downgrade();
        let hover_entity = entity.clone();
        div()
            .id(ElementId::Name(format!("org-card-{}", node.id).into()))
            .test_support()
            .role(Role::TreeItem)
            .aria_label(spoken(&self.nodes, ix, &self.escalations))
            .aria_expanded(self.open == Some(ix))
            .absolute()
            .left(px(x))
            .top(px(y - lift + 4. * (1. - grown)))
            .w(px(CARD_W))
            .h(px(CARD_H))
            .flex()
            .flex_col()
            .rounded(corner::container(cx))
            .bg(tray)
            .shadow(if on {
                look::surface::resting_hover(cx)
            } else {
                look::surface::resting(cx)
            })
            .opacity(fade * grown)
            .cursor_pointer()
            .press_tint_on(tray, cx)
            .when(focused, |this| this.border_2().border_color(theme.ring))
            .on_hover(move |hovered, _, cx| {
                let hovered = *hovered;
                _ = hover_entity.update(cx, |this, cx| {
                    let next = if hovered {
                        Some(ix)
                    } else if this.hovered == Some(ix) {
                        None
                    } else {
                        this.hovered
                    };
                    if next != this.hovered {
                        this.hovered = next;
                        cx.notify();
                    }
                });
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_: &ClickEvent, window, cx| {
                _ = entity.update(cx, |this, cx| {
                    this.focus.focus(window, cx);
                    this.toggle(ix, cx);
                });
            })
            .child(top)
            .child(
                h_flex()
                    .h(px(CARD_H - TOP_H))
                    .px(px(10.))
                    .gap(px(6.))
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .text_color(muted)
                    .child(foot),
            )
            .into_any_element()
    }

    fn render_details(
        &self,
        ix: usize,
        (x, y): (f32, f32),
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let node = &self.nodes[ix];
        let theme = cx.theme().clone();
        let amber = theme.warning;
        let still = cx.reduce_motion();
        let shown = Presence::new(ElementId::Name("org-details".into()), true)
            .transition(over(180, settle()))
            .sample(window, cx)
            .progress;
        let left = (x + CARD_W / 2. - POP_W / 2.).clamp(0., (width - POP_W).max(0.));
        let asks: Vec<OrgEscalation> = self
            .escalations
            .iter()
            .filter(|esc| escalation_target(&self.nodes, esc) == Some(ix))
            .cloned()
            .collect();
        let status = shown_status(&self.nodes, ix, &self.escalations);
        let muted = look::ink::muted(cx);
        let ink = look::ink::strong(cx);

        let fact = |label: &'static str, value: AnyElement| {
            h_flex()
                .items_start()
                .gap(px(8.))
                .text_size(px(12.))
                .line_height(px(18.))
                .child(div().w(px(76.)).flex_none().text_color(muted).child(label))
                .child(div().flex_1().min_w_0().text_color(ink).child(value))
        };
        let mut facts: Vec<AnyElement> = Vec::new();
        if node.kind == OrgKind::Agent {
            facts.push(fact("Status", status.word().into_any_element()).into_any_element());
            if let Some(task) = &node.task {
                facts.push(
                    fact(
                        "Task",
                        div()
                            .line_clamp(2)
                            .text_ellipsis()
                            .child(task.clone())
                            .into_any_element(),
                    )
                    .into_any_element(),
                );
            }
        }
        if let Some(up) = parent_of(&self.nodes, ix) {
            facts.push(
                fact(
                    if node.kind == OrgKind::Agent && self.nodes[up].kind == OrgKind::Person {
                        "Owner"
                    } else {
                        "Reports to"
                    },
                    h_flex()
                        .gap(px(6.))
                        .child(lead(&self.nodes[up], 18., false, true, cx))
                        .child(div().truncate().child(self.nodes[up].name.clone()))
                        .into_any_element(),
                )
                .into_any_element(),
            );
        }
        let kids = children_of(&self.nodes, Some(ix));

        let button = |esc: &OrgEscalation, approve: bool, cx: &mut Context<Self>| {
            let entity = cx.entity().downgrade();
            let id = esc.id.clone();
            let label = if approve { "Approve" } else { "Reply" };
            div()
                .id(ElementId::Name(format!("org-{label}-{}", esc.id).into()))
                .test_support()
                .role(Role::Button)
                .aria_label(label)
                .flex()
                .items_center()
                .h(px(24.))
                .px(px(7.))
                .rounded(corner::sm(cx))
                .text_caption()
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .map(|this| {
                    if approve {
                        this.bg(ink).text_color(theme.background)
                    } else {
                        this.bg(theme.background)
                            .text_color(ink)
                            .shadow(look::surface::resting(cx))
                    }
                })
                .press_tint_on(if approve { ink } else { theme.background }, cx)
                .on_click(move |_: &ClickEvent, _, cx| {
                    let id = id.clone();
                    _ = entity.update(cx, |_, cx| {
                        cx.emit(if approve {
                            OrgEvent::Approve(id)
                        } else {
                            OrgEvent::Reply(id)
                        });
                    });
                })
                .child(label)
        };

        let mut ask_boxes = Vec::new();
        for esc in &asks {
            let from = find(&self.nodes, &esc.from);
            ask_boxes.push(
                v_flex()
                    .mt(px(10.))
                    .p(px(10.))
                    .gap(px(4.))
                    .rounded(corner::lg(cx))
                    .bg(look::mix(theme.background, amber, 0.08))
                    .border_1()
                    .border_color(amber.opacity(0.35))
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .children(
                                from.map(|from| lead(&self.nodes[from], 18., false, still, cx)),
                            )
                            .child(div().truncate().text_caption().text_color(amber).child(
                                format!(
                                    "{} asks",
                                    from.map_or(esc.from.clone(), |from| {
                                        self.nodes[from].name.clone()
                                    })
                                ),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(ink)
                            .line_clamp(3)
                            .text_ellipsis()
                            .child(esc.label.clone()),
                    )
                    .child(
                        h_flex()
                            .justify_end()
                            .gap(px(6.))
                            .mt(px(4.))
                            .child(button(esc, false, cx))
                            .child(button(esc, true, cx)),
                    )
                    .into_any_element(),
            );
        }

        v_flex()
            .id("org-details")
            .test_support()
            .role(Role::Dialog)
            .aria_label(format!("{} details", node.name))
            .absolute()
            .left(px(left))
            .top(px(y + CARD_H + 8. - 4. * (1. - shown)))
            .w(px(POP_W))
            .p(px(12.))
            .rounded(corner::xl(cx))
            .bg(theme.popover)
            .shadow(look::surface::floating(cx))
            .opacity(shown)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .gap(px(9.))
                    .child(lead(node, 28., status == OrgStatus::Working, still, cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(ink)
                                    .child(node.name.clone()),
                            )
                            .child(div().truncate().text_caption().text_color(muted).child(
                                match node.kind {
                                    OrgKind::Person => node.role.clone().unwrap_or_default(),
                                    OrgKind::Agent => node.model.clone().unwrap_or_default(),
                                },
                            )),
                    ),
            )
            .children(ask_boxes)
            .when(!facts.is_empty(), |this| {
                this.child(
                    v_flex()
                        .mt(px(10.))
                        .pt(px(10.))
                        .gap(px(6.))
                        .border_t_1()
                        .border_color(look::ink::hairline(cx))
                        .children(facts),
                )
            })
            .when(!node.tools.is_empty(), |this| {
                this.child(
                    div()
                        .mt(px(10.))
                        .pt(px(10.))
                        .border_t_1()
                        .border_color(look::ink::hairline(cx))
                        .text_caption()
                        .text_color(muted)
                        .child("Tools"),
                )
                .child(h_flex().flex_wrap().mt(px(8.)).gap_y(px(6.)).children(
                    node.tools.iter().map(|tool| {
                        h_flex()
                            .w(px((POP_W - 24. - 10.) / 2.))
                            .h(px(20.))
                            .gap(px(7.))
                            .text_caption()
                            .text_color(ink)
                            .child(tool_tiles(std::slice::from_ref(tool), theme.popover, cx))
                            .child(div().truncate().child(tool.name.clone()))
                    }),
                ))
            })
            .when(!kids.is_empty(), |this| {
                this.child(
                    div()
                        .mt(px(10.))
                        .pt(px(10.))
                        .border_t_1()
                        .border_color(look::ink::hairline(cx))
                        .text_caption()
                        .text_color(muted)
                        .child(foot_line(&self.nodes, ix)),
                )
                .child(
                    v_flex()
                        .mt(px(6.))
                        .gap(px(2.))
                        .children(kids.iter().map(|&kid| {
                            let status = shown_status(&self.nodes, kid, &self.escalations);
                            h_flex()
                                .h(px(26.))
                                .gap(px(7.))
                                .text_caption()
                                .text_color(ink)
                                .child(lead(&self.nodes[kid], 18., false, true, cx))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .child(self.nodes[kid].name.clone()),
                                )
                                .when(self.nodes[kid].kind == OrgKind::Agent, |this| {
                                    this.child(
                                        div()
                                            .flex_none()
                                            .text_color(match status {
                                                OrgStatus::Waiting => amber,
                                                OrgStatus::Idle => look::ink::faint(cx),
                                                OrgStatus::Working => theme.muted_foreground,
                                            })
                                            .child(status.word()),
                                    )
                                })
                        })),
                )
            })
            .into_any_element()
    }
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

impl Render for AgentOrgChart {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let amber = theme.warning;
        let lay = layout(&self.nodes, self.list);
        let focused = self.focus.is_focused(window);
        // The chain under the pointer, or under the keyboard, comes forward.
        let lit: Vec<usize> = match (self.hovered, focused) {
            (Some(ix), _) if ix < self.nodes.len() => chain(&self.nodes, ix),
            (None, true) if self.cursor < self.nodes.len() => chain(&self.nodes, self.cursor),
            _ => Vec::new(),
        };

        // Lines, with the ones an escalation travels marked.
        let mut edges: Vec<(Vec<(f32, f32)>, bool, bool)> = Vec::new();
        let mut trails: Vec<(Vec<(f32, f32)>, f32)> = Vec::new();
        let mut escalated: Vec<(usize, usize)> = Vec::new();
        for esc in &self.escalations {
            let (Some(from), Some(to)) = (
                find(&self.nodes, &esc.from),
                escalation_target(&self.nodes, esc),
            ) else {
                continue;
            };
            let up = chain(&self.nodes, from);
            let mut path: Vec<(f32, f32)> = Vec::new();
            for pair in up.windows(2) {
                escalated.push((pair[1], pair[0]));
                let mut leg = edge_points(lay.at[pair[1]], lay.at[pair[0]], self.list);
                leg.reverse();
                if !path.is_empty() {
                    leg.remove(0);
                }
                path.extend(leg);
                if pair[1] == to {
                    break;
                }
            }
            let travelled =
                Presence::new(ElementId::Name(format!("org-esc-{}", esc.id).into()), true)
                    .transition(over(900, settle()))
                    .sample(window, cx)
                    .progress;
            if path.len() >= 2 {
                trails.push((path, travelled));
            }
        }
        for (kid, (x, y)) in lay.at.iter().enumerate() {
            if !lay.placed[kid] {
                continue;
            }
            let Some(up) = parent_of(&self.nodes, kid) else {
                continue;
            };
            if !lay.placed[up] {
                continue;
            }
            let on = lit.contains(&kid) && lit.contains(&up);
            let esc = escalated.contains(&(up, kid));
            edges.push((
                round_corners(&edge_points(lay.at[up], (*x, *y), self.list), 6.),
                on,
                esc,
            ));
        }
        // Pale grey lines, as the original draws them; the lit chain is a
        // step firmer.
        let edge = look::ink::faint_mark(cx);
        let edge_strong = look::ink::subtle(cx);
        let edge_dim = look::ink::hairline(cx);
        let any_lit = !lit.is_empty();
        let port_fill = theme.background;
        let lines = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let origin = bounds.origin;
                for (points, on, _) in &edges {
                    let color = if *on {
                        edge_strong
                    } else if any_lit {
                        edge_dim
                    } else {
                        edge
                    };
                    stroke(origin, points, color, window);
                    arrowhead(origin, points, color, window);
                }
                for (points, travelled) in &trails {
                    // The escalation's light runs up from the agent; the line
                    // behind it turns amber.
                    let done = partial(points, *travelled);
                    stroke(origin, &done, amber, window);
                }
                for (points, on, esc) in &edges {
                    let ring = if *esc {
                        amber
                    } else if *on {
                        edge_strong
                    } else {
                        edge
                    };
                    // The port sits just under the card, clear of its edge.
                    let (x, y) = points[0];
                    port(origin, (x, y + 4.), port_fill, ring, window);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();

        let placed: Vec<usize> = (0..self.nodes.len()).filter(|&ix| lay.placed[ix]).collect();
        let mut cards = Vec::new();
        for ix in placed {
            cards.push(self.render_card(ix, lay.at[ix], &lit, window, cx));
        }
        let details = self
            .open
            .filter(|ix| *ix < self.nodes.len() && lay.placed[*ix])
            .map(|ix| self.render_details(ix, lay.at[ix], lay.width, window, cx));

        let waiting = self.escalations.len();
        let entity = cx.entity().downgrade();
        let announce = self.escalations.last().and_then(|esc| {
            let from = find(&self.nodes, &esc.from)?;
            let to = escalation_target(&self.nodes, esc)?;
            Some(format!(
                "{} asks {}: {}",
                self.nodes[from].name, self.nodes[to].name, esc.label
            ))
        });

        v_flex()
            .id("agent-org-chart")
            .w_full()
            .text_body()
            .text_color(theme.foreground)
            .child(
                h_flex()
                    .min_h(px(20.))
                    .mb(px(18.))
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_none()
                            .truncate()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(self.title.clone()),
                    )
                    .child(
                        h_flex()
                            .ml_auto()
                            .min_w_0()
                            .gap(px(8.))
                            .when(waiting > 0, |this| {
                                this.child(
                                    div()
                                        .flex_none()
                                        .h(px(20.))
                                        .px(px(7.))
                                        .rounded(corner::md(cx))
                                        .bg(amber.opacity(0.14))
                                        .text_size(px(12.))
                                        .line_height(px(20.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(amber)
                                        .child(format!("{waiting} waiting")),
                                )
                            })
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_caption()
                                    .text_color(look::ink::muted(cx))
                                    .child(count_line(&self.nodes, &self.escalations)),
                            ),
                    ),
            )
            .child(
                div()
                    .id("org-chart-tree")
                    .test_support()
                    .track_focus(&self.focus)
                    .key_context("AgentOrgChart")
                    .on_key_down(cx.listener(Self::key_down))
                    .role(Role::Tree)
                    .aria_label(self.title.clone())
                    .w_full()
                    .flex()
                    .when(!self.list, |this| this.justify_center())
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        _ = entity.update(cx, |this, cx| {
                            if this.open.take().is_some() {
                                cx.emit(OrgEvent::Open(None));
                                cx.notify();
                            }
                        });
                    })
                    .child(if self.nodes.is_empty() {
                        div()
                            .w_full()
                            .py(px(24.))
                            .text_center()
                            .text_color(look::ink::muted(cx))
                            .child("Nobody in the chart yet")
                            .into_any_element()
                    } else {
                        div()
                            .relative()
                            .flex_none()
                            .w(px(lay.width))
                            .h(px(lay.height))
                            .child(lines)
                            .children(cards)
                            .children(details)
                            .into_any_element()
                    }),
            )
            .children(announce.map(|text| {
                div()
                    .id("org-announce")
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

    fn team() -> Vec<OrgNode> {
        vec![
            OrgNode::person("lena", "Lena Hoffmann").role("Operations lead"),
            OrgNode::person("noah", "Noah Bennett")
                .role("Support lead")
                .parent("lena"),
            OrgNode::agent("triage", "Triage")
                .parent("noah")
                .status(OrgStatus::Working),
            OrgNode::agent("refunds", "Refunds")
                .parent("noah")
                .status(OrgStatus::Working),
            OrgNode::person("mara", "Mara Lindqvist")
                .role("Engineering lead")
                .parent("lena"),
            OrgNode::agent("review", "Code review")
                .parent("mara")
                .status(OrgStatus::Working),
            OrgNode::agent("tests", "Test runner")
                .parent("review")
                .status(OrgStatus::Working),
            OrgNode::agent("docs", "Docs writer").parent("review"),
        ]
    }

    #[test]
    fn people_lead_people_and_own_agents() {
        let nodes = team();
        assert_eq!(foot_line(&nodes, 0), "Leads 2 people");
        assert_eq!(foot_line(&nodes, 1), "Owns 2 agents");
        assert_eq!(foot_line(&nodes, 4), "Owns 1 agent");
        assert_eq!(children_of(&nodes, None), vec![0]);
        assert_eq!(chain(&nodes, 6), vec![6, 5, 4, 0]);
    }

    #[test]
    fn an_escalation_goes_to_the_nearest_person_above() {
        let nodes = team();
        let esc = OrgEscalation::new("e1", "tests", "Skip the flaky test?");
        assert_eq!(escalation_target(&nodes, &esc), Some(4));
        let past = esc.clone().to("lena");
        assert_eq!(escalation_target(&nodes, &past), Some(0));
        assert_eq!(
            count_line(&nodes, &[]),
            "3 people · 4/5 working",
            "five agents, four of them at work"
        );
        assert_eq!(count_line(&nodes, &[esc]), "3 people · 3/5 working");
    }

    #[test]
    fn the_tree_centres_each_card_over_the_ones_under_it() {
        let nodes = team();
        let lay = layout(&nodes, false);
        // Noah's two agents, then Mara over Code review over its two.
        assert_eq!(lay.width, 4. * CARD_W + 3. * GAP);
        assert_eq!(lay.height, 4. * CARD_H + 3. * LEVEL_GAP);
        let centre = |ix: usize| lay.at[ix].0 + CARD_W / 2.;
        assert!((centre(1) - (centre(2) + centre(3)) / 2.).abs() < 0.01);
        assert!((centre(0) - lay.width / 2.).abs() < 0.01);
        assert_eq!(lay.at[6].1, 3. * (CARD_H + LEVEL_GAP));
    }

    #[test]
    fn the_list_indents_each_level() {
        let nodes = team();
        let lay = layout(&nodes, true);
        assert_eq!(lay.at[0], (0., 0.));
        assert_eq!(lay.at[1], (INDENT, CARD_H + ROW_GAP));
        assert_eq!(lay.at[6].0, 3. * INDENT);
        assert_eq!(lay.height, 8. * (CARD_H + ROW_GAP) - ROW_GAP);
    }

    #[test]
    fn a_light_runs_part_of_the_way() {
        let points = [(0., 0.), (0., 10.), (10., 10.)];
        assert_eq!(partial(&points, 0.5), vec![(0., 0.), (0., 10.)]);
        assert_eq!(partial(&points, 0.25), vec![(0., 0.), (0., 5.)]);
        assert_eq!(partial(&points, 1.), points.to_vec());
    }

    #[test]
    fn cards_read_what_they_show() {
        let nodes = team();
        let esc = OrgEscalation::new("e1", "refunds", "Refund 640 on order 48213?");
        assert_eq!(
            spoken(&nodes, 1, std::slice::from_ref(&esc)),
            "Noah Bennett, Support lead, Owns 2 agents, Refunds asks: Refund 640 on order 48213?"
        );
        assert_eq!(spoken(&nodes, 3, &[esc]), "Refunds, agent, waiting");
    }
}
