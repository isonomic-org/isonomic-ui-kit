// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent state machine: one agent as a state diagram. Every state is a card
//! with the apps it uses, every transition a straight routed line (across,
//! down and back over the top, with rounded corners and a ring where it
//! leaves) carrying a count chip of how often the run took it, retries are
//! loops and the state the agent is in now glows.

use std::{cell::Cell, rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::base::TestSupportExt as _;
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

impl MachineState {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: StateKind::default(),
            description: None,
            color: None,
            tools: Vec::new(),
            apps: Vec::new(),
            time: None,
            visits: None,
            col: None,
            row: None,
        }
    }

    pub fn kind(mut self, kind: StateKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The colour of the state's dot.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.tools = tools.into_iter().map(Into::into).collect();
        self
    }

    /// Icons for the apps its tools reach, drawn in the card in place of
    /// the tools' initials.
    pub fn apps(mut self, apps: impl IntoIterator<Item = CatalogIcon>) -> Self {
        self.apps = apps.into_iter().collect();
        self
    }

    /// Time spent in the state so far, in ms.
    pub fn time(mut self, ms: f64) -> Self {
        self.time = Some(ms);
        self
    }

    /// How often the run entered it.
    pub fn visits(mut self, visits: usize) -> Self {
        self.visits = Some(visits);
        self
    }

    /// Pins the state to a column and row of the grid.
    pub fn at(mut self, col: usize, row: usize) -> Self {
        self.col = Some(col);
        self.row = Some(row);
        self
    }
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

impl MachineTransition {
    pub fn new(
        from: impl Into<SharedString>,
        to: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: None,
            from: from.into(),
            to: to.into(),
            label: label.into(),
            count: None,
            detail: None,
        }
    }

    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// How often the run took it.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }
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

impl AgentStateMachine {
    pub fn new(
        id: impl Into<ElementId>,
        agent: impl Into<SharedString>,
        states: impl IntoIterator<Item = MachineState>,
        transitions: impl IntoIterator<Item = MachineTransition>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: None,
            agent: agent.into(),
            model: None,
            states: states.into_iter().collect(),
            transitions: transitions.into_iter().collect(),
            current: None,
            on_approve: None,
            on_reject: None,
            on_select: None,
            format_time: Rc::new(format_time),
        }
    }

    /// The heading instead of the agent's name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// The state the agent is in now.
    pub fn current(mut self, current: impl Into<SharedString>) -> Self {
        self.current = Some(current.into());
        self
    }

    /// Shows Approve in the card of a waiting state the agent is in.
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

    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&MachineSelection>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn format_time(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format_time = Rc::new(format);
        self
    }
}

impl Styled for AgentStateMachine {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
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

impl RenderOnce for AgentStateMachine {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let states = Rc::new(self.states.clone());
        let count = states.len();
        let links = clean_transitions(&states, &self.transitions);
        let cells = arrange(&states, &links);

        let ui = window.use_keyed_state(part("ui".into()), cx, |_, _| Ui {
            hovered: None,
            focused: None,
            open: None,
            last: None,
            moved: None,
        });
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let keyboard = window.last_input_was_keyboard();
        let area = window
            .use_keyed_state(part("area".into()), cx, |_, _| {
                Rc::new(Cell::new(Bounds::<Pixels>::default()))
            })
            .read(cx)
            .clone();

        let current = self
            .current
            .as_ref()
            .and_then(|id| states.iter().position(|s| &s.id == id));
        // When the agent moves on, light the line it took.
        if ui.read(cx).last != self.current {
            let before = ui.read(cx).last.clone();
            let line = before.and_then(|before| {
                let from = states.iter().position(|s| s.id == before)?;
                links
                    .iter()
                    .position(|l| l.from == from && Some(l.to) == current)
            });
            let current_id = self.current.clone();
            ui.update(cx, |ui, _| {
                let seen = ui.last.is_some();
                ui.last = current_id;
                if let (true, Some(line)) = (seen, line) {
                    let n = ui.moved.map_or(1, |(_, n)| n + 1);
                    ui.moved = Some((line, n));
                }
            });
        }

