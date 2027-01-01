// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Petri net: agents working in parallel and waiting on each other. Tokens
//! sit in places, a step fires only when every one of its inputs holds a
//! token, and a person's step waits for approval.

use std::time::{Duration, Instant};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, Bounds, Context, ElementId, EventEmitter, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder, Pixels,
    Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Task, Window, canvas,
    div, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _, px,
};

use crate::common::{paint_share_ring, panel, pixel_mark, wire_light, wire_stroke};

/// Grid spacing, and the size of places and step cards. A column is wider
/// than half a card and half a place's label, so a label never runs under
/// the card beside it.
const COL_W: f32 = 124.;
const ROW_H: f32 = 102.;
const PLACE_R: f32 = 11.;
const CARD_W: f32 = 148.;
const CARD_H: f32 = 80.;
const PAD: f32 = 8.;
/// How wide a place's label may be.
const LABEL_W: f32 = 97.;
/// Half the width a place takes with its label under it.
const PLACE_HALF: f32 = LABEL_W / 2.;
const LABEL_H: f32 = 16.;

/// What a place is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaceKind {
    #[default]
    Normal,
    /// The final place: shows a check once a token arrives.
    End,
}

/// A place that holds tokens.
#[derive(Clone, Debug)]
pub struct PetriPlace {
    id: SharedString,
    label: SharedString,
    col: f32,
    row: f32,
    tokens: u32,
    kind: PlaceKind,
}

impl PetriPlace {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        col: f32,
        row: f32,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            col,
            row,
            tokens: 0,
            kind: PlaceKind::Normal,
        }
    }

    /// The tokens it starts with.
    pub fn tokens(mut self, tokens: u32) -> Self {
        self.tokens = tokens;
        self
    }

    pub fn kind(mut self, kind: PlaceKind) -> Self {
        self.kind = kind;
        self
    }
}

/// Who does a step.
#[derive(Clone, Debug, PartialEq)]
pub enum Doer {
    /// An agent, drawn as its pixel mark on a tile of its colour.
    Agent {
        name: SharedString,
        color: Option<Hsla>,
    },
    /// A person: the step waits for their approval.
    Person { name: SharedString },
}

/// A step that takes a token from each input and gives one to each output.
#[derive(Clone, Debug)]
pub struct PetriTransition {
    id: SharedString,
    label: SharedString,
    col: f32,
    row: f32,
    inputs: Vec<SharedString>,
    outputs: Vec<SharedString>,
    doer: Option<Doer>,
}

impl PetriTransition {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        col: f32,
        row: f32,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            col,
            row,
            inputs: Vec::new(),
            outputs: Vec::new(),
            doer: None,
        }
    }

    pub fn inputs(mut self, inputs: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.inputs = inputs.into_iter().map(Into::into).collect();
        self
    }

    pub fn outputs(mut self, outputs: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.outputs = outputs.into_iter().map(Into::into).collect();
        self
    }

    /// An agent does it.
    pub fn agent(mut self, name: impl Into<SharedString>, color: Option<Hsla>) -> Self {
        self.doer = Some(Doer::Agent {
            name: name.into(),
            color,
        });
        self
    }

    /// A person does it: it waits for their approval.
    pub fn person(mut self, name: impl Into<SharedString>) -> Self {
        self.doer = Some(Doer::Person { name: name.into() });
        self
    }
}

/// A step's inputs and outputs as place indices.
#[derive(Clone, Debug, PartialEq)]
pub struct Arcs {
    pub inputs: Vec<usize>,
    pub outputs: Vec<usize>,
}

/// Resolve each step's arcs, leaving out places that don't exist.
pub fn arcs(places: &[PetriPlace], transitions: &[PetriTransition]) -> Vec<Arcs> {
    let find = |ids: &[SharedString]| -> Vec<usize> {
        let mut out = Vec::new();
        for id in ids {
            if let Some(ix) = places.iter().position(|p| &p.id == id)
                && !out.contains(&ix)
            {
                out.push(ix);
            }
        }
        out
    };
    transitions
        .iter()
        .map(|t| Arcs {
            inputs: find(&t.inputs),
            outputs: find(&t.outputs),
        })
        .collect()
}

/// A step can fire when every input holds a token.
pub fn enabled(marking: &[u32], arcs: &Arcs) -> bool {
    arcs.inputs.iter().all(|ix| marking[*ix] > 0)
}

