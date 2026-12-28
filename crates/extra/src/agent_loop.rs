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

impl StepStatus {
    fn word(self) -> &'static str {
        match self {
            StepStatus::Queued => "queued",
            StepStatus::Running => "running",
            StepStatus::Done => "done",
            StepStatus::Failed => "failed",
        }
    }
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

impl LoopStep {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            status: StepStatus::default(),
            agent: None,
            color: None,
            model: None,
            summary: None,
            time: None,
            tokens: None,
            progress: None,
            tools: Vec::new(),
        }
    }

    pub fn status(mut self, status: StepStatus) -> Self {
        self.status = status;
        self
    }

    /// The agent doing the step: its mark is drawn from this name.
    pub fn agent(mut self, agent: impl Into<SharedString>) -> Self {
        self.agent = Some(agent.into());
        self
    }

    /// The agent's colour, for its mark and its running wash.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// What the step did, in one short line.
    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    /// How long it took, in ms.
    pub fn time(mut self, ms: f64) -> Self {
        self.time = Some(ms);
        self
    }

    pub fn tokens(mut self, tokens: f64) -> Self {
        self.tokens = Some(tokens);
        self
    }

    /// 0 to 1 on the running step; without it the bar sweeps.
    pub fn progress(mut self, progress: f32) -> Self {
        self.progress = Some(progress.clamp(0., 1.));
        self
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.tools = tools.into_iter().map(Into::into).collect();
        self
    }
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

