// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent metro map: a multi-agent run drawn as a metro map. Every agent is a
//! line, every step a station, lines meet at interchanges where work is handed
//! over, and a train rides each line to show where its agent is now.

use std::{cell::Cell, collections::HashMap, rc::Rc, time::Duration};

use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex, look, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ElementId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas,
    div, prelude::FluentBuilder as _, px,
};

use crate::common::{panel, pixel_mark, round_corners, stretch, wire_light, wire_stroke};

type StationHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type SelectHandler = Rc<dyn Fn(Option<&MetroSelection>, &mut Window, &mut App)>;

/// Room around the map for names, and the gap between rows.
const MARGIN_X: f32 = 64.;
const MARGIN_Y: f32 = 44.;
const ROW_GAP: f32 = 78.;
/// The narrowest and widest a column gets.
const COL_MIN: f32 = 72.;
const COL_MAX: f32 = 168.;
/// Distance between lines that run side by side, and a line's width.
const SPREAD: f32 = 3.;
const LINE_W: f32 = 2.;
/// A station's radius, and an interchange's.
const STOP_R: f32 = 5.;
const HUB_R: f32 = 6.;
/// A train's size, and the space between trains at one station.
const TRAIN: f32 = 18.;
const LABEL_H: f32 = 18.;

/// Where a station's name goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LabelSide {
    #[default]
    Below,
    Above,
    Left,
    Right,
}

/// A station that needs attention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StationStatus {
    /// A person has to act: amber, with Approve and Reject in its card.
    Waiting,
    /// Something went wrong here.
    Failed,
}

/// Where a line's agent is in the run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineStatus {
    #[default]
    Running,
    /// Arrived: the whole line in full colour.
    Done,
    /// Not started: no train.
    Idle,
}

/// One step of the run, placed on the map's grid.
#[derive(Clone, Debug)]
pub struct MetroStation {
    id: SharedString,
    label: SharedString,
    col: usize,
    row: usize,
    side: Option<LabelSide>,
    status: Option<StationStatus>,
    detail: Option<SharedString>,
    tools: Vec<SharedString>,
    duration: Option<SharedString>,
}

impl MetroStation {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        col: usize,
        row: usize,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            col,
            row,
            side: None,
            status: None,
            detail: None,
            tools: Vec::new(),
            duration: None,
        }
    }

    /// Where its name should go. If a line leaves on that side or another
    /// name sits there, it moves to the next free spot.
    pub fn label_side(mut self, side: LabelSide) -> Self {
        self.side = Some(side);
        self
    }

    pub fn status(mut self, status: StationStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// More about the step, shown in its card.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The tools used at this step.
    pub fn tools(mut self, tools: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.tools = tools.into_iter().map(Into::into).collect();
        self
    }

    /// How long the step took, e.g. "2m 10s".
    pub fn duration(mut self, duration: impl Into<SharedString>) -> Self {
        self.duration = Some(duration.into());
        self
    }
}

/// One agent: its stations in order and where its train is.
#[derive(Clone, Debug)]
pub struct MetroLine {
    id: SharedString,
    name: SharedString,
    stations: Vec<SharedString>,
    at: Option<SharedString>,
    status: LineStatus,
    color: Option<Hsla>,
    model: Option<SharedString>,
}

impl MetroLine {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        stations: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            stations: stations.into_iter().map(Into::into).collect(),
            at: None,
            status: LineStatus::Running,
            color: None,
            model: None,
        }
    }

    /// The station its train is at: the stretch behind is in full colour,
    /// the stretch ahead see-through.
    pub fn at(mut self, at: impl Into<SharedString>) -> Self {
        self.at = Some(at.into());
        self
    }

    pub fn status(mut self, status: LineStatus) -> Self {
        self.status = status;
        self
    }

    /// The line's colour; the first line is blue, then a palette.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// The model the agent runs on.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }
}

/// A station's or a line's card that opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MetroSelection {
    Station(SharedString),
    Line(SharedString),
}

/// A line with its stops resolved to station indices.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// The line it came from.
    pub source: usize,
    pub stops: Vec<usize>,
    /// The stop its train is at.
    pub at: Option<usize>,
}

/// Leave out repeated station ids, and each line's stops that don't exist; a
/// train whose station doesn't exist starts at the first stop.
pub fn clean(stations: &[MetroStation], lines: &[MetroLine]) -> (Vec<MetroStation>, Vec<Route>) {
    let mut kept: Vec<MetroStation> = Vec::new();
    for s in stations {
        if !kept.iter().any(|k| k.id == s.id) {
            kept.push(s.clone());
        }
    }
    let mut seen: Vec<&SharedString> = Vec::new();
    let mut routes = Vec::new();
    for (source, line) in lines.iter().enumerate() {
        if seen.contains(&&line.id) {
            continue;
        }
        seen.push(&line.id);
        let mut stops: Vec<usize> = Vec::new();
        for id in &line.stations {
            if let Some(ix) = kept.iter().position(|s| &s.id == id)
                && stops.last() != Some(&ix)
            {
                stops.push(ix);
            }
        }
        let at = match line.status {
            _ if stops.is_empty() => None,
            LineStatus::Idle => None,
            LineStatus::Done => Some(stops.len() - 1),
            LineStatus::Running => Some(
                line.at
                    .as_ref()
                    .and_then(|id| stops.iter().position(|ix| &kept[*ix].id == id))
                    .unwrap_or(0),
            ),
        };
        routes.push(Route { source, stops, at });
    }
    (kept, routes)
}