/// How many of a step's inputs hold a token.
pub fn ready(marking: &[u32], arcs: &Arcs) -> usize {
    arcs.inputs.iter().filter(|ix| marking[**ix] > 0).count()
}

/// Several steps can fire together when there are tokens for all of them.
pub fn all_enabled(marking: &[u32], arcs: &[Arcs], group: &[usize]) -> bool {
    let mut left = marking.to_vec();
    for t in group {
        for ix in &arcs[*t].inputs {
            if left[*ix] == 0 {
                return false;
            }
            left[*ix] -= 1;
        }
    }
    true
}

/// Where a step is in its firing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// A person's step, deciding.
    Deciding,
    /// Its tokens travel along its input arcs.
    Taking,
    /// Its agent works.
    Working,
    /// Its tokens travel on along its output arcs.
    Giving,
}

/// What a step is doing, in words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    CanFire,
    WaitingForInputs,
    WaitingForApproval,
    Working,
    Fired,
}

impl StepState {
    /// The short form in the card's foot.
    pub fn short(self) -> &'static str {
        match self {
            StepState::CanFire => "Can fire",
            StepState::WaitingForInputs => "Needs inputs",
            StepState::WaitingForApproval => "Approval",
            StepState::Working => "Working",
            StepState::Fired => "Fired",
        }
    }

    pub fn words(self) -> &'static str {
        match self {
            StepState::CanFire => "Can fire",
            StepState::WaitingForInputs => "Waiting for inputs",
            StepState::WaitingForApproval => "Waiting for approval",
            StepState::Working => "Working",
            StepState::Fired => "Fired",
        }
    }
}

/// One of the steps to fire by itself.
#[derive(Clone, Debug)]
pub enum RunStep {
    One(SharedString),
    Together(Vec<SharedString>),
}

impl From<&str> for RunStep {
    fn from(id: &str) -> Self {
        RunStep::One(SharedString::from(id.to_string()))
    }
}

impl<const N: usize> From<[&str; N]> for RunStep {
    fn from(ids: [&str; N]) -> Self {
        RunStep::Together(
            ids.iter()
                .map(|id| SharedString::from(id.to_string()))
                .collect(),
        )
    }
}

/// Emitted whenever a step fires.
#[derive(Clone, Debug)]
pub struct Fired(pub SharedString);

/// A Petri net of agents and people.
pub struct PetriNet {
    id: ElementId,
    name: SharedString,
    places: Vec<PetriPlace>,
    transitions: Vec<PetriTransition>,
    arcs: Vec<Arcs>,
    run: Vec<Vec<usize>>,
    looping: bool,
    pace: Duration,

    marking: Vec<u32>,
    fired: Vec<u32>,
    cursor: usize,
    /// The steps firing now, how far they are and since when.
    active: Vec<usize>,
    phase: Option<Phase>,
    since: Instant,
    /// Steps fired from a card rather than the run.
    by_hand: bool,
    paused: bool,
    open: Option<usize>,
    said: SharedString,
    /// Counts phase changes, to restart the lights.
    beat: usize,
    _timer: Task<()>,
}

impl EventEmitter<Fired> for PetriNet {}