        let width = area.get().size.width.to_f64() as f32;
        let geometry = lay_out(&cells, &links, if width > 0. { width } else { 900. });

        let valid = |t: Target| match t {
            Target::State(ix) => ix < count,
            Target::Line(ix) => ix < links.len(),
        };
        let hovered = ui.read(cx).hovered.filter(|t| valid(*t));
        // Every state and every count is a Tab stop of its own.
        let mut stop = |name: String| {
            window
                .use_keyed_state(part(name), cx, |_, cx| cx.focus_handle().tab_stop(true))
                .read(cx)
                .clone()
        };
        let state_stops: Vec<FocusHandle> = (0..count)
            .map(|ix| stop(format!("stop-state-{ix}")))
            .collect();
        let line_stops: Vec<FocusHandle> = (0..links.len())
            .map(|n| stop(format!("stop-line-{n}")))
            .collect();
        let focused = state_stops.iter().position(|stop| stop.is_focused(window));
        let open = ui.read(cx).open.filter(|t| valid(*t));
        let moved = ui.read(cx).moved.filter(|(l, _)| *l < links.len());

        let lit_lines: Option<Vec<bool>> = hovered.map(|t| match t {
            Target::State(ix) => links.iter().map(|l| l.from == ix || l.to == ix).collect(),
            Target::Line(n) => (0..links.len()).map(|m| m == n).collect(),
        });
        let lit_states: Option<Vec<bool>> = hovered.map(|t| {
            let mut on = vec![false; count];
            match t {
                Target::State(ix) => {
                    on[ix] = true;
                    for l in &links {
                        if l.from == ix {
                            on[l.to] = true;
                        }
                        if l.to == ix {
                            on[l.from] = true;
                        }
                    }
                }
                Target::Line(n) => {
                    on[links[n].from] = true;
                    on[links[n].to] = true;
                }
            }
            on
        });

        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let line_color = ink.opacity(0.1);
        let fill = theme.background;
        let blue = theme.blue;
        let amber = theme.yellow;
        let agent_color = theme.blue;
        let format = self.format_time.clone();
        let reached = |ix: usize| current == Some(ix) || states[ix].visits.unwrap_or(0) > 0;
        let tone = |ix: usize| -> Hsla {
            match states[ix].kind {
                StateKind::Waiting => amber,
                StateKind::Error => theme.red,
                StateKind::Final if reached(ix) => theme.green,
                StateKind::Final => quiet,
                StateKind::Normal => states[ix].color.unwrap_or(blue),
            }
        };
        let tones: Vec<Hsla> = (0..count).map(tone).collect();

        let describe_state = |ix: usize| -> String {
            let state = &states[ix];
            let mut words = state.label.to_string();
            if current == Some(ix) {
                words.push_str(", current state");
            }
            match state.kind {
                StateKind::Waiting => words.push_str(", waits for a person"),
                StateKind::Error => words.push_str(", error"),
                StateKind::Final => words.push_str(", final"),
                StateKind::Normal => {}
            }
            if let Some(visits) = state.visits {
                let times = if visits == 1 { "time" } else { "times" };
                words.push_str(&format!(", entered {visits} {times}"));
            }
            if let Some(time) = state.time.filter(|t| t.is_finite()) {
                words.push_str(&format!(", {} here", format(time)));
            }
            let leads: Vec<String> = links
                .iter()
                .filter(|l| l.from == ix)
                .map(|l| {
                    format!(
                        "{} on {}",
                        states[l.to].label, self.transitions[l.source].label
                    )
                })
                .collect();
            if !leads.is_empty() {
                words.push_str(&format!(". Leads to {}", leads.join(", ")));
            }
            words
        };
        let describe_line = |n: usize| -> String {
            let link = &links[n];
            let t = &self.transitions[link.source];
            let route = if link.from == link.to {
                format!("{} again", states[link.from].label)
            } else {
                format!("{} to {}", states[link.from].label, states[link.to].label)
            };
            match t.count {
                Some(c) => {
                    let times = if c == 1 { "time" } else { "times" };
                    format!("{}: {route}, {c} {times}", t.label)
                }
                None => format!("{}: {route}", t.label),
            }
        };