impl LoopBack {
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>, count: usize) -> Self {
        Self {
            id: None,
            from: from.into(),
            to: to.into(),
            count,
            label: None,
            reasons: Vec::new(),
        }
    }

    pub fn id(mut self, id: impl Into<SharedString>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// What sends the run back, e.g. "checks failed".
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Why it went back, once per time.
    pub fn reasons(mut self, reasons: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.reasons = reasons.into_iter().map(Into::into).collect();
        self
    }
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

impl LoopArtifact {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        kind: ArtifactKind,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            kind,
            step: None,
            status: None,
            lines: Vec::new(),
            meta: None,
        }
    }

    /// The step that made it.
    pub fn step(mut self, step: impl Into<SharedString>) -> Self {
        self.step = Some(step.into());
        self
    }

    pub fn status(mut self, status: ArtifactStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// A log's lines.
    pub fn lines(mut self, lines: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.lines = lines.into_iter().map(Into::into).collect();
        self
    }

    /// A short note under the title, e.g. "375 × 812".
    pub fn meta(mut self, meta: impl Into<SharedString>) -> Self {
        self.meta = Some(meta.into());
        self
    }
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

impl AgentLoop {
    pub fn new(id: impl Into<ElementId>, steps: impl IntoIterator<Item = LoopStep>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Agent loop".into(),
            subtitle: None,
            steps: steps.into_iter().collect(),
            loops: Vec::new(),
            artifacts: Vec::new(),
            iteration: None,
            on_select: None,
            format_time: Rc::new(format_time),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn loops(mut self, loops: impl IntoIterator<Item = LoopBack>) -> Self {
        self.loops = loops.into_iter().collect();
        self
    }

    pub fn artifacts(mut self, artifacts: impl IntoIterator<Item = LoopArtifact>) -> Self {
        self.artifacts = artifacts.into_iter().collect();
        self
    }

    /// The iteration in the head; by default one plus every time the run
    /// went back.
    pub fn iteration(mut self, iteration: usize) -> Self {
        self.iteration = Some(iteration);
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&LoopSelection>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn format_time(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format_time = Rc::new(format);
        self
    }
}

impl Styled for AgentLoop {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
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

impl RenderOnce for AgentLoop {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let steps = Rc::new(self.steps.clone());
        let count = steps.len();
        let cleaned = clean_loops(&steps, &self.loops);
        let arcs: Vec<Arc> = cleaned.iter().map(|(arc, _)| arc.clone()).collect();
        let step_of = |id: &Option<SharedString>| {
            id.as_ref()
                .and_then(|id| steps.iter().position(|step| &step.id == id))
        };
        let made_by: Vec<Option<usize>> = self.artifacts.iter().map(|a| step_of(&a.step)).collect();

        let ui = window.use_keyed_state(part("ui".into()), cx, |_, _| Ui {
            hovered: None,
            focused: None,
            open: None,
        });
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        // Every step, count and artifact is a Tab stop of its own.
        let mut stop = |name: String| {
            window
                .use_keyed_state(part(name), cx, |_, cx| cx.focus_handle().tab_stop(true))
                .read(cx)
                .clone()
        };
        let step_stops: Vec<FocusHandle> = (0..self.steps.len())
            .map(|ix| stop(format!("stop-step-{ix}")))
            .collect();
        let loop_stops: Vec<FocusHandle> = (0..arcs.len())
            .map(|n| stop(format!("stop-loop-{n}")))
            .collect();
        let made_stops: Vec<FocusHandle> = (0..self.artifacts.len())
            .map(|n| stop(format!("stop-made-{n}")))
            .collect();
        let keyboard = window.last_input_was_keyboard();
        let area = window
            .use_keyed_state(part("area".into()), cx, |_, _| {
                Rc::new(Cell::new(Bounds::<Pixels>::default()))
            })
            .read(cx)
            .clone();
        let width = area.get().size.width.to_f64() as f32;
        let geometry = lay_out(count, if width > 0. { width } else { 900. }, &arcs);

        let valid = |target: Target| match target {
            Target::Step(ix) => ix < count,
            Target::Loop(ix) => ix < arcs.len(),
            Target::Artifact(ix) => ix < self.artifacts.len(),
        };
        let hovered = ui.read(cx).hovered.filter(|t| valid(*t));
        let focused = step_stops.iter().position(|stop| stop.is_focused(window));
        let open = ui.read(cx).open.filter(|t| valid(*t));

        // What a pointed-at step or count brings forward.
        let near = |target: Target| -> (Vec<bool>, Vec<bool>, Vec<bool>) {
            let mut on_steps = vec![false; count];
            let mut on_arcs = vec![false; arcs.len()];
            let mut on_made = vec![false; self.artifacts.len()];
            match target {
                Target::Step(ix) => {
                    on_steps[ix] = true;
                    for (n, arc) in arcs.iter().enumerate() {
                        if arc.from == ix || arc.to == ix {
                            on_arcs[n] = true;
                        }
                    }
                    for (n, by) in made_by.iter().enumerate() {
                        on_made[n] = *by == Some(ix);
                    }
                }
                Target::Loop(n) => {
                    on_arcs[n] = true;
                    on_steps[arcs[n].from] = true;
                    on_steps[arcs[n].to] = true;
                }
                Target::Artifact(n) => {
                    on_made[n] = true;
                    if let Some(by) = made_by[n] {
                        on_steps[by] = true;
                    }
                }
            }
            (on_steps, on_arcs, on_made)
        };
        let lit = hovered.map(near);

        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let line = ink.opacity(0.1);
        let blue = theme.blue;
        let palette = isonomic_ui::component::look::data_palette(cx);
        let agent_color = |ix: usize| steps[ix].color.unwrap_or(palette[ix % palette.len()]);
        let format = self.format_time.clone();
        let runs: Vec<usize> = (0..count)
            .map(|ix| {
                1 + arcs
                    .iter()
                    .filter(|arc| arc.to == ix)
                    .map(|arc| arc.count)
                    .sum::<usize>()
            })
            .collect();
        let went_back: usize = arcs.iter().map(|arc| arc.count).sum();
        let iteration = self.iteration.unwrap_or(1 + went_back);

        let describe_step = |ix: usize| -> String {
            let step = &steps[ix];
            let mut words = format!(
                "{}, step {} of {count}, {}",
                step.label,
                ix + 1,
                step.status.word()
            );
            if let Some(model) = &step.model {
                words.push_str(&format!(", {model}"));
            }
            if let Some(summary) = &step.summary {
                words.push_str(&format!(", {summary}"));
            }
            if let Some(time) = step.time.filter(|t| t.is_finite()) {
                words.push_str(&format!(", {}", format(time)));
            }
            if let Some(tokens) = step.tokens.filter(|t| t.is_finite()) {
                words.push_str(&format!(", {} tokens", format_tokens(tokens)));
            }
            if runs[ix] > 1 {
                words.push_str(&format!(", ran {} times", runs[ix]));
            }
            words
        };
        let describe_loop = |n: usize| -> String {
            let (arc, source) = &cleaned[n];
            let back = &self.loops[*source];
            let route = if arc.from == arc.to {
                format!("{} again", steps[arc.from].label)
            } else {
                format!("{} back to {}", steps[arc.from].label, steps[arc.to].label)
            };
            let times = if arc.count == 1 { "time" } else { "times" };
            match &back.label {
                Some(label) => format!("{label}: {route}, {} {times}", arc.count),
                None => format!("{route}, {} {times}", arc.count),
            }
        };

        let select = {
            let handler = self.on_select.clone();
            let steps = steps.clone();
            let loop_ids: Vec<SharedString> = arcs.iter().map(|a| a.id.clone()).collect();
            let made_ids: Vec<SharedString> = self.artifacts.iter().map(|a| a.id.clone()).collect();
            Rc::new(
                move |target: Option<Target>, window: &mut Window, cx: &mut App| {
                    if let Some(handler) = &handler {
                        let selection = target.map(|t| match t {
                            Target::Step(ix) => LoopSelection::Step(steps[ix].id.clone()),
                            Target::Loop(ix) => LoopSelection::Loop(loop_ids[ix].clone()),
                            Target::Artifact(ix) => LoopSelection::Artifact(made_ids[ix].clone()),
                        });
                        handler(selection.as_ref(), window, cx);
                    }
                },
            )
        };
        let toggle = {
            let ui = ui.clone();
            let select = select.clone();
            Rc::new(move |target: Target, window: &mut Window, cx: &mut App| {
                let now = ui.update(cx, |ui, cx| {
                    ui.open = if ui.open == Some(target) {
                        None
                    } else {
                        Some(target)
                    };
                    if let Target::Step(ix) = target {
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
            Rc::new(move |target: Target, inside: bool, cx: &mut App| {
                ui.update(cx, |ui, cx| {
                    if inside {
                        ui.hovered = Some(target);
                    } else if ui.hovered == Some(target) {
                        ui.hovered = None;
                    }
                    cx.notify();
                });
            })
        };

        // Arrowheads between cards, the arcs and the sparks running on them.
        let lines = {
            let geometry = geometry.clone();
            let arcs = arcs.clone();
            let lit_arcs = lit.as_ref().map(|l| l.1.clone());
            div().absolute().inset_0().with_animation(
                part("sparks".into()),
                Animation::new(Duration::from_millis(2_600)).repeat(),
                move |this, t| {
                    let geometry = geometry.clone();
                    let arcs = arcs.clone();
                    let lit_arcs = lit_arcs.clone();
                    this.child(
                        canvas(
                            |_, _, _| {},
                            move |bounds: Bounds<Pixels>, _, window, _| {
                                let at = |(x, y): (f32, f32)| {
                                    point(bounds.left() + px(x), bounds.top() + px(y))
                                };
                                // Arrowheads in the gaps.
                                for pair in geometry.cards.windows(2) {
                                    let (a, b) = (pair[0], pair[1]);
                                    let (tip, dir) = if geometry.stacked {
                                        ((a.0 + a.2 / 2., b.1 - 4.), (0., 1.))
                                    } else {
                                        ((b.0 - 6., CARD_H / 2.), (1., 0.))
                                    };
                                    let back = (tip.0 - dir.0 * 5., tip.1 - dir.1 * 5.);
                                    let side = (dir.1 * 4., dir.0 * 4.);
                                    let mut path = PathBuilder::stroke(px(1.5));
                                    path.move_to(at((back.0 + side.0, back.1 + side.1)));
                                    path.line_to(at(tip));
                                    path.line_to(at((back.0 - side.0, back.1 - side.1)));
                                    if let Ok(path) = path.build() {
                                        window.paint_path(path, ink.opacity(0.35));
                                    }
                                }
                                for (n, arc) in arcs.iter().enumerate() {
                                    let route = loop_route(geometry.arcs[n]);
                                    let strong = lit_arcs.as_ref().is_none_or(|l| l[n]);
                                    let fired = arc.count > 0;
                                    let color = if !strong {
                                        ink.opacity(0.08)
                                    } else if fired {
                                        ink.opacity(0.4)
                                    } else {
                                        ink.opacity(0.2)
                                    };
                                    let stroke = |points: &[(f32, f32)],
                                                  width: f32,
                                                  color: Hsla,
                                                  window: &mut Window| {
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
                                    if fired {
                                        stroke(&route, 1.25, color, window);
                                    } else {
                                        // Never taken: dashed.
                                        let length: f32 = route
                                            .windows(2)
                                            .map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1))
                                            .sum::<f32>()
                                            .max(1.);
                                        let mut from = 0.;
                                        while from < length {
                                            let piece = stretch(
                                                &route,
                                                from / length,
                                                ((from + 4.) / length).min(1.),
                                            );
                                            stroke(&piece, 1.25, color, window);
                                            from += 8.;
                                        }
                                    }
                                    // Arrowhead where it lands, along the last leg.
                                    if let [.., before, end] = route[..] {
                                        let (dx, dy) = (end.0 - before.0, end.1 - before.1);
                                        let len = (dx * dx + dy * dy).sqrt().max(0.01);
                                        let (ux, uy) = (dx / len, dy / len);
                                        let mut head = PathBuilder::stroke(px(1.25));
                                        head.move_to(at((
                                            end.0 - ux * 5. + uy * 4.,
                                            end.1 - uy * 5. - ux * 4.,
                                        )));
                                        head.line_to(at(end));
                                        head.line_to(at((
                                            end.0 - ux * 5. - uy * 4.,
                                            end.1 - uy * 5. + ux * 4.,
                                        )));
                                        if let Ok(head) = head.build() {
                                            window.paint_path(head, color);
                                        }
                                    }
                                    // A short spark now and then on the lines the run took.
                                    if fired && strong {
                                        let shift = (n as f32 * 0.37) % 1.;
                                        let head_at = ((t + shift) % 1.) * 1.8;
                                        if head_at <= 1. {
                                            for k in 0..8 {
                                                let a = head_at - k as f32 * 0.025;
                                                let b = a - 0.025;
                                                if b < 0. {
                                                    break;
                                                }
                                                stroke(
                                                    &stretch(&route, b, a),
                                                    2.,
                                                    blue.opacity(0.9 * (1. - k as f32 / 8.)),
                                                    window,
                                                );
                                            }
                                        }
                                    }
                                }
                            },
                        )
                        .absolute()
                        .inset_0(),
                    )
                },
            )
        };

        let measure = {
            canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
                .absolute()
                .inset_0()
        };

        let card = |ix: usize| -> AnyElement {
            let step = &steps[ix];
            let (left, top, card_w) = geometry.cards[ix];
            let color = agent_color(ix);
            let running = step.status == StepStatus::Running;
            let dim = lit.as_ref().is_some_and(|l| !l.0[ix]);
            let here = focused == Some(ix) && keyboard;
            let stop = step_stops[ix].clone();
            let key_stop = stop.clone();
            let key_toggle = toggle.clone();
            let narrow = card_w < 170.;
            let toggle = toggle.clone();
            let hover = hover.clone();
            let (status_icon, status_color) = match step.status {
                StepStatus::Queued => (CatalogIcon::CircleDash, quiet),
                StepStatus::Running => (CatalogIcon::InProgress, color),
                StepStatus::Done => (CatalogIcon::CheckmarkFilled, theme.green),
                StepStatus::Failed => (CatalogIcon::ErrorFilled, theme.red),
            };
            let mark = {
                let bits = mark_bits(step.agent.as_deref().unwrap_or(step.id.as_ref()));
                v_flex()
                    .flex_none()
                    .size(px(14.))
                    .justify_center()
                    .gap(px(1.))
                    .children(bits.chunks(3).map(|row| {
                        h_flex()
                            .justify_center()
                            .gap(px(1.))
                            .children(row.iter().map(|on| {
                                div()
                                    .flex_none()
                                    .size(px(3.))
                                    .rounded(corner::hair(cx))
                                    .bg(if *on { color } else { color.opacity(0.18) })
                            }))
                    }))
            };
            let mark: AnyElement = if running {
                mark.with_animation(
                    part(format!("twinkle-{ix}")),
                    Animation::new(Duration::from_millis(1_400)).repeat(),
                    |this, t| this.opacity(0.55 + 0.45 * (t * std::f32::consts::TAU).cos().abs()),
                )
                .into_any_element()
            } else {
                mark.into_any_element()
            };
            let bar = running.then(|| {
                let track = div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(3.))
                    .bg(color.opacity(0.15));
                match step.progress {
                    Some(progress) => track
                        .child(
                            div()
                                .h_full()
                                .w(isonomic_ui::relative(progress))
                                .bg(color)
                                .rounded_r(corner::xs(cx)),
                        )
                        .into_any_element(),
                    None => track
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .w(isonomic_ui::relative(0.3))
                                .bg(color)
                                .rounded(corner::xs(cx))
                                .with_animation(
                                    part(format!("sweep-{ix}")),
                                    Animation::new(Duration::from_millis(1_600)).repeat(),
                                    |this, t| this.left(isonomic_ui::relative(-0.3 + t * 1.3)),
                                ),
                        )
                        .into_any_element(),
                }
            });
            let summary = match step.status {
                StepStatus::Queued => step.summary.clone().unwrap_or_else(|| "Waiting".into()),
                _ => step.summary.clone().unwrap_or_default(),
            };
            div()
                .id(part(format!("step-{ix}")))
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(card_w))
                .h(px(CARD_H))
                .overflow_hidden()
                .v_flex()
                .justify_center()
                .gap_0p5()
                .px_3()
                .rounded(corner::xl(cx))
                .bg(if running {
                    color.opacity(0.08)
                } else {
                    theme.background
                })
                .border_1()
                .border_color(match (here, step.status) {
                    (true, _) => blue,
                    (_, StepStatus::Failed) => theme.red.opacity(0.7),
                    (_, StepStatus::Running) => color.opacity(0.45),
                    _ => line,
                })
                .when(here, |this| this.border_2())
                .opacity(if dim { 0.35 } else { 1. })
                .cursor_pointer()
                .hover(|this| this.border_color(ink.opacity(0.3)))
                .active(|this| this.bg(ink.opacity(0.06)))
                .track_focus(&stop)
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if key_stop.is_focused(window)
                        && matches!(event.keystroke.key.as_str(), "enter" | "space")
                    {
                        key_toggle(Target::Step(ix), window, cx);
                        cx.stop_propagation();
                    }
                })
                .role(Role::Button)
                .aria_label(describe_step(ix))
                .aria_expanded(open == Some(Target::Step(ix)))
                .on_hover(move |inside, _, cx| hover(Target::Step(ix), *inside, cx))
                .on_click(move |_, window, cx| toggle(Target::Step(ix), window, cx))
                .child(
                    h_flex()
                        .gap_1p5()
                        .child(mark)
                        .child(
                            div()
                                .flex_none()
                                .text_label()
                                .text_color(ink)
                                .child(step.label.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_caption()
                                .text_color(quiet)
                                .when(!narrow, |this| this.children(step.model.clone())),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_color(status_color)
                                .child(Icon::new(status_icon).size(px(14.))),
                        ),
                )
                .child(
                    div()
                        .truncate()
                        .text_caption()
                        .text_color(if summary.is_empty() { quiet } else { ink })
                        .child(summary),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            div().flex_none().text_caption().text_color(quiet).child(
                                step.tokens
                                    .filter(|t| t.is_finite())
                                    .map(|t| format!("{} tokens", format_tokens(t)))
                                    .unwrap_or_default(),
                            ),
                        )
                        .child(div().flex_1())
                        .when(runs[ix] > 1, |this| {
                            this.child(
                                div()
                                    .flex_none()
                                    .text_eyebrow()
                                    .text_color(quiet)
                                    .child(format!("×{}", runs[ix])),
                            )
                        })
                        .when(!narrow, |this| {
                            this.child(h_flex().flex_none().children(
                                step.tools.iter().take(3).enumerate().map(|(n, tool)| {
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
                                }),
                            ))
                        }),
                )
                .children(bar)
                .into_any_element()
        };
        let cards: Vec<AnyElement> = (0..count).map(card).collect();

        let counts: Vec<AnyElement> = arcs
            .iter()
            .enumerate()
            .map(|(n, arc)| {
                let [.., apex] = geometry.arcs[n];
                let dim = lit.as_ref().is_some_and(|l| !l.1[n]);
                let toggle = toggle.clone();
                let hover = hover.clone();
                let fired = arc.count > 0;
                let stop = loop_stops[n].clone();
                let ring = stop.is_focused(window) && keyboard;
                let key_stop = stop.clone();
                let key_toggle = toggle.clone();
                let words = match &self.loops[cleaned[n].1].label {
                    Some(label) => format!("{label} {}×", arc.count),
                    None => format!("{}×", arc.count),
                };
                let pill = div()
                    .id(part(format!("count-{n}")))
                    .track_focus(&stop)
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if key_stop.is_focused(window)
                            && matches!(event.keystroke.key.as_str(), "enter" | "space")
                        {
                            key_toggle(Target::Loop(n), window, cx);
                            cx.stop_propagation();
                        }
                    })
                    .min_w(px(28.))
                    .h(px(20.))
                    .px_1p5()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full_style(cx)
                    .bg(theme.background)
                    .border_1()
                    .border_color(if open == Some(Target::Loop(n)) || ring {
                        blue
                    } else {
                        line
                    })
                    .when(ring, |this| this.border_2())
                    .text_badge()
                    .text_color(if fired { ink } else { quiet })
                    .opacity(if dim { 0.35 } else { 1. })
                    .cursor_pointer()
                    .hover(|this| this.border_color(ink.opacity(0.3)))
                    .active(|this| this.bg(ink.opacity(0.06)))
                    .role(Role::Button)
                    .aria_label(describe_loop(n))
                    .aria_expanded(open == Some(Target::Loop(n)))
                    .on_hover(move |inside, _, cx| hover(Target::Loop(n), *inside, cx))
                    .on_click(move |_, window, cx| toggle(Target::Loop(n), window, cx))
                    .child(words);
                // A row as wide as any label, so the pill centres on the arc.
                div()
                    .absolute()
                    .left(px(apex.0 - 120.))
                    .top(px(apex.1 - 10.))
                    .w(px(240.))
                    .flex()
                    .justify_center()
                    .child(pill)
                    .into_any_element()
            })
            .collect();

        let diagram = {
            let select = select.clone();
            let stacked = geometry.stacked;
            div()
                .id(part("row".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(format!("{}: {}", self.title, run_state(&steps)))
                .when_some(focused.map(describe_step), |this, words| {
                    this.aria_description(words)
                })
                .relative()
                .w_full()
                .h(px(geometry.height))
                .rounded(corner::lg(cx))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let (back, ahead) = if stacked {
                        ("up", "down")
                    } else {
                        ("left", "right")
                    };
                    let at = step_stops.iter().position(|stop| stop.is_focused(window));
                    let next = match (key, at) {
                        _ if count == 0 => None,
                        (_, None) if key != "escape" => return,
                        ("home", _) => Some(0),
                        ("end", _) => Some(count - 1),
                        (k, None) if k == back || k == ahead => Some(0),
                        (k, Some(ix)) if k == back => ix.checked_sub(1),
                        (k, Some(ix)) if k == ahead => (ix + 1 < count).then_some(ix + 1),
                        _ => None,
                    };
                    match (key, next, at) {
                        (_, Some(next), _) => {
                            step_stops[next].focus(window, cx);
                            ui.update(cx, |ui, cx| {
                                ui.focused = Some(next);
                                cx.notify();
                            });
                        }
                        ("escape", _, _) => {
                            ui.update(cx, |ui, cx| {
                                ui.open = None;
                                cx.notify();
                            });
                            select(None, window, cx);
                        }
                        _ => return,
                    }
                    cx.stop_propagation();
                })
                .child(measure)
                .child(lines)
                .children(cards)
                .children(counts)
        };

        // Artifacts sit in the steps' own columns when the steps run in a row.
        let (tile_w, tile_gap) = match geometry.cards.as_slice() {
            [first, second, ..] if !geometry.stacked => (first.2, second.0 - first.0 - first.2),
            [first] if !geometry.stacked => (first.2.min(TILE * 1.4), 16.),
            _ => (TILE, 8.),
        };
        let tile_left = geometry
            .cards
            .first()
            .filter(|_| !geometry.stacked)
            .map_or(0., |card| card.0);
        let artifact_count = self.artifacts.len();
        let artifacts = (!self.artifacts.is_empty()).then(|| {
            div()
                .flex()
                .flex_wrap()
                .pl(px(tile_left))
                .gap(px(tile_gap))
                .children(self.artifacts.iter().enumerate().map(|(n, made)| {
                    let dim = lit.as_ref().is_some_and(|l| !l.2[n]);
                    let toggle = toggle.clone();
                    let hover = hover.clone();
                    let (icon, kind) = match made.kind {
                        ArtifactKind::Screenshot => (CatalogIcon::Image, "Screenshot"),
                        ArtifactKind::Log => (CatalogIcon::Terminal, "Log"),
                    };
                    let tone = made.status.map(|s| match s {
                        ArtifactStatus::Pass => (theme.green, "passed"),
                        ArtifactStatus::Fail => (theme.red, "failed"),
                    });
                    let by = made_by[n].map(|ix| steps[ix].label.clone());
                    let stop = made_stops[n].clone();
                    let ring = stop.is_focused(window) && keyboard;
                    let key_stop = stop.clone();
                    let key_toggle = toggle.clone();
                    let meta = [
                        Some(match made.status {
                            Some(ArtifactStatus::Pass) => "Passed",
                            Some(ArtifactStatus::Fail) => "Failed",
                            None => "Pending",
                        }),
                        by.as_deref(),
                    ]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ");
                    v_flex()
                        .id(part(format!("artifact-{n}")))
                        .w(px(tile_w))
                        .track_focus(&stop)
                        .on_key_down(move |event: &KeyDownEvent, window, cx| {
                            if key_stop.is_focused(window)
                                && matches!(event.keystroke.key.as_str(), "enter" | "space")
                            {
                                key_toggle(Target::Artifact(n), window, cx);
                                cx.stop_propagation();
                            }
                        })
                        .gap_1()
                        .p_1()
                        .rounded(corner::container(cx))
                        .border_1()
                        .border_color(if open == Some(Target::Artifact(n)) || ring {
                            blue
                        } else {
                            theme.transparent
                        })
                        .when(ring, |this| this.border_2())
                        .opacity(if dim { 0.35 } else { 1. })
                        .cursor_pointer()
                        .hover(|this| this.border_color(ink.opacity(0.3)))
                        .active(|this| this.bg(ink.opacity(0.06)))
                        .role(Role::Button)
                        .aria_label(format!(
                            "{kind}, {}{}{}",
                            made.title,
                            by.as_ref()
                                .map(|b| format!(", from {b}"))
                                .unwrap_or_default(),
                            tone.map(|(_, w)| format!(", {w}")).unwrap_or_default()
                        ))
                        .aria_expanded(open == Some(Target::Artifact(n)))
                        .on_hover(move |inside, _, cx| hover(Target::Artifact(n), *inside, cx))
                        .on_click(move |_, window, cx| toggle(Target::Artifact(n), window, cx))
                        .child(
                            inset(cx)
                                .relative()
                                .h(px(84.))
                                .overflow_hidden()
                                .rounded(corner::md(cx))
                                .map(|this| match made.kind {
                                    ArtifactKind::Log => {
                                        this.p_1().children(made.lines.iter().take(5).map(|l| {
                                            div()
                                                .truncate()
                                                .font_family(theme.mono_font_family.clone())
                                                .text_size(px(8.))
                                                .line_height(px(11.))
                                                .text_color(quiet)
                                                .child(l.clone())
                                        }))
                                    }
                                    ArtifactKind::Screenshot => this
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_color(quiet)
                                        .child(Icon::new(icon).size(px(18.))),
                                })
                                .when_some(tone, |this, (color, _)| {
                                    this.child(
                                        div()
                                            .absolute()
                                            .top(px(4.))
                                            .right(px(4.))
                                            .size(px(7.))
                                            .rounded_full_style(cx)
                                            .bg(color),
                                    )
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .child(div().text_color(quiet).child(Icon::new(icon).size(px(12.))))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_caption()
                                        .text_color(ink)
                                        .child(made.title.clone()),
                                ),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_caption()
                                .text_color(quiet)
                                .child(meta),
                        )
                }))
        });
        let artifacts = artifacts.map(|tiles| {
            v_flex()
                .gap_3()
                .pt_4()
                .border_t_1()
                .border_color(line)
                .child(
                    h_flex()
                        .gap_1p5()
                        .pl(px(tile_left))
                        .child(div().text_label().text_color(ink).child("Artifacts"))
                        .child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(artifact_count.to_string()),
                        ),
                )
                .child(tiles)
        });

        // The open card's details, under everything.
        let details = open.map(|target| {
            let body = v_flex()
                .gap_1()
                .p_3()
                .rounded(corner::xl(cx))
                .bg(ink.opacity(0.04));
            match target {
                Target::Step(ix) => {
                    let step = &steps[ix];
                    let facts: Vec<String> = [
                        step.model.as_ref().map(|m| m.to_string()),
                        step.time.filter(|t| t.is_finite()).map(|t| format(t)),
                        step.tokens
                            .filter(|t| t.is_finite())
                            .map(|t| format!("{} tokens", format_tokens(t))),
                        (runs[ix] > 1).then(|| format!("ran {} times", runs[ix])),
                    ]
                    .into_iter()
                    .flatten()
                    .collect();
                    body.child(div().text_label().text_color(ink).child(format!(
                        "{} · {}",
                        step.label,
                        step.status.word()
                    )))
                    .child(
                        div()
                            .text_caption()
                            .text_color(quiet)
                            .child(facts.join(" · ")),
                    )
                    .when_some(step.summary.clone(), |this, s| {
                        this.child(div().text_body().text_color(ink).child(s))
                    })
                    .when(!step.tools.is_empty(), |this| {
                        this.child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(format!("Tools: {}", step.tools.join(", "))),
                        )
                    })
                }
                Target::Loop(n) => {
                    let back = &self.loops[cleaned[n].1];
                    body.child(div().text_label().text_color(ink).child(describe_loop(n)))
                        .children(back.reasons.iter().map(|reason| {
                            div()
                                .text_body()
                                .text_color(ink)
                                .child(format!("· {reason}"))
                        }))
                }
                Target::Artifact(n) => {
                    let made = &self.artifacts[n];
                    body.child(div().text_label().text_color(ink).child(made.title.clone()))
                        .when_some(made.meta.clone(), |this, meta| {
                            this.child(div().text_caption().text_color(quiet).child(meta))
                        })
                        .when(!made.lines.is_empty(), |this| {
                            this.child(inset(cx).p_2().children(made.lines.iter().map(|l| {
                                div()
                                    .font_family(theme.mono_font_family.clone())
                                    .text_caption()
                                    .text_color(ink)
                                    .child(l.clone())
                            })))
                        })
                }
            }
        });

        let head = h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .text_title()
                    .font_medium()
                    .text_color(ink)
                    .child(self.title.clone()),
            )
            .when_some(self.subtitle.clone(), |this, subtitle| {
                this.child(
                    Icon::new(CatalogIcon::Branch)
                        .size(px(14.))
                        .text_color(quiet),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_body()
                        .text_color(quiet)
                        .child(subtitle),
                )
            });
        let state = run_state(&steps);
        let state_color = if state.starts_with("Failed") {
            theme.red
        } else if state.starts_with("Running") {
            blue
        } else if state == "Done" {
            theme.green
        } else {
            quiet
        };
        let total_tokens: f64 = steps
            .iter()
            .filter_map(|step| step.tokens.filter(|t| t.is_finite()))
            .sum();
        let total_time: f64 = steps
            .iter()
            .filter_map(|step| step.time.filter(|t| t.is_finite()))
            .sum();
        let aside = h_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_3()
                    .text_body()
                    .text_color(quiet)
                    .child(format!("Iteration {iteration}"))
                    .when(total_time > 0., |this| {
                        this.child((self.format_time)(total_time))
                    })
                    .when(total_tokens > 0., |this| {
                        this.child(format!("{} tokens", format_tokens(total_tokens)))
                    }),
            )
            .child(
                h_flex()
                    .id(part("state".into()))
                    .role(Role::Status)
                    .aria_label(state.clone())
                    .gap_1p5()
                    .h(px(22.))
                    .px_2()
                    .rounded(corner::md(cx))
                    .bg(state_color.opacity(0.1))
                    .text_body()
                    .font_medium()
                    .text_color(state_color)
                    .child(div().size(px(6.)).rounded_full_style(cx).bg(state_color))
                    .child(state),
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
                    .gap_4()
                    .child(diagram)
                    .children(artifacts)
                    .children(details),
            )
            .refine_style(&self.style)
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn steps() -> Vec<LoopStep> {
        ["plan", "build", "qa", "review"]
            .into_iter()
            .map(|id| LoopStep::new(id, id))
            .collect()
    }

    #[test]
    fn loops_are_cleaned_and_nested() {
        let loops = [
            LoopBack::new("qa", "build", 2),
            LoopBack::new("review", "plan", 1),
            LoopBack::new("build", "qa", 1),
            LoopBack::new("qa", "missing", 1),
            LoopBack::new("qa", "build", 5),
            LoopBack::new("review", "review", 0),
        ];
        let arcs = clean_loops(&steps(), &loops);
        let ids: Vec<&str> = arcs.iter().map(|(a, _)| a.id.as_ref()).collect();
        assert_eq!(ids, ["qa-build", "review-plan", "review-review"]);
        assert_eq!(arcs[0].0.level, 0);
        assert_eq!(arcs[2].0.level, 0);
        assert_eq!(arcs[1].0.level, 1);
        assert_eq!(arcs[0].0.count, 2);
    }

    #[test]
    fn a_row_shares_the_width_and_stacks_when_narrow() {
        let arcs: Vec<Arc> = clean_loops(&steps(), &[LoopBack::new("qa", "build", 1)])
            .into_iter()
            .map(|(a, _)| a)
            .collect();
        let row = lay_out(4, 900., &arcs);
        assert!(!row.stacked);
        assert_eq!(row.cards.len(), 4);
        let (_, _, w) = row.cards[0];
        assert!(w <= CARD_MAX && w >= CARD_MIN);
        assert!(row.cards[3].0 + w <= 900.01);
        // The arc leaves from under QA and lands under Build.
        let [start, .., end, apex] = row.arcs[0];
        assert!(start.0 > end.0);
        assert!(apex.1 > CARD_H);

        let wide = lay_out(2, 1_400., &[]);
        assert_eq!(wide.cards[0].2, CARD_MAX);

        let stack = lay_out(4, 400., &arcs);
        assert!(stack.stacked);
        assert!(stack.cards[1].1 > stack.cards[0].1);
        assert!(stack.arcs[0][4].0 > stack.cards[0].2);
    }

    #[test]
    fn words_and_marks() {
        assert_eq!(format_time(12_000.), "12s");
        assert_eq!(format_time(125_000.), "2m 05s");
        assert_eq!(format_time(3_840_000.), "1h 04m");
        assert_eq!(format_tokens(4_800.), "4.8K");
        assert_eq!(format_tokens(48_000.), "48K");
        assert_eq!(format_tokens(1_200_000.), "1.2M");

        let mut run = steps();
        assert_eq!(run_state(&run), "Waiting");
        run[1] = run[1].clone().status(StepStatus::Running);
        assert_eq!(run_state(&run), "Running · build");
        let done: Vec<LoopStep> = steps()
            .into_iter()
            .map(|s| s.status(StepStatus::Done))
            .collect();
        assert_eq!(run_state(&done), "Done");

        let mark = mark_bits("planner");
        assert_eq!(mark, mark_bits("planner"));
        assert!(mark.iter().any(|b| *b));
        for row in 0..3 {
            assert_eq!(mark[row * 3], mark[row * 3 + 2]);
        }
    }
}
