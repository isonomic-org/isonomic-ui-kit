// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent loop: a run of agents working in fixed steps, as a row of cards,
//! with every time the run went back drawn underneath as a stepped line
//! (down, across, up into the step it went back to) with its count on it,
//! and what each step made laid out below.

use std::{cell::Cell, rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, StyledExt as _, TextRole as _, h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ElementId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::common::{inset, panel, round_corners, stretch};

type TimeFormat = Rc<dyn Fn(f64) -> String>;
type SelectHandler = Rc<dyn Fn(Option<&LoopSelection>, &mut Window, &mut App)>;

/// Height of a step card: three fixed lines.
const CARD_H: f32 = 84.;
/// Widest and narrowest a card gets in a row.
const CARD_MAX: f32 = 260.;
const CARD_MIN: f32 = 124.;
/// Under this width the steps stack.
const STACK: f32 = 560.;
/// Room an arc keeps from the cards.
const CLEAR: f32 = 8.;
/// Depth of the first arc, and what each nesting adds.
const DEPTH: f32 = 30.;
const NEST: f32 = 22.;
/// Width of an artifact tile.
const TILE: f32 = 118.;

/// Where a step is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepStatus {
    #[default]
    Queued,
    Running,
    Done,
    Failed,
}

/// One step of the run.
#[derive(Clone, Debug, PartialEq)]
pub struct LoopStep {
    id: SharedString,
    label: SharedString,
    status: StepStatus,
    agent: Option<SharedString>,
    color: Option<Hsla>,
    model: Option<SharedString>,
    summary: Option<SharedString>,
    time: Option<f64>,
    tokens: Option<f64>,
    progress: Option<f32>,
    tools: Vec<SharedString>,
}

/// The run going back from a later step to an earlier one, or the same one.
#[derive(Clone, Debug, PartialEq)]
pub struct LoopBack {
    id: Option<SharedString>,
    from: SharedString,
    to: SharedString,
    count: usize,
    label: Option<SharedString>,
    reasons: Vec<SharedString>,
}

/// What an artifact is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ArtifactKind {
    #[default]
    Screenshot,
    Log,
}

/// Whether an artifact passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArtifactStatus {
    Pass,
    Fail,
}

/// Something a step made.
#[derive(Clone, Debug, PartialEq)]
pub struct LoopArtifact {
    id: SharedString,
    title: SharedString,
    kind: ArtifactKind,
    step: Option<SharedString>,
    status: Option<ArtifactStatus>,
    lines: Vec<SharedString>,
    meta: Option<SharedString>,
}

/// What a card opened on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoopSelection {
    Step(SharedString),
    Loop(SharedString),
    Artifact(SharedString),
}

/// A loop that made it through cleaning: indices into the steps.
#[derive(Clone, Debug, PartialEq)]
pub struct Arc {
    pub id: SharedString,
    pub from: usize,
    pub to: usize,
    pub count: usize,
    /// How many arcs it wraps around.
    pub level: usize,
}

/// Keeps loops that go back to a step that exists (or stay on one), drops
/// forward loops and repeated ids, and nests the longer ones outside.
pub fn clean_loops(steps: &[LoopStep], loops: &[LoopBack]) -> Vec<(Arc, usize)> {
    let find = |id: &SharedString| steps.iter().position(|step| &step.id == id);
    let mut seen: Vec<SharedString> = Vec::new();
    let mut arcs: Vec<(Arc, usize)> = Vec::new();
    for (source, back) in loops.iter().enumerate() {
        let (Some(from), Some(to)) = (find(&back.from), find(&back.to)) else {
            continue;
        };
        if to > from {
            continue;
        }
        let id = back
            .id
            .clone()
            .unwrap_or_else(|| format!("{}-{}", back.from, back.to).into());
        if seen.contains(&id) {
            continue;
        }
        seen.push(id.clone());
        arcs.push((
            Arc {
                id,
                from,
                to,
                count: back.count,
                level: 0,
            },
            source,
        ));
    }
    let mut order: Vec<usize> = (0..arcs.len()).collect();
    order.sort_by_key(|ix| arcs[*ix].0.from - arcs[*ix].0.to);
    for (n, &ix) in order.iter().enumerate() {
        let (lo, hi) = (arcs[ix].0.to, arcs[ix].0.from);
        let level = order[..n]
            .iter()
            .filter(|other| {
                let other = &arcs[**other].0;
                other.to <= hi && other.from >= lo
            })
            .map(|other| arcs[*other].0.level + 1)
            .max()
            .unwrap_or(0);
        arcs[ix].0.level = level;
    }
    arcs
}

/// Where the cards and arcs sit, in px from the diagram's top left.
#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    pub stacked: bool,
    /// Left, top and width of every card.
    pub cards: Vec<(f32, f32, f32)>,
    /// Per arc: start, two control points, end, and where its count sits.
    pub arcs: Vec<[(f32, f32); 5]>,
    pub height: f32,
}