/// The path between two points with straight runs and 45° bends.
pub fn octilinear(a: (f32, f32), b: (f32, f32)) -> Vec<(f32, f32)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if dx.abs() < 0.5 || dy.abs() < 0.5 || (dx.abs() - dy.abs()).abs() < 0.5 {
        return vec![a, b];
    }
    if dx.abs() > dy.abs() {
        let run = (dx.abs() - dy.abs()) / 2. * dx.signum();
        vec![a, (a.0 + run, a.1), (b.0 - run, b.1), b]
    } else {
        let run = (dy.abs() - dx.abs()) / 2. * dy.signum();
        vec![a, (a.0, a.1 + run), (b.0, b.1 - run), b]
    }
}

/// The same path moved sideways by `d`, keeping its corners mitred.
pub fn offset(points: &[(f32, f32)], d: f32) -> Vec<(f32, f32)> {
    if d.abs() < 0.01 || points.len() < 2 {
        return points.to_vec();
    }
    let normal = |p: (f32, f32), q: (f32, f32)| {
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        (-dy / len, dx / len)
    };
    let n = points.len();
    (0..n)
        .map(|i| {
            let before = (i > 0).then(|| normal(points[i - 1], points[i]));
            let after = (i + 1 < n).then(|| normal(points[i], points[i + 1]));
            let (nx, ny) = match (before, after) {
                (Some(a), Some(b)) => {
                    let (sx, sy) = (a.0 + b.0, a.1 + b.1);
                    let len = (sx * sx + sy * sy).sqrt().max(0.001);
                    let (ux, uy) = (sx / len, sy / len);
                    let cos = (ux * a.0 + uy * a.1).max(0.3);
                    (ux / cos, uy / cos)
                }
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => (0., 0.),
            };
            (points[i].0 + nx * d, points[i].1 + ny * d)
        })
        .collect()
}

/// One stretch of a line between two of its stops.
#[derive(Clone, Debug, PartialEq)]
pub struct Leg {
    pub route: usize,
    /// From `stops[leg]` to `stops[leg + 1]`.
    pub leg: usize,
    pub points: Vec<(f32, f32)>,
}

/// A station's name, placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Label {
    pub left: f32,
    pub top: f32,
    pub width: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    pub stations: Vec<(f32, f32)>,
    pub legs: Vec<Leg>,
    pub labels: Vec<Label>,
    pub height: f32,
    pub col_gap: f32,
}

const SPOTS: [(f32, f32); 8] = [
    (0., 1.),
    (0., -1.),
    (1., 0.),
    (-1., 0.),
    (1., 1.),
    (1., -1.),
    (-1., 1.),
    (-1., -1.),
];

fn side_dir(side: LabelSide) -> (f32, f32) {
    match side {
        LabelSide::Below => (0., 1.),
        LabelSide::Above => (0., -1.),
        LabelSide::Right => (1., 0.),
        LabelSide::Left => (-1., 0.),
    }
}

