// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent state machine: one agent as a state diagram. Every state is a card
//! with the apps it uses, every transition a straight routed line (across,
//! down and back over the top, with rounded corners and a ring where it
//! leaves) carrying a count chip of how often the run took it, retries are
//! loops and the state the agent is in now glows.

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
    Animation, AnimationExt as _, AnyElement, App, Bounds, ElementId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::common::{panel, round_corners, stretch, wire_port};

type TimeFormat = Rc<dyn Fn(f64) -> String>;
type StateHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type SelectHandler = Rc<dyn Fn(Option<&MachineSelection>, &mut Window, &mut App)>;

/// Size of a state card.
const CARD_W: f32 = 152.;
const CARD_H: f32 = 58.;
/// Narrowest a card gets before the gaps stop shrinking.
const CARD_MIN: f32 = 108.;
/// Gaps between columns and rows.
const COL_GAP_MIN: f32 = 36.;
const COL_GAP_MAX: f32 = 64.;
const ROW_GAP: f32 = 58.;
/// Room for the start dot, and above and under the cards for the loops.
const LEAD: f32 = 28.;
const MARGIN: f32 = 46.;
/// How far a back line reaches, and what each nesting adds.
const REACH: f32 = 30.;
const NEST: f32 = 14.;

/// What a state is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StateKind {
    #[default]
    Normal,
    /// A person has to act: amber, and can be approved in its card.
    Waiting,
    Error,
    /// The end: green once reached.
    Final,
}

/// One state of the agent.
#[derive(Clone, Debug, PartialEq)]
pub struct MachineState {
    id: SharedString,
    label: SharedString,
    kind: StateKind,
    description: Option<SharedString>,
    color: Option<Hsla>,
    tools: Vec<SharedString>,
    apps: Vec<CatalogIcon>,
    time: Option<f64>,
    visits: Option<usize>,
    col: Option<usize>,
    row: Option<usize>,
}

/// A way from one state to another, or back into itself.
#[derive(Clone, Debug, PartialEq)]
pub struct MachineTransition {
    id: Option<SharedString>,
    from: SharedString,
    to: SharedString,
    label: SharedString,
    count: Option<usize>,
    detail: Option<SharedString>,
}

/// What a card opened on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MachineSelection {
    State(SharedString),
    Transition(SharedString),
}

/// A transition that made it through cleaning: indices into the states.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub id: SharedString,
    pub from: usize,
    pub to: usize,
    /// Index into the transitions as given.
    pub source: usize,
}

/// Keeps transitions between states that exist, once per id.
pub fn clean_transitions(states: &[MachineState], transitions: &[MachineTransition]) -> Vec<Link> {
    let find = |id: &SharedString| states.iter().position(|state| &state.id == id);
    let mut links: Vec<Link> = Vec::new();
    for (source, t) in transitions.iter().enumerate() {
        let (Some(from), Some(to)) = (find(&t.from), find(&t.to)) else {
            continue;
        };
        let id =
            t.id.clone()
                .unwrap_or_else(|| format!("{}-{}", t.from, t.to).into());
        if links.iter().any(|link| link.id == id) {
            continue;
        }
        links.push(Link {
            id,
            from,
            to,
            source,
        });
    }
    links
}

/// Puts every state on the grid: pinned ones where they're pinned, the rest
/// one column right of the furthest state that leads to them, in the first
/// free row. States nothing leads to go after the rest.
pub fn arrange(states: &[MachineState], links: &[Link]) -> Vec<(usize, usize)> {
    let count = states.len();
    let mut depth: Vec<Option<usize>> = vec![None; count];
    if count > 0 {
        depth[0] = Some(0);
        // Breadth first from the start state along every transition.
        let mut queue = vec![0];
        while let Some(at) = (!queue.is_empty()).then(|| queue.remove(0)) {
            for link in links.iter().filter(|l| l.from == at && l.to != at) {
                if depth[link.to].is_none() {
                    depth[link.to] = Some(depth[at].unwrap_or(0) + 1);
                    queue.push(link.to);
                }
            }
        }
    }
    let deepest = depth.iter().flatten().copied().max().unwrap_or(0);
    let mut taken: Vec<(usize, usize)> = states.iter().filter_map(|s| s.col.zip(s.row)).collect();
    let mut cells = vec![(0, 0); count];
    let mut loose = 0;
    for (ix, state) in states.iter().enumerate() {
        if let (Some(col), Some(row)) = (state.col, state.row) {
            cells[ix] = (col, row);
            continue;
        }
        let col = state.col.unwrap_or_else(|| match depth[ix] {
            Some(d) => d,
            None => {
                loose += 1;
                deepest + loose
            }
        });
        let mut row = state.row.unwrap_or(0);
        while taken.contains(&(col, row)) {
            row += 1;
        }
        taken.push((col, row));
        cells[ix] = (col, row);
    }
    cells
}

/// How a line runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Forward,
    Over,
    Under,
    Down,
    Up,
    Retry,
}