/// Lays out `count` cards in `width`: a row while they fit at their
/// narrowest, a stack with the arcs down the right side below that.
pub fn lay_out(count: usize, width: f32, arcs: &[Arc]) -> Geometry {
    let deepest = arcs
        .iter()
        .map(|arc| arc.level)
        .max()
        .map_or(0., |l| l as f32);
    let reach = DEPTH + NEST * deepest + 14.;
    let stacked = width < STACK;
    if count == 0 {
        return Geometry {
            stacked,
            cards: Vec::new(),
            arcs: Vec::new(),
            height: 0.,
        };
    }
    if stacked {
        let card_w = (width - reach - CLEAR).max(80.);
        let gap = 18.;
        let cards: Vec<(f32, f32, f32)> = (0..count)
            .map(|ix| (0., ix as f32 * (CARD_H + gap), card_w))
            .collect();
        let side = card_w + CLEAR;
        let anchor = |ix: usize, up: bool| {
            let (_, top, _) = cards[ix];
            (side, top + CARD_H / 2. + if up { -10. } else { 10. })
        };
        let arcs = arcs
            .iter()
            .map(|arc| {
                let depth = DEPTH + NEST * arc.level as f32;
                let start = anchor(arc.from, arc.from == arc.to);
                let end = anchor(arc.to, false);
                let end = if arc.from == arc.to {
                    end
                } else {
                    (end.0, end.1 - 20.)
                };
                let bulge = side + depth * 4. / 3.;
                [
                    start,
                    (bulge, start.1),
                    (bulge, end.1),
                    end,
                    (side + depth, (start.1 + end.1) / 2.),
                ]
            })
            .collect();
        let height = count as f32 * (CARD_H + gap) - gap;
        return Geometry {
            stacked,
            cards,
            arcs,
            height,
        };
    }
    let mut gap = 32.;
    let mut card_w = (width - gap * (count - 1) as f32) / count as f32;
    if card_w < CARD_MIN {
        gap = 16.;
        card_w = ((width - gap * (count - 1) as f32) / count as f32).max(60.);
    }
    let card_w = card_w.min(CARD_MAX);
    let used = card_w * count as f32 + gap * (count - 1) as f32;
    let left = ((width - used) / 2.).max(0.);
    let cards: Vec<(f32, f32, f32)> = (0..count)
        .map(|ix| (left + ix as f32 * (card_w + gap), 0., card_w))
        .collect();
    let base = CARD_H + CLEAR;
    let centre = |ix: usize| cards[ix].0 + card_w / 2.;
    let arcs = arcs
        .iter()
        .map(|arc| {
            let depth = DEPTH + NEST * arc.level as f32;
            let (start, end) = if arc.from == arc.to {
                (centre(arc.from) + 14., centre(arc.to) - 14.)
            } else {
                (centre(arc.from) - 10., centre(arc.to) + 10.)
            };
            let low = base + depth * 4. / 3.;
            [
                (start, base),
                (start, low),
                (end, low),
                (end, base),
                ((start + end) / 2., base + depth),
            ]
        })
        .collect();
    Geometry {
        stacked,
        cards,
        arcs,
        height: base + reach,
    }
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

/// "940", "4.8K", "48K", "1.2M".
pub fn format_tokens(tokens: f64) -> String {
    let trim = |text: String| text.strip_suffix(".0").map(str::to_string).unwrap_or(text);
    let tokens = tokens.max(0.);
    if tokens < 1_000. {
        format!("{}", tokens.round())
    } else if tokens < 10_000. {
        trim(format!("{:.1}", tokens / 1_000.)) + "K"
    } else if tokens < 999_500. {
        format!("{}K", (tokens / 1_000.).round())
    } else {
        trim(format!("{:.1}", tokens / 1_000_000.)) + "M"
    }
}

/// The run's state in a few words: "Running · Build", "Done", "Failed · QA".
pub fn run_state(steps: &[LoopStep]) -> String {
    if let Some(step) = steps.iter().find(|s| s.status == StepStatus::Running) {
        format!("Running · {}", step.label)
    } else if let Some(step) = steps.iter().find(|s| s.status == StepStatus::Failed) {
        format!("Failed · {}", step.label)
    } else if !steps.is_empty() && steps.iter().all(|s| s.status == StepStatus::Done) {
        "Done".into()
    } else {
        "Waiting".into()
    }
}

/// A 3 × 3 mirrored mark drawn from a name, so each agent keeps its own.
pub fn mark_bits(name: &str) -> [bool; 9] {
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

/// A row of agents working in steps, with the times the run went back.
#[derive(IntoElement)]
pub struct AgentLoop {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    subtitle: Option<SharedString>,
    steps: Vec<LoopStep>,
    loops: Vec<LoopBack>,
    artifacts: Vec<LoopArtifact>,
    iteration: Option<usize>,
    on_select: Option<SelectHandler>,
    format_time: TimeFormat,
}

/// What can hold the pointer or the focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Step(usize),
    Loop(usize),
    Artifact(usize),
}

struct Ui {
    hovered: Option<Target>,
    focused: Option<usize>,
    open: Option<Target>,
}

/// The stepped line a loop takes, from its five layout points (start, two
/// guides, end, and where its count sits): straight out from the card to
/// the count's depth, across, and straight back into the step it lands on,
/// with the corners rounded.
pub fn loop_route(points: [(f32, f32); 5]) -> Vec<(f32, f32)> {
    let [start, guide, _, end, apex] = points;
    // A row leaves downward (the first guide is straight below the start);
    // a stack leaves sideways.
    let corners = if (guide.0 - start.0).abs() < 0.5 {
        vec![start, (start.0, apex.1), (end.0, apex.1), end]
    } else {
        vec![start, (apex.0, start.1), (apex.0, end.1), end]
    };
    round_corners(&corners, 6.)
}

mod render;
mod state;

#[cfg(test)]
mod tests;