/// Lay the map out on its grid at this width.
pub fn lay_out(stations: &[MetroStation], routes: &[Route], width: f32) -> Geometry {
    let cols = stations.iter().map(|s| s.col).max().unwrap_or(0);
    let rows = stations.iter().map(|s| s.row).max().unwrap_or(0);
    let col_gap = if cols == 0 {
        COL_MAX
    } else {
        ((width - MARGIN_X * 2.) / cols as f32).clamp(COL_MIN, COL_MAX)
    };
    let span = col_gap * cols as f32;
    let left = ((width - span) / 2.).max(MARGIN_X);
    let points: Vec<(f32, f32)> = stations
        .iter()
        .map(|s| {
            (
                left + s.col as f32 * col_gap,
                MARGIN_Y + s.row as f32 * ROW_GAP,
            )
        })
        .collect();

    // Lines between the same two stations run side by side.
    let mut shared: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
    for (r, route) in routes.iter().enumerate() {
        for w in route.stops.windows(2) {
            let key = (w[0].min(w[1]), w[0].max(w[1]));
            let entry = shared.entry(key).or_default();
            if !entry.contains(&r) {
                entry.push(r);
            }
        }
    }
    let mut legs = Vec::new();
    for (r, route) in routes.iter().enumerate() {
        for (leg, w) in route.stops.windows(2).enumerate() {
            let key = (w[0].min(w[1]), w[0].max(w[1]));
            let group = &shared[&key];
            let k = group.iter().position(|g| *g == r).unwrap_or(0) as f32;
            let d = (k - (group.len() as f32 - 1.) / 2.) * SPREAD;
            let mut path = offset(&octilinear(points[key.0], points[key.1]), d);
            if w[0] > w[1] {
                path.reverse();
            }
            legs.push(Leg {
                route: r,
                leg,
                points: path,
            });
        }
    }

    // Names go where no line leaves the station and no other name sits.
    let leaving: Vec<Vec<(f32, f32)>> = (0..stations.len())
        .map(|ix| {
            let mut dirs = Vec::new();
            for route in routes {
                for w in route.stops.windows(2) {
                    let other = if w[0] == ix {
                        w[1]
                    } else if w[1] == ix {
                        w[0]
                    } else {
                        continue;
                    };
                    let path = octilinear(points[ix], points[other]);
                    let (dx, dy) = (path[1].0 - path[0].0, path[1].1 - path[0].1);
                    let len = (dx * dx + dy * dy).sqrt().max(0.001);
                    dirs.push((dx / len, dy / len));
                }
            }
            dirs
        })
        .collect();
    let mut labels: Vec<Label> = Vec::new();
    for (ix, s) in stations.iter().enumerate() {
        let (x, y) = points[ix];
        let width = (s.label.chars().count() as f32 * 7.6 + 14.).min(col_gap - 10.);
        let rect = |(dx, dy): (f32, f32)| -> Label {
            let reach = 13.;
            let left = match dx {
                d if d > 0. => x + reach - if dy != 0. { 4. } else { 0. },
                d if d < 0. => x - reach - width + if dy != 0. { 4. } else { 0. },
                _ => x - width / 2.,
            };
            let top = match dy {
                d if d > 0. => y + reach - if dx != 0. { 4. } else { 0. },
                d if d < 0. => y - reach - LABEL_H + if dx != 0. { 4. } else { 0. },
                _ => y - LABEL_H / 2.,
            };
            Label { left, top, width }
        };
        let free = |dir: (f32, f32), placed: &[Label]| -> bool {
            let len = (dir.0 * dir.0 + dir.1 * dir.1).sqrt();
            let (ux, uy) = (dir.0 / len, dir.1 / len);
            let wide = if dir.0 == 0. { 0.6 } else { 0.85 };
            if leaving[ix].iter().any(|l| l.0 * ux + l.1 * uy > wide) {
                return false;
            }
            let r = rect(dir);
            let hits = |o: &Label| {
                r.left < o.left + o.width
                    && o.left < r.left + r.width
                    && r.top < o.top + LABEL_H
                    && o.top < r.top + LABEL_H
            };
            let covers = points.iter().enumerate().any(|(j, p)| {
                j != ix
                    && p.0 > r.left - 8.
                    && p.0 < r.left + r.width + 8.
                    && p.1 > r.top - 8.
                    && p.1 < r.top + LABEL_H + 8.
            });
            !placed.iter().any(hits) && !covers
        };
        let wanted = s.side.map(side_dir);
        let order = wanted.into_iter().chain(SPOTS);
        let mut chosen = None;
        for dir in order {
            if free(dir, &labels) {
                chosen = Some(dir);
                break;
            }
        }
        labels.push(rect(chosen.or(wanted).unwrap_or((0., 1.))));
    }

    Geometry {
        stations: points,
        legs,
        labels,
        height: MARGIN_Y * 2. + rows as f32 * ROW_GAP,
        col_gap,
    }
}

/// Moves the focus to the nearest station in the direction of the key.
pub fn step(at: usize, key: &str, points: &[(f32, f32)]) -> Option<usize> {
    if key == "home" {
        return (!points.is_empty()).then_some(0);
    }
    if key == "end" {
        return points.len().checked_sub(1);
    }
    let (dx, dy) = match key {
        "left" => (-1., 0.),
        "right" => (1., 0.),
        "up" => (0., -1.),
        "down" => (0., 1.),
        _ => return None,
    };
    let here = *points.get(at)?;
    points
        .iter()
        .enumerate()
        .filter(|(ix, _)| *ix != at)
        .filter_map(|(ix, p)| {
            let (vx, vy) = (p.0 - here.0, p.1 - here.1);
            let along = vx * dx + vy * dy;
            let across = (vx * dy - vy * dx).abs();
            (along > 1.).then_some((ix, along + across * 2.))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(ix, _)| ix)
}

/// The points a train passes between two of its stops.
fn track(legs: &[Leg], route: usize, from: usize, to: usize) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::new();
    let (lo, hi) = (from.min(to), from.max(to));
    for leg in legs
        .iter()
        .filter(|l| l.route == route && l.leg >= lo && l.leg < hi)
    {
        out.extend(leg.points.iter().copied());
    }
    if to < from {
        out.reverse();
    }
    out
}

/// A multi-agent run as a metro map.
#[derive(IntoElement)]
pub struct AgentMetroMap {
    id: ElementId,
    stations: Vec<MetroStation>,
    lines: Vec<MetroLine>,
    title: Option<SharedString>,
    on_approve: Option<StationHandler>,
    on_reject: Option<StationHandler>,
    on_select: Option<SelectHandler>,
    style: StyleRefinement,
}

impl AgentMetroMap {
    pub fn new(
        id: impl Into<ElementId>,
        stations: impl IntoIterator<Item = MetroStation>,
        lines: impl IntoIterator<Item = MetroLine>,
    ) -> Self {
        Self {
            id: id.into(),
            stations: stations.into_iter().collect(),
            lines: lines.into_iter().collect(),
            title: None,
            on_approve: None,
            on_reject: None,
            on_select: None,
            style: StyleRefinement::default(),
        }
    }

    /// The heading and the map's accessible name.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Shows Approve in the card of a waiting station.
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

    /// A station's or a line's card opened, or `None` when it closed.
    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&MetroSelection>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl Styled for AgentMetroMap {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Station(usize),
    Line(usize),
}

#[derive(Default)]
struct Ui {
    hovered: Option<Target>,
    focused: Option<usize>,
    open: Option<Target>,
    /// Each line's last stop, and its last move with a count to restart the
    /// glide.
    trains: HashMap<SharedString, (Option<usize>, Option<(usize, usize, usize)>)>,
}

impl RenderOnce for AgentMetroMap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let (stations, routes) = clean(&self.stations, &self.lines);
        let count = stations.len();