/// Where the cards and lines sit, in px from the diagram's top left.
#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    /// Left and top of every card, and the card width.
    pub cards: Vec<(f32, f32)>,
    pub card_w: f32,
    /// Per link: start, two control points, end, where its count sits, and
    /// how it runs.
    pub lines: Vec<([(f32, f32); 5], Route)>,
    pub height: f32,
    pub width: f32,
}

/// Lays the grid out in `width`, then routes every line: forward lines go
/// right, lines back go over the top where nothing sits above their ends
/// and underneath otherwise, and a retry is a loop on the card's top.
pub fn lay_out(cells: &[(usize, usize)], links: &[Link], width: f32) -> Geometry {
    let cols = cells.iter().map(|c| c.0 + 1).max().unwrap_or(0);
    let rows = cells.iter().map(|c| c.1 + 1).max().unwrap_or(0);
    let room = (width - LEAD).max(0.);
    let mut card_w = CARD_W;
    let mut gap = if cols > 1 {
        ((room - card_w * cols as f32) / (cols - 1) as f32).clamp(COL_GAP_MIN, COL_GAP_MAX)
    } else {
        0.
    };
    if cols > 0 && card_w * cols as f32 + gap * cols.saturating_sub(1) as f32 > room {
        card_w = ((room - gap * cols.saturating_sub(1) as f32) / cols as f32).max(CARD_MIN);
        if card_w * cols as f32 + gap * cols.saturating_sub(1) as f32 > room && cols > 1 {
            gap = ((room - card_w * cols as f32) / (cols - 1) as f32).max(16.);
        }
    }
    let used = LEAD + card_w * cols as f32 + gap * cols.saturating_sub(1) as f32;
    let left = LEAD + ((width - used) / 2.).max(0.);
    let x = |col: usize| left + col as f32 * (card_w + gap);
    let y = |row: usize| MARGIN + row as f32 * (CARD_H + ROW_GAP);
    let cards: Vec<(f32, f32)> = cells.iter().map(|&(c, r)| (x(c), y(r))).collect();

    let above_free = |ix: usize| {
        let (col, row) = cells[ix];
        !cells.iter().any(|&(c, r)| c == col && r < row)
    };
    let mut over_spans: Vec<(f32, f32)> = Vec::new();
    let mut under_spans: Vec<(f32, f32)> = Vec::new();
    let mut deepest_under: f32 = 0.;
    let lines = links
        .iter()
        .map(|link| {
            let (fx, fy) = cards[link.from];
            let (tx, ty) = cards[link.to];
            let (fc, fr) = cells[link.from];
            let (tc, tr) = cells[link.to];
            let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
            if link.from == link.to {
                let top = fy;
                let loop_x = fx + card_w * 0.8;
                let a = (loop_x + 10., top);
                let b = (loop_x - 10., top);
                return (
                    [
                        a,
                        (a.0, top - 22.),
                        (b.0, top - 22.),
                        b,
                        (loop_x, top - 22.),
                    ],
                    Route::Retry,
                );
            }
            if fc < tc {
                let a = (fx + card_w, fy + CARD_H / 2. + offset(link, links));
                let b = (tx, ty + CARD_H / 2. + offset(link, links));
                let bend = (b.0 - a.0) / 2.;
                return (
                    [a, (a.0 + bend, a.1), (b.0 - bend, b.1), b, mid(a, b)],
                    Route::Forward,
                );
            }
            if fc == tc {
                let down = tr > fr;
                let (a, b) = if down {
                    (
                        (fx + card_w / 2. + 8., fy + CARD_H),
                        (tx + card_w / 2. + 8., ty),
                    )
                } else {
                    (
                        (fx + card_w / 2. - 8., fy),
                        (tx + card_w / 2. - 8., ty + CARD_H),
                    )
                };
                let route = if down { Route::Down } else { Route::Up };
                return ([a, mid(a, b), mid(a, b), b, mid(a, b)], route);
            }
            // Back to an earlier column.
            let over = above_free(link.from) && above_free(link.to);
            let a_x = fx + card_w / 2. - 14.;
            let b_x = tx + card_w / 2. + 14.;
            let spans = if over {
                &mut over_spans
            } else {
                &mut under_spans
            };
            let nest = spans
                .iter()
                .filter(|(lo, hi)| *lo <= a_x && *hi >= b_x || *lo >= b_x && *hi <= a_x)
                .count() as f32;
            spans.push((b_x, a_x));
            let reach = REACH + NEST * nest;
            if over {
                let a = (a_x, fy);
                let b = (b_x, ty);
                let peak = fy.min(ty) - reach;
                (
                    [
                        a,
                        (a.0, peak),
                        (b.0, peak),
                        b,
                        ((a.0 + b.0) / 2., fy.min(ty) - reach),
                    ],
                    Route::Over,
                )
            } else {
                let a = (a_x, fy + CARD_H);
                let b = (b_x, ty + CARD_H);
                let low = (fy.max(ty) + CARD_H) + reach;
                deepest_under = deepest_under.max(reach);
                (
                    [
                        a,
                        (a.0, low),
                        (b.0, low),
                        b,
                        ((a.0 + b.0) / 2., fy.max(ty) + CARD_H + reach),
                    ],
                    Route::Under,
                )
            }
        })
        .collect();
    let bottom = MARGIN + rows as f32 * CARD_H + rows.saturating_sub(1) as f32 * ROW_GAP;
    Geometry {
        cards,
        card_w,
        lines,
        height: bottom + MARGIN.max(deepest_under + 18.),
        width,
    }
}