impl PetriNet {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        places: Vec<PetriPlace>,
        transitions: Vec<PetriTransition>,
        cx: &mut Context<Self>,
    ) -> Self {
        let arcs = arcs(&places, &transitions);
        let marking = places.iter().map(|p| p.tokens).collect();
        let fired = vec![0; transitions.len()];
        let timer = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                if this.update(cx, |this, cx| this.tick(cx)).is_err() {
                    break;
                }
            }
        });
        Self {
            id: id.into(),
            name: name.into(),
            places,
            transitions,
            arcs,
            run: Vec::new(),
            looping: true,
            pace: Duration::from_millis(650),
            marking,
            fired,
            cursor: 0,
            active: Vec::new(),
            phase: None,
            since: Instant::now(),
            by_hand: false,
            paused: false,
            open: None,
            said: SharedString::default(),
            beat: 0,
            _timer: timer,
        }
    }

    /// Steps to fire by themselves, in order; a group fires together. Steps
    /// that don't exist are left out.
    pub fn run(mut self, steps: impl IntoIterator<Item = impl Into<RunStep>>) -> Self {
        let find = |id: &SharedString| self.transitions.iter().position(|t| &t.id == id);
        self.run = steps
            .into_iter()
            .map(|s| match s.into() {
                RunStep::One(id) => find(&id).into_iter().collect::<Vec<_>>(),
                RunStep::Together(ids) => ids.iter().filter_map(find).collect(),
            })
            .filter(|g: &Vec<usize>| !g.is_empty())
            .collect();
        self
    }

    /// Start the run over when it's done. On by default.
    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    /// How long a step takes its tokens and gives them on; the agent works
    /// twice as long.
    pub fn pace(mut self, pace: Duration) -> Self {
        self.pace = pace;
        self
    }

    /// Put every token back where it started.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.marking = self.places.iter().map(|p| p.tokens).collect();
        self.fired = vec![0; self.transitions.len()];
        self.cursor = 0;
        self.active.clear();
        self.phase = None;
        self.by_hand = false;
        self.since = Instant::now();
        self.say("Reset".into());
        cx.notify();
    }

    pub fn set_paused(&mut self, paused: bool, cx: &mut Context<Self>) {
        self.paused = paused;
        self.since = Instant::now();
        cx.notify();
    }

    /// Fire a step now, if it can.
    pub fn fire(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.phase.is_some() || ix >= self.arcs.len() || !enabled(&self.marking, &self.arcs[ix])
        {
            return;
        }
        self.by_hand = true;
        self.begin(vec![ix], cx);
    }

    /// Approve a person's step that is deciding.
    pub fn approve(&mut self, cx: &mut Context<Self>) {
        if self.phase == Some(Phase::Deciding) {
            self.take(cx);
        }
    }

    fn say(&mut self, words: String) {
        self.said = words.into();
    }

    fn label(&self, group: &[usize]) -> String {
        group
            .iter()
            .map(|t| self.transitions[*t].label.to_string())
            .collect::<Vec<_>>()
            .join(" and ")
    }

    fn begin(&mut self, group: Vec<usize>, cx: &mut Context<Self>) {
        let person = group.iter().find_map(|t| match &self.transitions[*t].doer {
            Some(Doer::Person { name }) => Some(name.clone()),
            _ => None,
        });
        self.active = group;
        match person {
            Some(name) => {
                self.phase = Some(Phase::Deciding);
                self.since = Instant::now();
                self.beat += 1;
                let step = self.label(&self.active);
                self.say(format!("Waiting for {name} to approve {step}"));
                cx.notify();
            }
            None => self.take(cx),
        }
    }

    fn take(&mut self, cx: &mut Context<Self>) {
        for t in &self.active {
            for ix in &self.arcs[*t].inputs {
                self.marking[*ix] = self.marking[*ix].saturating_sub(1);
            }
        }
        self.phase = Some(Phase::Taking);
        self.since = Instant::now();
        self.beat += 1;
        let step = self.label(&self.active);
        self.say(format!("{step} working"));
        cx.notify();
    }

    fn give(&mut self, cx: &mut Context<Self>) {
        for t in self.active.clone() {
            for ix in &self.arcs[t].outputs {
                self.marking[*ix] += 1;
            }
            self.fired[t] += 1;
            cx.emit(Fired(self.transitions[t].id.clone()));
        }
        let step = self.label(&self.active);
        self.say(format!("{step} fired"));
        self.active.clear();
        self.phase = None;
        if !self.by_hand {
            self.cursor += 1;
        }
        self.by_hand = false;
        self.since = Instant::now();
        self.beat += 1;
        cx.notify();
    }

    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.paused {
            return;
        }
        let elapsed = self.since.elapsed();
        match self.phase {
            Some(Phase::Deciding) if elapsed >= self.pace * 4 && !self.run.is_empty() => {
                self.take(cx)
            }
            Some(Phase::Taking) if elapsed >= self.pace => {
                self.phase = Some(Phase::Working);
                self.since = Instant::now();
                self.beat += 1;
                cx.notify();
            }
            Some(Phase::Working) if elapsed >= self.pace * 2 => {
                self.phase = Some(Phase::Giving);
                self.since = Instant::now();
                self.beat += 1;
                cx.notify();
            }
            Some(Phase::Giving) if elapsed >= self.pace => self.give(cx),
            Some(_) => {}
            None if self.run.is_empty() => {}
            None if self.cursor >= self.run.len() => {
                if self.looping && elapsed >= self.pace * 3 {
                    self.reset(cx);
                }
            }
            None if elapsed >= self.pace / 2 => {
                let group = self.run[self.cursor].clone();
                if all_enabled(&self.marking, &self.arcs, &group) {
                    self.begin(group, cx);
                }
            }
            None => {}
        }
    }

    fn state(&self, ix: usize) -> StepState {
        if self.active.contains(&ix) {
            return match self.phase {
                Some(Phase::Deciding) => StepState::WaitingForApproval,
                _ => StepState::Working,
            };
        }
        if enabled(&self.marking, &self.arcs[ix]) {
            StepState::CanFire
        } else if self.fired[ix] > 0 {
            StepState::Fired
        } else {
            StepState::WaitingForInputs
        }
    }
}