        let select = {
            let handler = self.on_select.clone();
            let ids: Vec<SharedString> = states.iter().map(|s| s.id.clone()).collect();
            let line_ids: Vec<SharedString> = links.iter().map(|l| l.id.clone()).collect();
            Rc::new(
                move |t: Option<Target>, window: &mut Window, cx: &mut App| {
                    if let Some(handler) = &handler {
                        let selection = t.map(|t| match t {
                            Target::State(ix) => MachineSelection::State(ids[ix].clone()),
                            Target::Line(n) => MachineSelection::Transition(line_ids[n].clone()),
                        });
                        handler(selection.as_ref(), window, cx);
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
                    if let Target::State(ix) = t {
                        ui.focused = Some(ix);
                    }
                    cx.notify();
                    ui.open
                });
                select(now, window, cx);
            })
        };
        let hover = {
            let ui = ui.clone();
            Rc::new(move |t: Target, inside: bool, cx: &mut App| {
                ui.update(cx, |ui, cx| {
                    if inside {
                        ui.hovered = Some(t);
                    } else if ui.hovered == Some(t) {
                        ui.hovered = None;
                    }
                    cx.notify();
                });
            })
        };

        // The lines, their arrowheads, the start dot and the light.
        let drawing = {
            let geometry = geometry.clone();
            let lit = lit_lines.clone();
            let taken: Vec<bool> = links
                .iter()
                .map(|l| self.transitions[l.source].count.unwrap_or(0) > 0)
                .collect();
            let first = geometry.cards.first().copied();
            let draw = move |bounds: Bounds<Pixels>,
                             light: Option<(usize, f32)>,
                             window: &mut Window| {
                let at = |(x, y): (f32, f32)| point(bounds.left() + px(x), bounds.top() + px(y));
                if let Some((x, y)) = first {
                    let dot = (x - 20., y + CARD_H / 2.);
                    let mut path = PathBuilder::fill();
                    for k in 0..=16 {
                        let a = k as f32 / 16. * std::f32::consts::TAU;
                        let p = at((dot.0 + 4. * a.cos(), dot.1 + 4. * a.sin()));
                        if k == 0 {
                            path.move_to(p)
                        } else {
                            path.line_to(p)
                        }
                    }
                    path.close();
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ink.opacity(0.7));
                    }
                    let mut stem = PathBuilder::stroke(px(1.25));
                    stem.move_to(at((dot.0 + 4., dot.1)));
                    stem.line_to(at((x - 2., dot.1)));
                    if let Ok(stem) = stem.build() {
                        window.paint_path(stem, ink.opacity(0.4));
                    }
                }
                let polyline =
                    |points: &[(f32, f32)], width: f32, color: Hsla, window: &mut Window| {
                        if points.len() < 2 {
                            return;
                        }
                        let mut path = PathBuilder::stroke(px(width));
                        path.move_to(at(points[0]));
                        for spot in &points[1..] {
                            path.line_to(at(*spot));
                        }
                        if let Ok(path) = path.build() {
                            window.paint_path(path, color);
                        }
                    };
                for (n, (p, route)) in geometry.lines.iter().enumerate() {
                    let strong = lit.as_ref().is_none_or(|l| l[n]);
                    let color = match (strong, taken[n]) {
                        // Pale lines, as the original draws them.
                        (false, _) => ink.opacity(0.06),
                        (true, true) => ink.opacity(0.3),
                        (true, false) => ink.opacity(0.17),
                    };
                    let path = machine_route(p, *route);
                    polyline(&path, 1.25, color, window);
                    if *route != Route::Retry {
                        let start = at(p[0]);
                        wire_port(
                            (f32::from(start.x), f32::from(start.y)),
                            fill,
                            color,
                            window,
                        );
                    }
                    let before = path
                        .get(path.len().saturating_sub(2))
                        .copied()
                        .unwrap_or(p[0]);
                    let (dx, dy) = (p[3].0 - before.0, p[3].1 - before.1);
                    let len = (dx * dx + dy * dy).sqrt().max(0.01);
                    let (ux, uy) = (dx / len, dy / len);
                    // A small filled head rather than an open chevron.
                    let mut head = PathBuilder::fill();
                    head.move_to(at((p[3].0 - ux * 5. + uy * 3., p[3].1 - uy * 5. - ux * 3.)));
                    head.line_to(at(p[3]));
                    head.line_to(at((p[3].0 - ux * 5. - uy * 3., p[3].1 - uy * 5. + ux * 3.)));
                    head.close();
                    if let Ok(head) = head.build() {
                        window.paint_path(head, color);
                    }
                }
                if let Some((n, t)) = light
                    && t < 1.
                {
                    let (p, route) = &geometry.lines[n];
                    let path = machine_route(p, *route);
                    let head_at = t * 1.25;
                    for k in 0..10 {
                        let a = (head_at - k as f32 * 0.03).min(1.);
                        let b = a - 0.03;
                        if b < 0. {
                            break;
                        }
                        polyline(
                            &stretch(&path, b, a),
                            2.5,
                            blue.opacity(0.95 * (1. - k as f32 / 10.)),
                            window,
                        );
                    }
                }
            };
            let draw = Rc::new(draw);
            match moved {
                Some((line, n)) => div()
                    .absolute()
                    .inset_0()
                    .with_animation(
                        part(format!("light-{n}")),
                        Animation::new(Duration::from_millis(900)),
                        move |this, t| {
                            let draw = draw.clone();
                            this.child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        draw(bounds, Some((line, t)), window)
                                    },
                                )
                                .absolute()
                                .inset_0(),
                            )
                        },
                    )
                    .into_any_element(),
                None => canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| draw(bounds, None, window),
                )
                .absolute()
                .inset_0()
                .into_any_element(),
            }
        };

        let measure = {
            canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
                .absolute()
                .inset_0()
        };

        let card = |ix: usize| -> AnyElement {
            let state = &states[ix];
            let (left, top) = geometry.cards[ix];
            let color = tones[ix];
            let here = focused == Some(ix) && keyboard;
            let now = current == Some(ix);
            let stop = state_stops[ix].clone();
            let key_stop = stop.clone();
            let key_toggle = toggle.clone();
            let dim = lit_states.as_ref().is_some_and(|l| !l[ix]);
            let toggle = toggle.clone();
            let hover = hover.clone();
            let icon: AnyElement = match state.kind {
                StateKind::Normal => div()
                    .flex_none()
                    .size(px(8.))
                    .rounded_full_style(cx)
                    .bg(color)
                    .into_any_element(),
                kind => div()
                    .flex_none()
                    .text_color(color)
                    .child(
                        Icon::new(match kind {
                            StateKind::Waiting => CatalogIcon::Hourglass,
                            StateKind::Error => CatalogIcon::WarningFilled,
                            _ => CatalogIcon::CenterCircle,
                        })
                        .size(px(14.)),
                    )
                    .into_any_element(),
            };
            let mut facts: Vec<String> = Vec::new();
            if let Some(time) = state.time.filter(|t| t.is_finite()) {
                facts.push(format(time));
            }
            if let Some(visits) = state.visits {
                facts.push(format_count(visits));
            }
            let tools = state.tools.len();
            let shown = if tools > 3 { 2 } else { tools };
            let wash = match state.kind {
                StateKind::Waiting => amber.opacity(0.1),
                StateKind::Error if reached(ix) => theme.red.opacity(0.08),
                StateKind::Final if reached(ix) => theme.green.opacity(0.08),
                _ if now => agent_color.opacity(0.08),
                _ => theme.background,
            };
            let body =
                div()
                    .id(part(format!("state-{ix}")))
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(geometry.card_w))
                    .h(px(CARD_H))
                    .v_flex()
                    .justify_center()
                    .gap_0p5()
                    .px_3()
                    .rounded(corner::xl(cx))
                    .bg(wash)
                    .border_1()
                    .border_color(if here {
                        blue
                    } else if now && state.kind == StateKind::Waiting {
                        amber
                    } else if now {
                        agent_color.opacity(0.6)
                    } else if state.kind == StateKind::Error {
                        theme.red.opacity(0.5)
                    } else {
                        line_color
                    })
                    .when(here || now, |this| this.border_2())
                    .opacity(if dim { 0.35 } else { 1. })
                    .cursor_pointer()
                    .hover(|this| this.border_color(ink.opacity(0.3)))
                    .active(|this| this.bg(ink.opacity(0.06)))
                    .track_focus(&stop)
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if key_stop.is_focused(window)
                            && matches!(event.keystroke.key.as_str(), "enter" | "space")
                        {
                            key_toggle(Target::State(ix), window, cx);
                            cx.stop_propagation();
                        }
                    })
                    .role(Role::Button)
                    .aria_label(describe_state(ix))
                    .aria_expanded(open == Some(Target::State(ix)))
                    .on_hover(move |inside, _, cx| hover(Target::State(ix), *inside, cx))
                    .on_click(move |_, window, cx| toggle(Target::State(ix), window, cx))
                    .child(
                        h_flex().gap_2().child(icon).child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_body_large()
                                .text_color(if reached(ix) || now {
                                    ink
                                } else {
                                    ink.opacity(0.8)
                                })
                                .child(state.label.clone()),
                        ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .pl(px(16.))
                            .child(
                                div()
                                    .flex_none()
                                    .text_body()
                                    .text_color(if now { color } else { quiet })
                                    .child(if facts.is_empty() {
                                        "Not reached".to_string()
                                    } else {
                                        facts.join(" · ")
                                    }),
                            )
                            .child(div().flex_1())
                            .when(!state.apps.is_empty(), |this| {
                                this.child(
                                    h_flex()
                                        .flex_none()
                                        .gap_0p5()
                                        .p_0p5()
                                        .rounded(corner::sm(cx))
                                        .border_1()
                                        .border_color(line_color)
                                        .children(state.apps.iter().take(3).map(|app| {
                                            Icon::new(*app).size(px(13.)).text_color(ink)
                                        })),
                                )
                            })
                            .when(state.apps.is_empty(), |this| {
                                this.child(
                                    h_flex()
                                        .flex_none()
                                        .children(state.tools.iter().take(shown).enumerate().map(
                                            |(n, tool)| {
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .size(px(16.))
                                                    .when(n > 0, |this| this.ml(px(-4.)))
                                                    .rounded(corner::sm(cx))
                                                    .border_1()
                                                    .border_color(theme.background)
                                                    .bg(ink.opacity(0.1))
                                                    .text_eyebrow()
                                                    .text_color(ink)
                                                    .child(
                                                        tool.chars()
                                                            .next()
                                                            .map(String::from)
                                                            .unwrap_or_default(),
                                                    )
                                            },
                                        ))
                                        .when(tools > 3, |this| {
                                            this.child(
                                                div()
                                                    .ml_1()
                                                    .text_eyebrow()
                                                    .text_color(quiet)
                                                    .child(format!("+{}", tools - 2)),
                                            )
                                        }),
                                )
                            }),
                    );
            if now && state.kind == StateKind::Waiting {
                body.with_animation(
                    part(format!("breathe-{ix}")),
                    Animation::new(Duration::from_millis(2_400)).repeat(),
                    move |this, t| {
                        let swell = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                        this.bg(amber.opacity(0.08 + 0.1 * swell))
                    },
                )
                .into_any_element()
            } else if now {
                body.with_animation(
                    part(format!("glow-{ix}")),
                    Animation::new(Duration::from_millis(1_800)).repeat(),
                    move |this, t| {
                        let swell = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                        this.border_color(agent_color.opacity(0.4 + 0.5 * swell))
                    },
                )
                .into_any_element()
            } else {
                body.into_any_element()
            }
        };
        let cards: Vec<AnyElement> = (0..count).map(card).collect();

        let counts: Vec<AnyElement> = links
            .iter()
            .enumerate()
            .map(|(n, link)| {
                let (p, _) = &geometry.lines[n];
                let spot = p[4];
                let t = &self.transitions[link.source];
                let dim = lit_lines.as_ref().is_some_and(|l| !l[n]);
                let toggle = toggle.clone();
                let hover = hover.clone();
                let text = t.count.map(format_count);
                let is_open = open == Some(Target::Line(n));
                let stop = line_stops[n].clone();
                let ring = stop.is_focused(window) && keyboard;
                let key_stop = stop.clone();
                let key_toggle = toggle.clone();
                let badge = div()
                    .id(part(format!("line-{n}")))
                    .track_focus(&stop)
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if key_stop.is_focused(window)
                            && matches!(event.keystroke.key.as_str(), "enter" | "space")
                        {
                            key_toggle(Target::Line(n), window, cx);
                            cx.stop_propagation();
                        }
                    })
                    .absolute()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(corner::sm(cx))
                    .bg(theme.background)
                    .border_1()
                    .border_color(if is_open || ring { blue } else { line_color })
                    .when(ring, |this| this.border_2())
                    .opacity(if dim { 0.35 } else { 1. })
                    .cursor_pointer()
                    .hover(|this| this.border_color(ink.opacity(0.3)))
                    .active(|this| this.bg(ink.opacity(0.08)))
                    .role(Role::Button)
                    .aria_label(describe_line(n))
                    .aria_expanded(is_open)
                    .on_hover(move |inside, _, cx| hover(Target::Line(n), *inside, cx))
                    .on_click(move |_, window, cx| toggle(Target::Line(n), window, cx));
                match text {
                    Some(text) => badge
                        .left(px(spot.0 - 13.))
                        .top(px(spot.1 - 9.))
                        .min_w(px(26.))
                        .h(px(18.))
                        .px_1()
                        .text_caption()
                        .text_color(if t.count.unwrap_or(0) > 0 { ink } else { quiet })
                        .child(text),
                    None => badge
                        .left(px(spot.0 - 5.))
                        .top(px(spot.1 - 5.))
                        .size(px(10.)),
                }
                .into_any_element()
            })
            .collect();

        let diagram = {
            let ui = ui.clone();
            let select = select.clone();
            let cards_at: Vec<(f32, f32)> = geometry.cards.clone();
            div()
                .id(part("diagram".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(format!(
                    "{} state diagram",
                    self.title.clone().unwrap_or(self.agent.clone())
                ))
                .when_some(focused.map(describe_state), |this, words| {
                    this.aria_description(words)
                })
                .relative()
                .w_full()
                .h(px(geometry.height))
                .rounded(corner::lg(cx))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let at = state_stops.iter().position(|stop| stop.is_focused(window));
                    match (key, at) {
                        ("escape", _) => {
                            ui.update(cx, |ui, cx| {
                                ui.open = None;
                                cx.notify();
                            });
                            select(None, window, cx);
                        }
                        (_, Some(ix)) => match step(ix, key, &cards_at) {
                            Some(next) => {
                                state_stops[next].focus(window, cx);
                                ui.update(cx, |ui, cx| {
                                    ui.focused = Some(next);
                                    cx.notify();
                                })
                            }
                            None => return,
                        },
                        _ => return,
                    }
                    cx.stop_propagation();
                })
                .child(measure)
                .child(drawing)
                .children(cards)
                .children(counts)
        };

        let details = open.map(|t| {
            let body = v_flex()
                .gap_1()
                .p_3()
                .rounded(corner::xl(cx))
                .bg(ink.opacity(0.04));
            match t {
                Target::State(ix) => {
                    let state = &states[ix];
                    let waiting_now = state.kind == StateKind::Waiting && current == Some(ix);
                    let actions = waiting_now
                        .then(|| {
                            let approve = self.on_approve.clone().map(|handler| {
                                let id = state.id.clone();
                                let ui = ui.clone();
                                Button::new(part("approve".into()))
                                    .primary()
                                    .small()
                                    .label("Approve")
                                    .on_click(move |_, window, cx| {
                                        handler(&id, window, cx);
                                        ui.update(cx, |ui, cx| {
                                            ui.open = None;
                                            cx.notify();
                                        });
                                    })
                            });
                            let reject = self.on_reject.clone().map(|handler| {
                                let id = state.id.clone();
                                let ui = ui.clone();
                                Button::new(part("reject".into()))
                                    .ghost()
                                    .small()
                                    .label("Reject")
                                    .on_click(move |_, window, cx| {
                                        handler(&id, window, cx);
                                        ui.update(cx, |ui, cx| {
                                            ui.open = None;
                                            cx.notify();
                                        });
                                    })
                            });
                            (approve.is_some() || reject.is_some())
                                .then(|| h_flex().gap_2().pt_1().children(approve).children(reject))
                        })
                        .flatten();
                    body.child(
                        div()
                            .text_label()
                            .text_color(ink)
                            .child(state.label.clone()),
                    )
                    .child(
                        div()
                            .text_caption()
                            .text_color(quiet)
                            .child(describe_state(ix)),
                    )
                    .when_some(state.description.clone(), |this, d| {
                        this.child(div().text_body().text_color(ink).child(d))
                    })
                    .when(!state.tools.is_empty(), |this| {
                        this.child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(format!("Tools: {}", state.tools.join(", "))),
                        )
                    })
                    .children(actions)
                }
                Target::Line(n) => {
                    let t = &self.transitions[links[n].source];
                    body.child(div().text_label().text_color(ink).child(describe_line(n)))
                        .when_some(t.detail.clone(), |this, d| {
                            this.child(div().text_body().text_color(ink).child(d))
                        })
                }
            }
        });

        let mark = {
            let bits = mark_bits(&self.agent);
            div().flex_none().size(px(12.)).flex().flex_wrap().children(
                bits.into_iter()
                    .map(move |on| div().size(px(4.)).when(on, |this| this.bg(agent_color))),
            )
        };
        let where_now = current
            .map(|ix| format!("In {}", states[ix].label))
            .unwrap_or_else(|| "Not started".into());
        let now_color = current.map_or(quiet, |ix| tones[ix]);
        let taken_total: usize = self.transitions.iter().filter_map(|t| t.count).sum();
        let head = h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(mark)
            .child(
                div()
                    .flex_none()
                    .text_title()
                    .font_medium()
                    .text_color(ink)
                    .child(self.title.clone().unwrap_or(self.agent.clone())),
            )
            .when(self.title.is_some(), |this| {
                this.child(
                    div()
                        .flex_none()
                        .text_body()
                        .text_color(quiet)
                        .child(self.agent.clone()),
                )
            })
            .children(self.model.clone().map(|m| {
                h_flex()
                    .min_w_0()
                    .gap_1()
                    .text_body()
                    .text_color(quiet)
                    .child(
                        Icon::new(CatalogIcon::AiGenerate)
                            .size(px(14.))
                            .text_color(quiet),
                    )
                    .child(div().truncate().child(m))
            }));
        let aside = h_flex()
            .flex_none()
            .gap_3()
            .child(div().text_body().text_color(quiet).child(format!(
                "{taken_total} transition{}",
                if taken_total == 1 { "" } else { "s" }
            )))
            .child(
                h_flex()
                    .id(part("now".into()))
                    .role(Role::Status)
                    .aria_label(where_now.clone())
                    .gap_1p5()
                    .h(px(22.))
                    .px_2()
                    .rounded(corner::md(cx))
                    .bg(now_color.opacity(0.1))
                    .text_body()
                    .font_medium()
                    .text_color(now_color)
                    .child(div().size(px(6.)).rounded_full_style(cx).bg(now_color))
                    .child(where_now),
            );

        // One flat white card: the header row sits on the same surface as
        // the diagram, with no tray behind it.
        panel(cx)
            .w_full()
            .id(self.id.clone())
            .child(
                h_flex()
                    .gap_3()
                    .pl(px(22.))
                    .pr(px(18.))
                    .pt(px(18.))
                    .pb_2()
                    .child(head)
                    .child(aside),
            )
            .child(
                div()
                    .px(px(22.))
                    .pt_2()
                    .pb(px(22.))
                    .v_flex()
                    .gap_3()
                    .child(diagram)
                    .children(details),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine() -> (Vec<MachineState>, Vec<MachineTransition>) {
        (
            vec![
                MachineState::new("plan", "Planning"),
                MachineState::new("tool", "Calling tool"),
                MachineState::new("ask", "Waiting for you").kind(StateKind::Waiting),
                MachineState::new("done", "Done").kind(StateKind::Final),
                MachineState::new("orphan", "Never reached"),
            ],
            vec![
                MachineTransition::new("plan", "tool", "needs data").count(2),
                MachineTransition::new("tool", "tool", "timeout, retry").count(1),
                MachineTransition::new("tool", "plan", "not enough").count(1),
                MachineTransition::new("plan", "ask", "needs approval"),
                MachineTransition::new("ask", "tool", "approved"),
                MachineTransition::new("tool", "done", "answered"),
                MachineTransition::new("tool", "nowhere", "lost"),
                MachineTransition::new("plan", "tool", "again"),
            ],
        )
    }

    #[test]
    fn transitions_are_cleaned_and_states_arranged() {
        let (states, transitions) = machine();
        let links = clean_transitions(&states, &transitions);
        assert_eq!(links.len(), 6);
        let cells = arrange(&states, &links);
        assert_eq!(cells[0], (0, 0));
        assert_eq!(cells[1], (1, 0));
        // Planning leads to both: the second one takes the next row.
        assert_eq!(cells[2], (1, 1));
        assert_eq!(cells[3], (2, 0));
        // Nothing leads to it: after the rest.
        assert_eq!(cells[4], (3, 0));

        let pinned = vec![
            MachineState::new("a", "A"),
            MachineState::new("b", "B").at(0, 1),
        ];
        assert_eq!(arrange(&pinned, &[]), vec![(0, 0), (0, 1)]);
    }

    #[test]
    fn lines_route_forward_back_and_round() {
        let (states, transitions) = machine();
        let links = clean_transitions(&states, &transitions);
        let cells = arrange(&states, &links);
        let geometry = lay_out(&cells, &links, 900.);
        let routes: Vec<Route> = geometry.lines.iter().map(|(_, r)| *r).collect();
        assert_eq!(
            routes,
            [
                Route::Forward,
                Route::Retry,
                Route::Over,
                Route::Forward,
                Route::Up,
                Route::Forward
            ]
        );
        let (over, _) = geometry.lines[2];
        assert!(over[4].1 < geometry.cards[0].1);
        let last = geometry.cards.iter().map(|c| c.0).fold(0., f32::max);
        assert!(last + geometry.card_w <= 900.01);

        // Narrow: cards shrink to fit before the gaps give.
        let tight = lay_out(&cells, &links, 600.);
        assert!(tight.card_w < CARD_W);
    }

    #[test]
    fn counts_times_and_keys() {
        assert_eq!(format_count(7), "7×");
        assert_eq!(format_count(1_284), "1,284×");
        assert_eq!(format_count(12_400), "12.4K×");
        assert_eq!(format_count(250_000), "250K×");
        assert_eq!(format_time(125_000.), "2m 05s");
        let cards = [(0., 0.), (200., 0.), (200., 120.), (400., 0.)];
        assert_eq!(step(0, "right", &cards), Some(1));
        assert_eq!(step(1, "down", &cards), Some(2));
        assert_eq!(step(2, "up", &cards), Some(1));
        assert_eq!(step(1, "left", &cards), Some(0));
        assert_eq!(step(3, "right", &cards), None);
        assert_eq!(step(2, "end", &cards), Some(3));
    }
}
