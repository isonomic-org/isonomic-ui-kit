// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent metro map: a multi-agent run drawn as a metro map. Every agent is a
//! line, every step a station, lines meet at interchanges where work is handed
//! over, and a train rides each line to show where its agent is now.

use std::{collections::HashMap, rc::Rc, time::Duration};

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
const LABEL_GAP: f32 = 10.;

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

fn label_width(station: &MetroStation) -> f32 {
    (station.label.chars().count() as f32 * 7.6 + 14.).min(COL_MAX - LABEL_GAP)
}

fn minimum_width(stations: &[MetroStation]) -> f32 {
    let cols = stations.iter().map(|s| s.col).max().unwrap_or(0);
    // Let the scrollable grid grow before truncating ordinary station names.
    // Keep the same column spacing throughout, including off-screen stations.
    let gap = stations
        .iter()
        .map(|s| label_width(s) + LABEL_GAP)
        .fold(COL_MIN, f32::max);
    MARGIN_X * 2. + cols as f32 * gap
}

/// Lay the map out on its grid at this width.
pub fn lay_out(stations: &[MetroStation], routes: &[Route], width: f32) -> Geometry {
    let grid_width = width.max(minimum_width(stations));
    let cols = stations.iter().map(|s| s.col).max().unwrap_or(0);
    let rows = stations.iter().map(|s| s.row).max().unwrap_or(0);
    let col_gap = if cols == 0 {
        COL_MAX
    } else {
        ((grid_width - MARGIN_X * 2.) / cols as f32).clamp(COL_MIN, COL_MAX)
    };
    let span = col_gap * cols as f32;
    let left = ((grid_width - span) / 2.).max(MARGIN_X);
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
        let width = label_width(s).min(grid_width);
        let rect = |(dx, dy): (f32, f32)| -> Label {
            let reach = 13.;
            let left = match dx {
                d if d > 0. => x + reach - if dy != 0. { 4. } else { 0. },
                d if d < 0. => x - reach - width + if dy != 0. { 4. } else { 0. },
                _ => (x - width / 2.).clamp(0., grid_width - width),
            };
            let top = match dy {
                d if d > 0. => y + reach - if dx != 0. { 4. } else { 0. },
                d if d < 0. => y - reach - LABEL_H + if dx != 0. { 4. } else { 0. },
                _ => y - LABEL_H / 2.,
            };
            Label { left, top, width }
        };
        let fits = |dir| {
            let r = rect(dir);
            r.left >= 0. && r.left + r.width <= grid_width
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
        let wanted = s.side.map(side_dir).filter(|&dir| fits(dir));
        let order = wanted.into_iter().chain(SPOTS);
        let mut chosen = None;
        for dir in order {
            if fits(dir) && free(dir, &labels) {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Station(usize),
    Line(usize),
}

#[derive(Default)]
struct Ui {
    viewport: crate::common::DiagramViewport,
    hovered: Option<Target>,
    focused: Option<usize>,
    open: Option<Target>,
    /// Each line's last stop, and its last move with a count to restart the
    /// glide.
    trains: HashMap<SharedString, (Option<usize>, Option<(usize, usize, usize)>)>,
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

mod render;
mod state;

#[cfg(test)]
mod tests;