/// The points of a soft curve from one point to another, for arcs.
fn curve(a: (f32, f32), b: (f32, f32)) -> Vec<(f32, f32)> {
    let reach = ((b.0 - a.0).abs() * 0.5).max(24.);
    let dir = if b.0 >= a.0 { 1. } else { -1. };
    let c1 = (a.0 + reach * dir, a.1);
    let c2 = (b.0 - reach * dir, b.1);
    (0..=24)
        .map(|i| {
            let t = i as f32 / 24.;
            let u = 1. - t;
            (
                u * u * u * a.0 + 3. * u * u * t * c1.0 + 3. * u * t * t * c2.0 + t * t * t * b.0,
                u * u * u * a.1 + 3. * u * u * t * c1.1 + 3. * u * t * t * c2.1 + t * t * t * b.1,
            )
        })
        .collect()
}

impl Render for PetriNet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let theme = cx.theme().clone();
        let still = cx.reduce_motion();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let card_bg = theme.background;
        let amber = theme.yellow;
        let blue = theme.blue;
        let palette = [
            theme.cyan,
            theme.magenta,
            theme.green,
            theme.blue,
            theme.red,
        ];

        // The net's reach across: places need room for their labels, steps
        // for their cards.
        let lo = self
            .places
            .iter()
            .map(|p| p.col * COL_W - PLACE_HALF)
            .chain(self.transitions.iter().map(|t| t.col * COL_W - CARD_W / 2.))
            .fold(f32::MAX, f32::min);
        let hi = self
            .places
            .iter()
            .map(|p| p.col * COL_W + PLACE_HALF)
            .chain(self.transitions.iter().map(|t| t.col * COL_W + CARD_W / 2.))
            .fold(f32::MIN, f32::max);
        let (lo, hi) = if lo <= hi { (lo, hi) } else { (0., 0.) };
        let max_row = self
            .places
            .iter()
            .map(|p| p.row)
            .chain(self.transitions.iter().map(|t| t.row))
            .fold(0., f32::max);
        let width = PAD * 2. + hi - lo;
        let height = PAD * 2. + max_row * ROW_H + CARD_H + LABEL_H;
        let center = |col: f32, row: f32| (PAD - lo + col * COL_W, PAD + CARD_H / 2. + row * ROW_H);
        let place_at: Vec<(f32, f32)> = self.places.iter().map(|p| center(p.col, p.row)).collect();
        let step_at: Vec<(f32, f32)> = self
            .transitions
            .iter()
            .map(|t| center(t.col, t.row))
            .collect();

        let mut agent_n = 0;
        let tints: Vec<Hsla> = self
            .transitions
            .iter()
            .map(|t| match &t.doer {
                Some(Doer::Agent { color: Some(c), .. }) => *c,
                Some(Doer::Agent { .. }) => {
                    agent_n += 1;
                    palette[(agent_n - 1) % palette.len()]
                }
                Some(Doer::Person { .. }) => amber,
                None => quiet,
            })
            .collect();

        // Every arc as its points, with the step it belongs to and whether
        // it leads in or out.
        let mut arc_paths: Vec<(usize, bool, Vec<(f32, f32)>)> = Vec::new();
        for (t, arcs) in self.arcs.iter().enumerate() {
            let (sx, sy) = step_at[t];
            for p in &arcs.inputs {
                let (px_, py) = place_at[*p];
                let forward = sx >= px_;
                let a = (px_ + if forward { PLACE_R } else { -PLACE_R }, py);
                let b = (sx + if forward { -CARD_W / 2. } else { CARD_W / 2. }, sy);
                arc_paths.push((t, true, curve(a, b)));
            }
            for p in &arcs.outputs {
                let (px_, py) = place_at[*p];
                let forward = px_ >= sx;
                let a = (sx + if forward { CARD_W / 2. } else { -CARD_W / 2. }, sy);
                let b = (px_ + if forward { -PLACE_R - 2. } else { PLACE_R + 2. }, py);
                arc_paths.push((t, false, curve(a, b)));
            }
        }

        let lines = {
            let paths = arc_paths.clone();
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, _, window, _| {
                    let (ox, oy) = (bounds.left().to_f64() as f32, bounds.top().to_f64() as f32);
                    for (_, _, points) in &paths {
                        let moved: Vec<(f32, f32)> =
                            points.iter().map(|(x, y)| (x + ox, y + oy)).collect();
                        wire_stroke(&moved, 1., ink.opacity(0.16), window);
                        let n = moved.len();
                        if n >= 2 {
                            let (end, before) = (moved[n - 1], moved[n - 3.min(n)]);
                            let (dx, dy) = (end.0 - before.0, end.1 - before.1);
                            let len = (dx * dx + dy * dy).sqrt().max(0.01);
                            let (ux, uy) = (dx / len, dy / len);
                            let mut head = PathBuilder::fill();
                            head.move_to(point(px(end.0), px(end.1)));
                            head.line_to(point(
                                px(end.0 - ux * 6. + uy * 3.5),
                                px(end.1 - uy * 6. - ux * 3.5),
                            ));
                            head.line_to(point(
                                px(end.0 - ux * 6. - uy * 3.5),
                                px(end.1 - uy * 6. + ux * 3.5),
                            ));
                            head.close();
                            if let Ok(path) = head.build() {
                                window.paint_path(path, ink.opacity(0.22));
                            }
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
        };

        // Lights along the arcs of the steps firing now: in while they take
        // and work, out while they give.
        let lights: Vec<AnyElement> = match self.phase {
            Some(phase) if !still && phase != Phase::Deciding => arc_paths
                .iter()
                .enumerate()
                .filter(|(_, (t, incoming, _))| {
                    self.active.contains(t) && (*incoming == (phase != Phase::Giving))
                })
                .map(|(n, (t, _, points))| {
                    let points = points.clone();
                    let color = tints[*t];
                    let run = match phase {
                        Phase::Working => self.pace * 2,
                        _ => self.pace,
                    };
                    let looped = phase == Phase::Working;
                    let anim = Animation::new(run);
                    let anim = if looped { anim.repeat() } else { anim };
                    div()
                        .absolute()
                        .inset_0()
                        .with_animation(
                            part(format!("light-{n}-{}", self.beat)),
                            anim,
                            move |this, t| {
                                let points = points.clone();
                                this.child(
                                    canvas(
                                        |_, _, _| {},
                                        move |bounds, _, window, _| {
                                            let (ox, oy) = (
                                                bounds.left().to_f64() as f32,
                                                bounds.top().to_f64() as f32,
                                            );
                                            let moved: Vec<(f32, f32)> = points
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
                        )
                        .into_any_element()
                })
                .collect(),
            _ => Vec::new(),
        };

        let places: Vec<AnyElement> = self
            .places
            .iter()
            .enumerate()
            .map(|(ix, place)| {
                let (x, y) = place_at[ix];
                let n = self.marking[ix];
                let end = place.kind == PlaceKind::End;
                let words = format!(
                    "{}, {} {}",
                    place.label,
                    n,
                    if n == 1 { "token" } else { "tokens" }
                );
                let inside: AnyElement = if end && n > 0 {
                    div()
                        .text_color(theme.green)
                        .child(Icon::new(CatalogIcon::CheckmarkFilled).size(px(14.)))
                        .into_any_element()
                } else if n > 5 {
                    div()
                        .text_caption()
                        .text_color(ink)
                        .child(n.to_string())
                        .into_any_element()
                } else {
                    let dot = || div().size(px(4.)).rounded(corner::hair(cx)).bg(ink);
                    let n = n as usize;
                    v_flex()
                        .gap(px(2.))
                        .items_center()
                        .child(h_flex().gap(px(2.)).children((0..n.min(3)).map(|_| dot())))
                        .when(n > 3, |this| {
                            this.child(h_flex().gap(px(2.)).children((3..n).map(|_| dot())))
                        })
                        .into_any_element()
                };
                let pop = n > 0 && !still;
                let circle = div()
                    .id(part(format!("place-{ix}")))
                    .absolute()
                    .left(px(x - PLACE_R))
                    .top(px(y - PLACE_R))
                    .size(px(PLACE_R * 2.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full_style(cx)
                    .bg(card_bg)
                    .border(px(if end { 2. } else { 1. }))
                    .border_color(if end && n > 0 {
                        theme.green
                    } else {
                        ink.opacity(0.13)
                    })
                    .role(Role::Image)
                    .aria_label(words)
                    .child(inside);
                let circle = if pop {
                    circle
                        .with_animation(
                            part(format!("pop-{ix}-{n}")),
                            Animation::new(Duration::from_millis(260)),
                            move |this, t| {
                                let grow = 1. + 0.12 * (t * std::f32::consts::PI).sin();
                                let r = PLACE_R * grow;
                                this.left(px(x - r)).top(px(y - r)).size(px(r * 2.))
                            },
                        )
                        .into_any_element()
                } else {
                    circle.into_any_element()
                };
                div()
                    .child(circle)
                    .child(
                        div()
                            .absolute()
                            .left(px(x - PLACE_HALF))
                            .w(px(LABEL_W))
                            .top(px(y + PLACE_R + 4.))
                            .text_center()
                            .truncate()
                            .text_caption()
                            .text_color(quiet)
                            .child(place.label.clone()),
                    )
                    .into_any_element()
            })
            .collect();

        let steps: Vec<AnyElement> = self
            .transitions
            .iter()
            .enumerate()
            .map(|(ix, step)| {
                let (x, y) = step_at[ix];
                let state = self.state(ix);
                let arcs = &self.arcs[ix];
                let have = ready(&self.marking, arcs);
                let need = arcs.inputs.len();
                let tint = tints[ix];
                let is_open = self.open == Some(ix);
                let who = match &step.doer {
                    Some(Doer::Agent { name, .. }) | Some(Doer::Person { name }) => {
                        Some(name.clone())
                    }
                    None => None,
                };
                let words = format!(
                    "{}{}, {}",
                    step.label,
                    who.as_ref().map(|w| format!(", {w}")).unwrap_or_default(),
                    state.words()
                );
                let busy = state == StepState::Working;
                let deciding = state == StepState::WaitingForApproval;
                let tile: AnyElement = match &step.doer {
                    Some(Doer::Agent { name, .. }) => div()
                        .flex_none()
                        .size(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(corner::sm(cx))
                        .bg(tint.opacity(0.16))
                        .child(pixel_mark(
                            part(format!("mark-{ix}")),
                            name,
                            tint,
                            busy,
                            still,
                            2.,
                        ))
                        .into_any_element(),
                    Some(Doer::Person { name }) => {
                        let face = div()
                            .flex_none()
                            .size(px(18.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full_style(cx)
                            .bg(ink.opacity(0.08))
                            .text_eyebrow()
                            .text_color(ink)
                            .child(name.chars().next().map(String::from).unwrap_or_default());
                        if deciding && !still {
                            face.with_animation(
                                part(format!("pulse-{ix}")),
                                Animation::new(Duration::from_millis(1_600)).repeat(),
                                move |this, t| {
                                    let swell = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                                    this.bg(amber.opacity(0.1 + 0.3 * swell))
                                },
                            )
                            .into_any_element()
                        } else {
                            face.into_any_element()
                        }
                    }
                    None => div()
                        .flex_none()
                        .size(px(18.))
                        .rounded(corner::sm(cx))
                        .bg(ink.opacity(0.06))
                        .into_any_element(),
                };
                let share = if need == 0 {
                    1.
                } else {
                    have as f32 / need as f32
                };
                let ring_color = if state == StepState::CanFire {
                    blue
                } else {
                    quiet
                };
                let ring = canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| paint_share_ring(bounds, share, ring_color, window),
                )
                .size(px(12.))
                .flex_none();
                let state_color = match state {
                    StepState::CanFire => blue,
                    StepState::WaitingForApproval => amber,
                    StepState::Working => tint,
                    _ => quiet,
                };
                let open_card = cx.listener(move |this, _, _, cx| {
                    this.open = if this.open == Some(ix) {
                        None
                    } else {
                        Some(ix)
                    };
                    cx.notify();
                });
                let card = div()
                    .id(part(format!("step-{ix}")))
                    .tab_index(0)
                    .absolute()
                    .left(px(x - CARD_W / 2.))
                    .top(px(y - CARD_H / 2.))
                    .w(px(CARD_W))
                    .h(px(CARD_H))
                    .overflow_hidden()
                    .v_flex()
                    .justify_center()
                    .gap_0p5()
                    .px_2p5()
                    .rounded(corner::xl(cx))
                    .bg(card_bg)
                    .border_1()
                    .border_color(if is_open { blue } else { ink.opacity(0.08) })
                    .cursor_pointer()
                    .hover(|this| this.border_color(ink.opacity(0.25)))
                    .active(|this| this.bg(ink.opacity(0.04)))
                    .focus_visible(|this| this.border_2().border_color(blue))
                    .role(Role::Button)
                    .aria_label(words)
                    .aria_expanded(is_open)
                    .on_click(open_card)
                    // Who does it, small over the step's name, then how
                    // many inputs are in and where it stands.
                    .child(
                        h_flex().gap_1p5().child(tile).child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_caption()
                                .text_color(quiet)
                                .child(who.unwrap_or_default()),
                        ),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_body_large()
                            .font_medium()
                            .text_color(ink)
                            .child(step.label.clone()),
                    )
                    .child(
                        h_flex()
                            .gap_1p5()
                            .child(ring)
                            .child(div().flex_none().text_caption().text_color(quiet).child(
                                format!(
                                    "{have}/{need} {}",
                                    if need == 1 { "input" } else { "inputs" }
                                ),
                            ))
                            .child(div().flex_1())
                            .child(
                                div()
                                    .truncate()
                                    .text_caption()
                                    .text_color(crate::common::readable(state_color, card_bg, cx))
                                    .child(state.short()),
                            ),
                    );
                if (busy || deciding) && !still {
                    let color = if deciding { amber } else { tint };
                    let slow = if deciding { 2_600 } else { 1_500 };
                    card.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .w(px(CARD_W * 0.5))
                            .with_animation(
                                part(format!("sweep-{ix}")),
                                Animation::new(Duration::from_millis(slow)).repeat(),
                                move |this, t| {
                                    this.left(px(-CARD_W * 0.5 + t * CARD_W * 1.5)).bg(
                                        linear_gradient(
                                            90.,
                                            linear_color_stop(color.opacity(0.), 0.),
                                            linear_color_stop(color.opacity(0.16), 1.),
                                        ),
                                    )
                                },
                            ),
                    )
                    .into_any_element()
                } else {
                    card.into_any_element()
                }
            })
            .collect();

        let details = self
            .open
            .filter(|ix| *ix < self.transitions.len())
            .map(|ix| {
                let step = &self.transitions[ix];
                let arcs = &self.arcs[ix];
                let state = self.state(ix);
                let list = |ids: &[usize]| -> String {
                    ids.iter()
                        .map(|p| {
                            let n = self.marking[*p];
                            format!(
                                "{} ({})",
                                self.places[*p].label,
                                if n == 0 {
                                    "empty".to_string()
                                } else {
                                    format!("{n}")
                                }
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let fire = (state == StepState::CanFire && self.phase.is_none()).then(|| {
                    Button::new(part("fire".into()))
                        .primary()
                        .small()
                        .label("Fire")
                        .on_click(cx.listener(move |this, _, _, cx| this.fire(ix, cx)))
                });
                let approve = (state == StepState::WaitingForApproval).then(|| {
                    Button::new(part("approve".into()))
                        .primary()
                        .small()
                        .label("Approve")
                        .on_click(cx.listener(|this, _, _, cx| this.approve(cx)))
                });
                v_flex()
                    .gap_1()
                    .p_3()
                    .rounded(corner::xl(cx))
                    .bg(ink.opacity(0.04))
                    .child(div().text_label().text_color(ink).child(step.label.clone()))
                    .child(div().text_caption().text_color(quiet).child(format!(
                        "{} · fired {}×",
                        state.words(),
                        self.fired[ix]
                    )))
                    .when(!arcs.inputs.is_empty(), |this| {
                        this.child(
                            div()
                                .text_caption()
                                .text_color(ink)
                                .child(format!("Needs {}", list(&arcs.inputs))),
                        )
                    })
                    .when(!arcs.outputs.is_empty(), |this| {
                        this.child(
                            div()
                                .text_caption()
                                .text_color(ink)
                                .child(format!("Gives {}", list(&arcs.outputs))),
                        )
                    })
                    .when(fire.is_some() || approve.is_some(), |this| {
                        this.child(h_flex().gap_2().pt_1().children(fire).children(approve))
                    })
            });

        // The totals: tokens in play, then how many steps have fired, each
        // behind its icon with the number in ink.
        let tokens: u32 = self.marking.iter().sum();
        let steps_fired = self.fired.iter().filter(|n| **n > 0).count();
        let stat = |icon: CatalogIcon, value: String, label: &'static str| {
            h_flex()
                .gap_1()
                .child(Icon::new(icon).size(px(13.)))
                .child(div().font_medium().text_color(ink).child(value))
                .child(label)
        };
        let head = h_flex()
            .gap_3()
            .child(stat(
                CatalogIcon::CirclePacking,
                tokens.to_string(),
                if tokens == 1 { "token" } else { "tokens" },
            ))
            .child(stat(
                CatalogIcon::CheckmarkOutline,
                format!("{steps_fired}/{}", self.transitions.len()),
                "fired",
            ))
            .into_any_element();
        let controls = (!self.run.is_empty()).then(|| {
            h_flex()
                .gap_1()
                .child(
                    Button::new(part("pause".into()))
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(if self.paused {
                            CatalogIcon::Play
                        } else {
                            CatalogIcon::Pause
                        }))
                        .accessibility_label(if self.paused { "Play" } else { "Pause" })
                        .tooltip(if self.paused { "Play" } else { "Pause" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            let paused = !this.paused;
                            this.set_paused(paused, cx)
                        })),
                )
                .child(
                    Button::new(part("reset".into()))
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(CatalogIcon::Reset))
                        .accessibility_label("Reset")
                        .tooltip("Reset")
                        .on_click(cx.listener(|this, _, _, cx| this.reset(cx))),
                )
                .into_any_element()
        });

        let head_mark = cx.theme().blue.opacity(0.6);
        // One flat card: the name with its totals and controls, then the net.
        panel(cx)
            .id(self.id.clone())
            .w_full()
            .v_flex()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && this.open.is_some() {
                    this.open = None;
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .child(
                h_flex()
                    .gap_3()
                    .px_4()
                    .pt_3()
                    .pb_1()
                    // The net's own mark leads its name.
                    .child(pixel_mark(
                        part("head-mark".into()),
                        &self.name,
                        head_mark,
                        false,
                        true,
                        3.,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_body_large()
                            .font_medium()
                            .child(self.name.clone()),
                    )
                    .child(div().flex_none().text_body().text_color(quiet).child(head))
                    .children(controls),
            )
            .child(
                v_flex()
                    .px_4()
                    .pb_4()
                    .gap_3()
                    .child(
                        div()
                            .id(part("scroll".into()))
                            .w_full()
                            .overflow_x_scroll()
                            .child(
                                div()
                                    .relative()
                                    .mx_auto()
                                    .w(px(width))
                                    .h(px(height))
                                    .child(lines)
                                    .children(lights)
                                    .children(places)
                                    .children(steps),
                            ),
                    )
                    .children(details)
                    .child(
                        div()
                            .id(part("said".into()))
                            .role(Role::Status)
                            .aria_label(self.said.clone())
                            .h(px(1.))
                            .overflow_hidden(),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn net() -> (Vec<PetriPlace>, Vec<PetriTransition>) {
        (
            vec![
                PetriPlace::new("a", "A", 0., 0.).tokens(1),
                PetriPlace::new("b", "B", 0., 1.).tokens(1),
                PetriPlace::new("c", "C", 2., 0.5).kind(PlaceKind::End),
            ],
            vec![
                PetriTransition::new("join", "Join", 1., 0.5)
                    .inputs(["a", "b", "missing", "a"])
                    .outputs(["c"]),
                PetriTransition::new("again", "Again", 1., 1.5).inputs(["a"]),
            ],
        )
    }

    #[test]
    fn arcs_resolve_and_steps_fire_only_when_ready() {
        let (places, transitions) = net();
        let arcs = arcs(&places, &transitions);
        assert_eq!(arcs[0].inputs, vec![0, 1]);
        assert_eq!(arcs[0].outputs, vec![2]);
        assert!(enabled(&[1, 1, 0], &arcs[0]));
        assert!(!enabled(&[1, 0, 0], &arcs[0]));
        assert_eq!(ready(&[1, 0, 0], &arcs[0]), 1);
        // Both need A's one token, so they can't fire together.
        assert!(!all_enabled(&[1, 1, 0], &arcs, &[0, 1]));
        assert!(all_enabled(&[2, 1, 0], &arcs, &[0, 1]));
    }

    #[test]
    fn curves_run_from_end_to_end() {
        let c = curve((0., 0.), (100., 40.));
        assert_eq!(c.first(), Some(&(0., 0.)));
        let last = c.last().unwrap();
        assert!((last.0 - 100.).abs() < 0.01 && (last.1 - 40.).abs() < 0.01);
        assert_eq!(
            StepState::WaitingForApproval.words(),
            "Waiting for approval"
        );
    }
}