        let ui = window.use_keyed_state(part("ui".into()), cx, |_, _| Ui::default());
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        // Every station is a Tab stop of its own.
        let stops: Vec<FocusHandle> = (0..count)
            .map(|ix| {
                window
                    .use_keyed_state(part(format!("stop-{ix}")), cx, |_, cx| {
                        cx.focus_handle().tab_stop(true)
                    })
                    .read(cx)
                    .clone()
            })
            .collect();
        let keyboard = window.last_input_was_keyboard();
        let area = window
            .use_keyed_state(part("area".into()), cx, |_, _| {
                Rc::new(Cell::new(Bounds::<Pixels>::default()))
            })
            .read(cx)
            .clone();

        // A train that moved on glides to its new stop.
        for route in &routes {
            let id = self.lines[route.source].id.clone();
            let before = ui.read(cx).trains.get(&id).cloned();
            match before {
                Some((last, _)) if last == route.at => {}
                Some((last, glide)) => {
                    let n = glide.map_or(1, |(_, _, n)| n + 1);
                    let next = match (last, route.at) {
                        (Some(from), Some(to)) => Some((from, to, n)),
                        _ => glide,
                    };
                    ui.update(cx, |ui, _| {
                        ui.trains.insert(id, (route.at, next));
                    });
                }
                None => ui.update(cx, |ui, _| {
                    ui.trains.insert(id, (route.at, None));
                }),
            }
        }

        let width = area.get().size.width.to_f64() as f32;
        let geometry = Rc::new(lay_out(
            &stations,
            &routes,
            if width > 0. { width } else { 900. },
        ));