/// Two lines between the same pair of states, one each way, sit apart.
fn offset(link: &Link, links: &[Link]) -> f32 {
    let twin = links
        .iter()
        .any(|other| other.from == link.to && other.to == link.from);
    if twin { -6. } else { 0. }
}

/// "12s", "2m 05s", "1h 04m".
pub fn format_time(ms: f64) -> String {
    let seconds = (ms.max(0.) / 1_000.).round() as u64;
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3_600 {
        format!("{}m {:02}s", seconds / 60, seconds % 60)
    } else {
        format!("{}h {:02}m", seconds / 3_600, seconds % 3_600 / 60)
    }
}

/// "7×", "1,284×", "12K×" from ten thousand on.
pub fn format_count(count: usize) -> String {
    if count >= 10_000 {
        let k = count as f64 / 1_000.;
        let text = if k < 100. {
            format!("{k:.1}")
        } else {
            format!("{}", k.round())
        };
        let text = text.strip_suffix(".0").unwrap_or(&text).to_string();
        return format!("{text}K×");
    }
    let digits = count.to_string();
    let mut out = String::new();
    for (ix, ch) in digits.chars().enumerate() {
        if ix > 0 && (digits.len() - ix) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out + "×"
}

/// Moves the focus to the nearest card in the direction of the key.
pub fn step(at: usize, key: &str, cards: &[(f32, f32)]) -> Option<usize> {
    let (x, y) = *cards.get(at)?;
    let ahead = |(cx, cy): (f32, f32)| match key {
        "right" => cx > x + 1.,
        "left" => cx < x - 1.,
        "down" => cy > y + 1.,
        "up" => cy < y - 1.,
        _ => false,
    };
    match key {
        "home" => return (!cards.is_empty()).then_some(0),
        "end" => return cards.len().checked_sub(1),
        _ => {}
    }
    cards
        .iter()
        .enumerate()
        .filter(|(_, c)| ahead(**c))
        .min_by(|(_, a), (_, b)| {
            let along = |c: &(f32, f32)| {
                let (dx, dy) = ((c.0 - x).abs(), (c.1 - y).abs());
                if key == "left" || key == "right" {
                    dx + dy * 3.
                } else {
                    dy + dx * 3.
                }
            };
            along(a).total_cmp(&along(b))
        })
        .map(|(ix, _)| ix)
}

fn mark_bits(name: &str) -> [bool; 9] {
    let mut hash: u32 = 2_166_136_261;
    for byte in name.bytes() {
        hash = (hash ^ byte as u32).wrapping_mul(16_777_619);
    }
    let mut bits = [false; 9];
    for row in 0..3 {
        for col in 0..2 {
            let on = hash >> (row * 2 + col) & 1 == 1;
            bits[row * 3 + col] = on;
            bits[row * 3 + 2 - col] = on;
        }
    }
    if !bits.iter().any(|b| *b) {
        bits[4] = true;
    }
    bits
}

/// The straight routed line a transition takes through its layout points:
/// out of the start, along the two guides at right angles and into the end,
/// with the corners rounded.
pub fn machine_route(p: &[(f32, f32); 5], route: Route) -> Vec<(f32, f32)> {
    let mut corners = match route {
        Route::Down | Route::Up => vec![p[0], p[3]],
        _ => vec![p[0], p[1], p[2], p[3]],
    };
    corners.dedup_by(|a, b| (a.0 - b.0).abs() < 0.5 && (a.1 - b.1).abs() < 0.5);
    round_corners(&corners, 6.)
}

/// One agent as a state diagram.
#[derive(IntoElement)]
pub struct AgentStateMachine {
    id: ElementId,
    style: StyleRefinement,
    title: Option<SharedString>,
    agent: SharedString,
    model: Option<SharedString>,
    states: Vec<MachineState>,
    transitions: Vec<MachineTransition>,
    current: Option<SharedString>,
    on_approve: Option<StateHandler>,
    on_reject: Option<StateHandler>,
    on_select: Option<SelectHandler>,
    format_time: TimeFormat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    State(usize),
    Line(usize),
}

struct Ui {
    hovered: Option<Target>,
    focused: Option<usize>,
    open: Option<Target>,
    /// The state the agent was in last frame, and the line it last moved
    /// along with how many moves there have been, to restart the light.
    last: Option<SharedString>,
    moved: Option<(usize, usize)>,
}

mod render;
mod state;

#[cfg(test)]
mod tests;