        let valid = |t: Target| match t {
            Target::Station(ix) => ix < count,
            Target::Line(ix) => ix < routes.len(),
        };
        let hovered = ui.read(cx).hovered.filter(|t| valid(*t));
        let focused = stops.iter().position(|stop| stop.is_focused(window));
        let open = ui.read(cx).open.filter(|t| valid(*t));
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
            theme.yellow,
            theme.cyan,
            theme.red,
        ];
        let colors: Vec<Hsla> = routes
            .iter()
            .enumerate()
            .map(|(r, route)| {
                self.lines[route.source]
                    .color
                    .unwrap_or(palette[r % palette.len()])
            })
            .collect();

        // Which lines run through each station, and which trains are at it.
        let through: Vec<Vec<usize>> = (0..count)
            .map(|ix| {
                (0..routes.len())
                    .filter(|r| routes[*r].stops.contains(&ix))
                    .collect()
            })
            .collect();
        let trains_at: Vec<Vec<usize>> = (0..count)
            .map(|ix| {
                (0..routes.len())
                    .filter(|r| {
                        let route = &routes[*r];
                        self.lines[route.source].status == LineStatus::Running
                            && route.at.map(|a| route.stops[a]) == Some(ix)
                    })
                    .collect()
            })
            .collect();
        let passed = |ix: usize| {
            routes.iter().any(|route| match route.at {
                Some(a) => route.stops[..=a].contains(&ix),
                None => false,
            })
        };

        let lit_routes: Option<Vec<bool>> = hovered.map(|t| match t {
            Target::Station(ix) => (0..routes.len())
                .map(|r| through[ix].contains(&r))
                .collect(),
            Target::Line(n) => (0..routes.len()).map(|r| r == n).collect(),
        });
        let lit_stations: Option<Vec<bool>> = hovered.map(|t| match t {
            Target::Station(ix) => (0..count).map(|j| j == ix).collect(),
            Target::Line(n) => (0..count).map(|j| routes[n].stops.contains(&j)).collect(),
        });

        let describe_station = |ix: usize| -> String {
            let s = &stations[ix];
            let mut words = s.label.to_string();
            let names: Vec<String> = through[ix]
                .iter()
                .map(|r| self.lines[routes[*r].source].name.to_string())
                .collect();
            if names.len() > 1 {
                words.push_str(&format!(", interchange, {} lines", join_and(&names)));
            } else if let Some(name) = names.first() {
                words.push_str(&format!(", {name} line"));
            }
            match s.status {
                Some(StationStatus::Waiting) => words.push_str(", waiting for approval"),
                Some(StationStatus::Failed) => words.push_str(", failed"),
                None => {}
            }
            match trains_at[ix].len() {
                0 if passed(ix) => words.push_str(", done"),
                0 => {}
                1 => words.push_str(", a train is here"),
                n => words.push_str(&format!(", {n} trains are here")),
            }
            words
        };
        let describe_line = |r: usize| -> String {
            let route = &routes[r];
            let line = &self.lines[route.source];
            let mut words = format!("{} line", line.name);
            if let Some(model) = &line.model {
                words.push_str(&format!(", {model}"));
            }
            let total = route.stops.len();
            match (line.status, route.at) {
                (LineStatus::Idle, _) | (_, None) => words.push_str(", not started"),
                (LineStatus::Done, _) => words.push_str(&format!(", arrived, {total} stations")),
                (LineStatus::Running, Some(a)) => words.push_str(&format!(
                    ", at {}, {} of {total} stations",
                    stations[route.stops[a]].label,
                    a + 1
                )),
            }
            words
        };

        let select = {
            let handler = self.on_select.clone();
            let ids: Vec<SharedString> = stations.iter().map(|s| s.id.clone()).collect();
            let line_ids: Vec<SharedString> = routes
                .iter()
                .map(|r| self.lines[r.source].id.clone())
                .collect();
            Rc::new(
                move |t: Option<Target>, window: &mut Window, cx: &mut App| {
                    if let Some(handler) = &handler {
                        let selection = t.map(|t| match t {
                            Target::Station(ix) => MetroSelection::Station(ids[ix].clone()),
                            Target::Line(n) => MetroSelection::Line(line_ids[n].clone()),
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
                    if let Target::Station(ix) = t {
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

        // The lines: full colour behind each train, see-through ahead. On
        // first view they fade in one after another.
        let lines_layer = {
            let geometry = geometry.clone();
            let colors = colors.clone();
            let lit = lit_routes.clone();
            let ahead: Vec<Option<usize>> = routes
                .iter()
                .map(|route| match self.lines[route.source].status {
                    LineStatus::Done => None,
                    LineStatus::Idle => Some(0),
                    LineStatus::Running => Some(route.at.unwrap_or(0)),
                })
                .collect();
            let lines = routes.len().max(1) as f32;
            let draw = Rc::new(
                move |bounds: Bounds<Pixels>, intro: f32, window: &mut Window| {
                    let (ox, oy) = (bounds.left().to_f64() as f32, bounds.top().to_f64() as f32);
                    for leg in &geometry.legs {
                        let r = leg.route;
                        let fade = ((intro * (lines + 1.) - r as f32) / 1.5).clamp(0., 1.);
                        if fade <= 0. {
                            continue;
                        }
                        let dim = lit.as_ref().is_some_and(|l| !l[r]);
                        let behind = ahead[r].is_none_or(|a| leg.leg < a);
                        let strength = match (behind, dim) {
                            // Lines stay pale and thin so the stations and
                            // their names carry the map.
                            (true, false) => 0.5,
                            (false, false) => 0.22,
                            (true, true) => 0.12,
                            (false, true) => 0.06,
                        };
                        let points: Vec<(f32, f32)> = round_corners(&leg.points, 14.)
                            .into_iter()
                            .map(|(x, y)| (x + ox, y + oy))
                            .collect();
                        wire_stroke(&points, LINE_W, colors[r].opacity(strength * fade), window);
                    }
                },
            );
            if still {
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| draw(bounds, 1., window),
                )
                .absolute()
                .inset_0()
                .into_any_element()
            } else {
                div()
                    .absolute()
                    .inset_0()
                    .with_animation(
                        part("intro-lines".into()),
                        Animation::new(Duration::from_millis(250 + 60 * routes.len() as u64)),
                        move |this, t| {
                            let draw = draw.clone();
                            this.child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| draw(bounds, t, window),
                                )
                                .absolute()
                                .inset_0(),
                            )
                        },
                    )
                    .into_any_element()
            }
        };

        let measure = canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
            .absolute()
            .inset_0();

        let station = |ix: usize| -> AnyElement {
            let s = &stations[ix];
            let (x, y) = geometry.stations[ix];
            let hub = through[ix].len() > 1;
            let r = if hub { HUB_R } else { STOP_R };
            let dim = lit_stations.as_ref().is_some_and(|l| !l[ix]);
            let ring = match s.status {
                Some(StationStatus::Waiting) => amber,
                Some(StationStatus::Failed) => red,
                None if hub || through[ix].is_empty() => ink.opacity(0.45),
                None => {
                    let line = through[ix][0];
                    if passed(ix) || self.lines[routes[line].source].status == LineStatus::Done {
                        colors[line]
                    } else {
                        colors[line].opacity(0.45)
                    }
                }
            };
            let fill = match s.status {
                Some(StationStatus::Waiting) => amber.opacity(0.22),
                Some(StationStatus::Failed) => red.opacity(0.18),
                None => card_bg,
            };
            let toggle = toggle.clone();
            let hover = hover.clone();
            let here = focused == Some(ix) && keyboard;
            let stop = stops[ix].clone();
            let key_stop = stop.clone();
            let key_toggle = toggle.clone();
            let dot = div()
                .id(part(format!("station-{ix}")))
                .track_focus(&stop)
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if key_stop.is_focused(window)
                        && matches!(event.keystroke.key.as_str(), "enter" | "space")
                    {
                        key_toggle(Target::Station(ix), window, cx);
                        cx.stop_propagation();
                    }
                })
                .absolute()
                .left(px(x - r))
                .top(px(y - r))
                .size(px(r * 2.))
                .rounded_full_style(cx)
                .bg(fill)
                .border(px(1.5))
                .border_color(ring)
                .opacity(if dim { 0.3 } else { 1. })
                .cursor_pointer()
                .hover(|this| this.border_color(ink))
                .active(|this| this.bg(ink.opacity(0.18)))
                .role(Role::Button)
                .aria_label(describe_station(ix))
                .aria_expanded(open == Some(Target::Station(ix)))
                .on_hover(move |inside, _, cx| hover(Target::Station(ix), *inside, cx))
                .on_click(move |_, window, cx| toggle(Target::Station(ix), window, cx));
            let dot = if s.status == Some(StationStatus::Waiting) && !still {
                dot.with_animation(
                    part(format!("breathe-{ix}")),
                    Animation::new(Duration::from_millis(2_400)).repeat(),
                    move |this, t| {
                        let swell = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                        this.bg(amber.opacity(0.15 + 0.35 * swell))
                    },
                )
                .into_any_element()
            } else {
                dot.into_any_element()
            };
            let label = geometry.labels[ix];
            div()
                .child(
                    div()
                        .absolute()
                        .left(px(x - r - 4.))
                        .top(px(y - r - 4.))
                        .size(px(r * 2. + 8.))
                        .rounded_full_style(cx)
                        .when(here, |this| this.border_2().border_color(blue)),
                )
                .child(dot)
                .child(
                    div()
                        .absolute()
                        .left(px(label.left))
                        .top(px(label.top))
                        .w(px(label.width))
                        .h(px(LABEL_H))
                        .px_1()
                        .rounded(corner::sm(cx))
                        .bg(card_bg)
                        .text_size(px(13.))
                        .line_height(px(LABEL_H))
                        .text_center()
                        .truncate()
                        // Names sit quietly beside the lines, as the original
                        // has them; only a stop that needs someone is coloured.
                        .text_color(match s.status {
                            Some(StationStatus::Waiting) => amber,
                            Some(StationStatus::Failed) => red,
                            None => quiet,
                        })
                        .opacity(if dim { 0.35 } else { 1. })
                        .child(s.label.clone()),
                )
                .into_any_element()
        };
        let station_els: Vec<AnyElement> = (0..count).map(station).collect();
        let stations_layer = div().absolute().inset_0().children(station_els);

        // A train per running or finished line, at its stop; several trains
        // at one station sit side by side.
        let trains: Vec<AnyElement> = routes
            .iter()
            .enumerate()
            .filter_map(|(r, route)| {
                let line = &self.lines[route.source];
                let at = route.at?;
                if line.status == LineStatus::Idle {
                    return None;
                }
                let stop = route.stops[at];
                // The train waits on its line just before the station, so
                // the station and its state stay in sight.
                // Several trains at one station queue up one behind another.
                let queue = (0..r)
                    .filter(|m| {
                        let other = &routes[*m];
                        self.lines[other.source].status != LineStatus::Idle
                            && other.at.map(|a| other.stops[a]) == Some(stop)
                    })
                    .count() as f32;
                let radius = if through[stop].len() > 1 {
                    HUB_R
                } else {
                    STOP_R
                };
                let gap = radius + TRAIN / 2. + 2. + queue * (TRAIN + 3.);
                let approach = if at > 0 {
                    track(&geometry.legs, r, at - 1, at)
                } else {
                    track(&geometry.legs, r, (at + 1).min(route.stops.len() - 1), at)
                };
                let before = |path: &[(f32, f32)]| -> Option<(f32, f32)> {
                    let len = length(path);
                    (len > gap * 2.).then(|| {
                        stretch(path, 0., 1. - gap / len)
                            .last()
                            .copied()
                            .unwrap_or(path[0])
                    })
                };
                let (x, y) = geometry.stations[stop];
                let dim = lit_routes.as_ref().is_some_and(|l| !l[r]);
                let running = line.status == LineStatus::Running;
                let body = div()
                    .absolute()
                    .size(px(TRAIN))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(corner::sm(cx))
                    .bg(colors[r])
                    .border_2()
                    .border_color(card_bg)
                    .opacity(if dim { 0.3 } else { 1. })
                    .child(pixel_mark(
                        part(format!("mark-{r}")),
                        &line.name,
                        theme.background,
                        running,
                        still,
                        2.,
                    ));
                let spot = before(&approach).unwrap_or((x, y));
                let home = (spot.0 - TRAIN / 2., spot.1 - TRAIN / 2.);
                let glide = ui
                    .read(cx)
                    .trains
                    .get(&line.id)
                    .and_then(|(_, g)| *g)
                    .filter(|(from, to, _)| *to == at && *from < route.stops.len());
                Some(match glide {
                    Some((from, to, n)) if !still => {
                        let path = track(&geometry.legs, r, from, to);
                        let end = 1. - gap / length(&path).max(gap * 2.);
                        let color = colors[r];
                        let light = path.clone();
                        div()
                            .absolute()
                            .inset_0()
                            .child(div().absolute().inset_0().with_animation(
                                part(format!("light-{r}-{n}")),
                                Animation::new(Duration::from_millis(900)),
                                move |this, t| {
                                    let light = light.clone();
                                    this.child(
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, _, window, _| {
                                                let (ox, oy) = (
                                                    bounds.left().to_f64() as f32,
                                                    bounds.top().to_f64() as f32,
                                                );
                                                let moved: Vec<(f32, f32)> = light
                                                    .iter()
                                                    .map(|(x, y)| (x + ox, y + oy))
                                                    .collect();
                                                if t < 1. {
                                                    wire_light(&moved, t, color, window);
                                                }
                                            },
                                        )
                                        .absolute()
                                        .inset_0(),
                                    )
                                },
                            ))
                            .child(body.with_animation(
                                part(format!("glide-{r}-{n}")),
                                Animation::new(Duration::from_millis(800)),
                                move |this, t| {
                                    let eased = 1. - (1. - t).powi(3);
                                    let p = stretch(&path, 0., (eased * end).max(0.001))
                                        .last()
                                        .copied()
                                        .unwrap_or(spot);
                                    this.left(px(p.0 - TRAIN / 2.)).top(px(p.1 - TRAIN / 2.))
                                },
                            ))
                            .into_any_element()
                    }
                    _ => body.left(px(home.0)).top(px(home.1)).into_any_element(),
                })
            })
            .collect();

        let map = {
            let ui = ui.clone();
            let select = select.clone();
            let points = geometry.stations.clone();
            div()
                .id(part("map".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(format!(
                    "{} metro map",
                    self.title.clone().unwrap_or("Run".into())
                ))
                .when_some(focused.map(describe_station), |this, words| {
                    this.aria_description(words)
                })
                .relative()
                .w_full()
                .h(px(geometry.height))
                .rounded(corner::lg(cx))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let at = stops.iter().position(|stop| stop.is_focused(window));
                    match (key, at) {
                        ("escape", _) => {
                            ui.update(cx, |ui, cx| {
                                ui.open = None;
                                cx.notify();
                            });
                            select(None, window, cx);
                        }
                        (_, Some(ix)) => match step(ix, key, &points) {
                            Some(next) => {
                                stops[next].focus(window, cx);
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
                .child(lines_layer)
                .child(stations_layer)
                .children(trains)
        };

        let legend = h_flex()
            .flex_wrap()
            .gap_2()
            .children(routes.iter().enumerate().map(|(r, route)| {
                let line = &self.lines[route.source];
                let toggle = toggle.clone();
                let hover = hover.clone();
                let is_open = open == Some(Target::Line(r));
                h_flex()
                    .id(part(format!("line-{r}")))
                    .tab_index(0)
                    .gap_2()
                    .h(px(28.))
                    .px_2()
                    .rounded(corner::lg(cx))
                    .border_1()
                    .border_color(if is_open { blue } else { ink.opacity(0.1) })
                    .cursor_pointer()
                    .hover(|this| this.bg(ink.opacity(0.04)))
                    .active(|this| this.bg(ink.opacity(0.08)))
                    .focus_visible(|this| this.border_2().border_color(blue))
                    .role(Role::Button)
                    .aria_label(describe_line(r))
                    .aria_expanded(is_open)
                    .on_hover(move |inside, _, cx| hover(Target::Line(r), *inside, cx))
                    .on_click(move |_, window, cx| toggle(Target::Line(r), window, cx))
                    .child(
                        div()
                            .w(px(14.))
                            .h(px(4.))
                            .rounded_full_style(cx)
                            .bg(colors[r]),
                    )
                    .child(div().text_label().text_color(ink).child(line.name.clone()))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(18.))
                            .rounded(corner::sm(cx))
                            .bg(colors[r].opacity(0.12))
                            .child(pixel_mark(
                                part(format!("chip-mark-{r}")),
                                &line.name,
                                colors[r],
                                false,
                                true,
                                2.,
                            )),
                    )
            }));

        let details = open.map(|t| {
            let body = v_flex()
                .gap_1()
                .p_3()
                .rounded(corner::xl(cx))
                .bg(ink.opacity(0.04));
            match t {
                Target::Station(ix) => {
                    let s = &stations[ix];
                    let waiting = s.status == Some(StationStatus::Waiting);
                    let close = {
                        let ui = ui.clone();
                        move |cx: &mut App| {
                            ui.update(cx, |ui, cx| {
                                ui.open = None;
                                cx.notify();
                            })
                        }
                    };
                    let approve = self.on_approve.clone().filter(|_| waiting).map(|handler| {
                        let id = s.id.clone();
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
                    let reject = self.on_reject.clone().filter(|_| waiting).map(|handler| {
                        let id = s.id.clone();
                        Button::new(part("reject".into()))
                            .ghost()
                            .small()
                            .label("Reject")
                            .on_click(move |_, window, cx| {
                                handler(&id, window, cx);
                                close(cx);
                            })
                    });
                    let has_actions = approve.is_some() || reject.is_some();
                    body.child(div().text_label().text_color(ink).child(s.label.clone()))
                        .child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(describe_station(ix)),
                        )
                        .when_some(s.detail.clone(), |this, d| {
                            this.child(div().text_body().text_color(ink).child(d))
                        })
                        .when(!s.tools.is_empty() || s.duration.is_some(), |this| {
                            let mut facts = Vec::new();
                            if !s.tools.is_empty() {
                                facts.push(format!("Tools: {}", s.tools.join(", ")));
                            }
                            if let Some(d) = &s.duration {
                                facts.push(d.to_string());
                            }
                            this.child(
                                div()
                                    .text_caption()
                                    .text_color(quiet)
                                    .child(facts.join(" · ")),
                            )
                        })
                        .when(has_actions, |this| {
                            this.child(h_flex().gap_2().pt_1().children(approve).children(reject))
                        })
                }
                Target::Line(r) => {
                    let route = &routes[r];
                    body.child(div().text_label().text_color(ink).child(describe_line(r)))
                        .child(h_flex().flex_wrap().gap_x_2().gap_y_1().children(
                            route.stops.iter().enumerate().map(|(k, ix)| {
                                let reached = route.at.is_some_and(|a| k <= a);
                                let here = route.at == Some(k)
                                    && self.lines[route.source].status == LineStatus::Running;
                                h_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .size(px(8.))
                                            .rounded_full_style(cx)
                                            .border_2()
                                            .border_color(colors[r])
                                            .when(reached, |this| this.bg(colors[r])),
                                    )
                                    .child(
                                        div()
                                            .text_caption()
                                            .text_color(if reached { ink } else { quiet })
                                            .when(here, |this| this.font_semibold())
                                            .child(stations[*ix].label.clone()),
                                    )
                            }),
                        ))
                }
            }
        });

        let running = routes
            .iter()
            .filter(|r| self.lines[r.source].status == LineStatus::Running && r.at.is_some())
            .count();
        let waiting = stations
            .iter()
            .filter(|s| s.status == Some(StationStatus::Waiting))
            .count();
        let summary = match (running, waiting) {
            (0, 0)
                if routes
                    .iter()
                    .all(|r| self.lines[r.source].status == LineStatus::Done) =>
            {
                "All lines arrived".to_string()
            }
            (0, 0) => "Not started".to_string(),
            (n, 0) => format!("{n} running"),
            (n, w) => format!("{n} running · {w} waiting"),
        };
        // The run's state is read out by a status with no size rather than
        // written in the corner, which the original keeps clear.
        let status = div()
            .id(part("summary".into()))
            .role(Role::Status)
            .aria_label(summary)
            .absolute()
            .size_0()
            .overflow_hidden();
        panel(cx)
            .id(self.id.clone())
            .relative()
            .child(status)
            .w_full()
            .border_1()
            .border_color(look::ink::hairline(cx))
            .p_5()
            .v_flex()
            .gap_3()
            .child(
                h_flex().gap_3().child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_title()
                        .child(self.title.clone().unwrap_or("Run".into())),
                ),
            )
            .child(legend)
            .child(map)
            .children(details)
            .refine_style(&self.style)
    }
}

fn length(points: &[(f32, f32)]) -> f32 {
    points
        .windows(2)
        .map(|p| ((p[1].0 - p[0].0).powi(2) + (p[1].1 - p[0].1).powi(2)).sqrt())
        .sum()
}

fn join_and(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> (Vec<MetroStation>, Vec<MetroLine>) {
        (
            vec![
                MetroStation::new("brief", "Brief", 0, 1),
                MetroStation::new("split", "Split", 1, 1),
                MetroStation::new("code", "Code", 2, 0),
                MetroStation::new("notes", "Notes", 2, 2),
                MetroStation::new("review", "Review", 3, 1),
                MetroStation::new("review", "Again", 4, 1),
            ],
            vec![
                MetroLine::new("lead", "Lead", ["brief", "split", "review"]).at("review"),
                MetroLine::new("coder", "Coder", ["split", "code", "nowhere", "review"])
                    .at("missing"),
                MetroLine::new("writer", "Writer", ["split", "notes", "review"])
                    .status(LineStatus::Done),
                MetroLine::new("idle", "Idle", ["brief"]).status(LineStatus::Idle),
                MetroLine::new("lead", "Twice", ["brief"]),
            ],
        )
    }

    #[test]
    fn cleaning_drops_repeats_and_unknown_stops() {
        let (stations, lines) = map();
        let (kept, routes) = clean(&stations, &lines);
        assert_eq!(kept.len(), 5);
        assert_eq!(routes.len(), 4);
        assert_eq!(routes[0].at, Some(2));
        assert_eq!(routes[1].stops, vec![1, 2, 4]);
        assert_eq!(routes[1].at, Some(0));
        assert_eq!(routes[2].at, Some(2));
        assert_eq!(routes[3].at, None);
    }

    #[test]
    fn paths_bend_at_45_degrees_and_shared_legs_run_apart() {
        assert_eq!(octilinear((0., 0.), (100., 0.)), vec![(0., 0.), (100., 0.)]);
        let bend = octilinear((0., 0.), (100., 40.));
        assert_eq!(bend, vec![(0., 0.), (30., 0.), (70., 40.), (100., 40.)]);
        let moved = offset(&[(0., 0.), (10., 0.)], 5.);
        assert_eq!(moved, vec![(0., 5.), (10., 5.)]);

        let (stations, lines) = map();
        let (kept, routes) = clean(&stations, &lines);
        let geometry = lay_out(&kept, &routes, 900.);
        assert_eq!(geometry.legs.len(), 2 + 2 + 2);
        let pair = [
            MetroLine::new("a", "A", ["brief", "split"]),
            MetroLine::new("b", "B", ["split", "brief"]),
        ];
        let (kept2, routes2) = clean(&kept, &pair);
        let side = lay_out(&kept2, &routes2, 900.);
        let (a, b) = (&side.legs[0].points, &side.legs[1].points);
        assert_eq!((a[0].1 - b[1].1).abs(), SPREAD);
        // Every station has a name that doesn't overlap another.
        for (i, a) in geometry.labels.iter().enumerate() {
            for b in &geometry.labels[i + 1..] {
                let apart = a.left + a.width <= b.left
                    || b.left + b.width <= a.left
                    || a.top + LABEL_H <= b.top
                    || b.top + LABEL_H <= a.top;
                assert!(apart);
            }
        }
    }

    #[test]
    fn keys_walk_to_the_nearest_station() {
        let points = [(0., 50.), (100., 50.), (200., 0.), (200., 100.)];
        assert_eq!(step(0, "right", &points), Some(1));
        assert_eq!(step(1, "up", &points), Some(2));
        assert_eq!(step(1, "down", &points), Some(3));
        assert_eq!(step(0, "left", &points), None);
        assert_eq!(step(2, "home", &points), Some(0));
        assert_eq!(step(0, "end", &points), Some(3));
        assert_eq!(
            join_and(&["A".into(), "B".into(), "C".into()]),
            "A, B and C"
        );
    }
}
