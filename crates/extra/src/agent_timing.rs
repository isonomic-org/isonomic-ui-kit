// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent timing: a run as a timing diagram. Each participant has a signal
//! line that steps up while it thinks (low) or calls a tool (high), drops to
//! a dashed amber step while it waits, and hand-offs run straight from one
//! row to another.

use std::{cell::Cell, rc::Rc, time::Duration};

use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, PressTintExt as _, StyledExt as _, TextRole as _, h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ElementId, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::common::panel;

/// Height of a row.
const ROW: f32 = 56.;
/// Width of the names column, and the narrow one with marks only.
const GUTTER: f32 = 136.;
const GUTTER_NARROW: f32 = 34.;
/// Under this width the names become their marks.
const NARROW: f32 = 520.;
/// How high a step rises above the baseline.
const LOW: f32 = 12.;
const HIGH: f32 = 26.;
/// Height of the axis under the rows.
const AXIS: f32 = 22.;
/// About how far apart the ticks sit.
const TICK: f32 = 90.;

/// Who a row belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParticipantKind {
    #[default]
    Agent,
    Person,
}

/// One row of the diagram.
#[derive(Clone, Debug, PartialEq)]
pub struct TimingParticipant {
    id: SharedString,
    name: SharedString,
    kind: ParticipantKind,
    color: Option<Hsla>,
}

impl TimingParticipant {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: ParticipantKind::default(),
            color: None,
        }
    }

    pub fn kind(mut self, kind: ParticipantKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

/// What a participant is doing during a step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SignalState {
    #[default]
    Thinking,
    Tool,
    Waiting,
}

impl SignalState {
    fn words(self) -> &'static str {
        match self {
            SignalState::Thinking => "thinking",
            SignalState::Tool => "tool call",
            SignalState::Waiting => "waiting",
        }
    }
}

/// One step on a row, in seconds from the start of the run.
#[derive(Clone, Debug, PartialEq)]
pub struct TimingSegment {
    who: SharedString,
    state: SignalState,
    start: f64,
    end: Option<f64>,
    label: Option<SharedString>,
}

impl TimingSegment {
    pub fn new(who: impl Into<SharedString>, state: SignalState, start: f64) -> Self {
        Self {
            who: who.into(),
            state,
            start,
            end: None,
            label: None,
        }
    }

    /// When it ended; leave it out while it still runs.
    pub fn end(mut self, end: f64) -> Self {
        self.end = Some(end);
        self
    }

    /// The tool's name, or what it thinks about.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// Work passed from one row to another at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct TimingHandoff {
    from: SharedString,
    to: SharedString,
    at: f64,
    label: Option<SharedString>,
}

impl TimingHandoff {
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>, at: f64) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            at,
            label: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// A step after cleaning: its row, and where it ends now.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub row: usize,
    pub state: SignalState,
    pub start: f64,
    pub end: f64,
    pub running: bool,
    pub label: Option<SharedString>,
}

/// Keeps steps on known rows that have started by `now`, ends the running
/// ones at `now` and orders each row by start.
pub fn clean_segments(
    participants: &[TimingParticipant],
    segments: &[TimingSegment],
    now: Option<f64>,
) -> Vec<Step> {
    let mut steps: Vec<Step> = segments
        .iter()
        .filter_map(|s| {
            let row = participants.iter().position(|p| p.id == s.who)?;
            let start = s.start.max(0.);
            if now.is_some_and(|now| start > now) || !start.is_finite() {
                return None;
            }
            let (end, running) = match (s.end, now) {
                (Some(end), Some(now)) if end > now => (now, true),
                (Some(end), _) => (end.max(start), false),
                (None, Some(now)) => (now.max(start), true),
                (None, None) => (start, false),
            };
            Some(Step {
                row,
                state: s.state,
                start,
                end,
                running,
                label: s.label.clone(),
            })
        })
        .collect();
    steps.sort_by(|a, b| a.row.cmp(&b.row).then(a.start.total_cmp(&b.start)));
    steps
}

/// The axis's length: what was given, or the run with a little room.
pub fn span(
    steps: &[Step],
    handoffs: &[TimingHandoff],
    now: Option<f64>,
    given: Option<f64>,
) -> f64 {
    if let Some(given) = given.filter(|g| *g > 0.) {
        return given;
    }
    let last = steps
        .iter()
        .map(|s| s.end)
        .chain(handoffs.iter().map(|h| h.at))
        .chain(now)
        .fold(0., f64::max);
    (last * 1.08).max(1.)
}

/// A tick step in seconds that lands one about every `TICK` px.
pub fn tick_step(duration: f64, width: f32) -> f64 {
    let want = duration * (TICK as f64) / (width.max(1.) as f64);
    const STEPS: [f64; 16] = [
        1., 2., 5., 10., 15., 30., 60., 120., 300., 600., 900., 1_800., 3_600., 7_200., 14_400.,
        28_800.,
    ];
    STEPS
        .iter()
        .copied()
        .find(|s| *s >= want)
        .unwrap_or(28_800.)
}

/// A moment on the clock, in the units the run needs: "12s", "1:05",
/// "1:02:05".
pub fn format_clock(seconds: f64, total: f64) -> String {
    let s = seconds.max(0.).round() as u64;
    if total < 60. {
        format!("{s}s")
    } else if total < 3_600. {
        format!("{}:{:02}", s / 60, s % 60)
    } else {
        format!("{}:{:02}:{:02}", s / 3_600, s % 3_600 / 60, s % 60)
    }
}

/// How long, in words: "5.5s", "42s", "2m 05s".
pub fn format_length(seconds: f64) -> String {
    let seconds = seconds.max(0.);
    if seconds < 10. {
        let text = format!("{seconds:.1}");
        format!("{}s", text.strip_suffix(".0").unwrap_or(&text))
    } else if seconds < 60. {
        format!("{}s", seconds.round())
    } else {
        let s = seconds.round() as u64;
        format!("{}m {:02}s", s / 60, s % 60)
    }
}

/// Moves the focus: left and right along a row, up and down to the step in
/// the next row nearest in time, Home and End to the row's ends.
pub fn step_key(at: usize, key: &str, steps: &[Step], rows: usize) -> Option<usize> {
    let here = steps.get(at)?;
    let in_row = |row: usize| -> Vec<usize> {
        (0..steps.len())
            .filter(|ix| steps[*ix].row == row)
            .collect()
    };
    let mine = in_row(here.row);
    let pos = mine.iter().position(|ix| *ix == at)?;
    match key {
        "left" => pos.checked_sub(1).map(|p| mine[p]),
        "right" => mine.get(pos + 1).copied(),
        "home" => mine.first().copied(),
        "end" => mine.last().copied(),
        "up" | "down" => {
            let mut row = here.row;
            loop {
                row = if key == "up" {
                    row.checked_sub(1)?
                } else if row + 1 < rows {
                    row + 1
                } else {
                    return None;
                };
                let there = in_row(row);
                if let Some(best) = there.iter().copied().min_by(|a, b| {
                    (steps[*a].start - here.start)
                        .abs()
                        .total_cmp(&(steps[*b].start - here.start).abs())
                }) {
                    return Some(best);
                }
            }
        }
        _ => None,
    }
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

/// An agent run as a timing diagram.
#[derive(IntoElement)]
pub struct AgentTiming {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    participants: Vec<TimingParticipant>,
    segments: Vec<TimingSegment>,
    handoffs: Vec<TimingHandoff>,
    now: Option<f64>,
    duration: Option<f64>,
}

impl AgentTiming {
    pub fn new(
        id: impl Into<ElementId>,
        participants: impl IntoIterator<Item = TimingParticipant>,
        segments: impl IntoIterator<Item = TimingSegment>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Agent timing".into(),
            participants: participants.into_iter().collect(),
            segments: segments.into_iter().collect(),
            handoffs: Vec::new(),
            now: None,
            duration: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn handoffs(mut self, handoffs: impl IntoIterator<Item = TimingHandoff>) -> Self {
        self.handoffs = handoffs.into_iter().collect();
        self
    }

    /// Seconds since the run started; leave it out for a finished run.
    pub fn now(mut self, now: f64) -> Self {
        self.now = Some(now);
        self
    }

    /// Seconds the axis shows.
    pub fn duration(mut self, duration: f64) -> Self {
        self.duration = Some(duration);
        self
    }
}

impl Styled for AgentTiming {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct Ui {
    hovered: Option<usize>,
    focused: Option<usize>,
    hidden: bool,
}

impl RenderOnce for AgentTiming {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let rows = self.participants.len();
        let steps = Rc::new(clean_segments(&self.participants, &self.segments, self.now));
        let handoffs: Vec<(usize, usize, f64, Option<SharedString>)> = self
            .handoffs
            .iter()
            .filter_map(|h| {
                let from = self.participants.iter().position(|p| p.id == h.from)?;
                let to = self.participants.iter().position(|p| p.id == h.to)?;
                Some((from, to, h.at.max(0.), h.label.clone()))
            })
            .collect();
        let total = span(&steps, &self.handoffs, self.now, self.duration);

        let ui = window.use_keyed_state(part("ui".into()), cx, |_, _| Ui {
            hovered: None,
            focused: None,
            hidden: false,
        });
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let area = window
            .use_keyed_state(part("area".into()), cx, |_, _| {
                Rc::new(Cell::new(Bounds::<Pixels>::default()))
            })
            .read(cx)
            .clone();
        let width = area.get().size.width.to_f64() as f32;
        let narrow = width > 0. && width < NARROW;
        let gutter = if narrow { GUTTER_NARROW } else { GUTTER };
        let plot_w = (if width > 0. { width } else { 900. } - gutter - 8.).max(80.);

        let hovered = ui.read(cx).hovered.filter(|ix| *ix < steps.len());
        let focused = ui.read(cx).focused.filter(|ix| *ix < steps.len());
        let hidden = ui.read(cx).hidden;
        let shown = hovered.or(focused.filter(|_| !hidden));

        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let amber = theme.yellow;
        let palette = [
            theme.blue,
            theme.magenta,
            theme.cyan,
            theme.green,
            theme.red,
        ];
        let mut agents = 0;
        let colors: Vec<Hsla> = self
            .participants
            .iter()
            .map(|p| {
                p.color.unwrap_or(match p.kind {
                    ParticipantKind::Person => ink,
                    ParticipantKind::Agent => {
                        agents += 1;
                        palette[(agents - 1) % palette.len()]
                    }
                })
            })
            .collect();

        let describe = |ix: usize| -> String {
            let s = &steps[ix];
            let who = &self.participants[s.row].name;
            let mut words = format!("{who}, {}", s.state.words());
            if let Some(label) = &s.label {
                words.push_str(&format!(", {label}"));
            }
            words.push_str(&format!(", from {}", format_clock(s.start, total.max(60.))));
            if s.running {
                words.push_str(&format!(", running for {}", format_length(s.end - s.start)));
            } else {
                words.push_str(&format!(" for {}", format_length(s.end - s.start)));
            }
            words
        };

        let x = move |t: f64| (t / total) as f32 * plot_w;
        let baseline = |row: usize| row as f32 * ROW + ROW - 14.;
        let rise = |state: SignalState| match state {
            SignalState::Tool => HIGH,
            _ => LOW,
        };

        // The signals, hand-offs, ticks and the now line.
        let drawing = {
            let steps = steps.clone();
            let handoffs = handoffs.clone();
            let colors = colors.clone();
            let lit = shown.map(|ix| steps[ix].row);
            let running = steps.iter().any(|s| s.running);
            let now = self.now;
            let tick = tick_step(total, plot_w);
            let blue = theme.blue;
            let background = theme.background;
            let paint = move |bounds: Bounds<Pixels>, pulse: f32, window: &mut Window| {
                let at = |(px_x, px_y): (f32, f32)| {
                    point(bounds.left() + px(px_x), bounds.top() + px(px_y))
                };
                // Grid ticks.
                let mut t = 0.;
                while t <= total + 1e-9 {
                    let gx = x(t);
                    let mut path = PathBuilder::stroke(px(1.));
                    path.move_to(at((gx, 0.)));
                    path.line_to(at((gx, rows as f32 * ROW)));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ink.opacity(0.05));
                    }
                    t += tick;
                }
                // A rule under each lane, as the original rules them.
                for row in 0..rows {
                    let gy = (row + 1) as f32 * ROW;
                    let mut path = PathBuilder::stroke(px(1.));
                    path.move_to(at((0., gy)));
                    path.line_to(at((x(total), gy)));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, ink.opacity(0.07));
                    }
                }
                for row in 0..rows {
                    let color = colors[row];
                    let base = baseline(row);
                    let strength = if lit.is_none_or(|l| l == row) {
                        1.
                    } else {
                        0.35
                    };
                    let mine: Vec<&Step> = steps.iter().filter(|s| s.row == row).collect();
                    // Fill under the raised parts.
                    for s in &mine {
                        let (a, b) = (x(s.start), x(s.end).max(x(s.start) + 2.));
                        let top = base - rise(s.state);
                        let fill = if s.state == SignalState::Waiting {
                            amber
                        } else {
                            color
                        };
                        let mut path = PathBuilder::fill();
                        path.move_to(at((a, base)));
                        path.line_to(at((a + 2., top)));
                        path.line_to(at((b - 2., top)));
                        path.line_to(at((b, base)));
                        path.close();
                        if let Ok(path) = path.build() {
                            window.paint_path(path, fill.opacity(0.1 * strength));
                        }
                    }
                    // The signal line itself, along the baseline and up over each step.
                    let mut cursor = 0.;
                    let mut line = PathBuilder::stroke(px(1.5));
                    line.move_to(at((0., base)));
                    let mut dashes: Vec<(f32, f32, f32)> = Vec::new();
                    for s in &mine {
                        let (a, b) = (x(s.start).max(cursor), x(s.end).max(x(s.start) + 2.));
                        let top = base - rise(s.state);
                        line.line_to(at((a, base)));
                        if s.state == SignalState::Waiting {
                            line.move_to(at((b, base)));
                            dashes.push((a, b, top));
                        } else {
                            line.line_to(at((a + 2., top)));
                            line.line_to(at((b - 2., top)));
                            if !s.running {
                                line.line_to(at((b, base)));
                            } else {
                                line.move_to(at((b, base)));
                            }
                        }
                        cursor = b;
                    }
                    let end_x = now.map_or(plot_w, x);
                    if cursor < end_x {
                        line.line_to(at((end_x, base)));
                    }
                    if let Ok(line) = line.build() {
                        window.paint_path(line, color.opacity(0.85 * strength));
                    }
                    for (a, b, top) in dashes {
                        let pieces = (((b - a) / 6.) as usize).max(1);
                        let points = [(a, base), (a + 2., top), (b - 2., top), (b, base)];
                        for seg in points.windows(2) {
                            for k in 0..pieces {
                                if k % 2 == 1 {
                                    continue;
                                }
                                let f0 = k as f32 / pieces as f32;
                                let f1 = (k + 1) as f32 / pieces as f32;
                                let lerp = |f: f32| {
                                    (
                                        seg[0].0 + (seg[1].0 - seg[0].0) * f,
                                        seg[0].1 + (seg[1].1 - seg[0].1) * f,
                                    )
                                };
                                let mut dash = PathBuilder::stroke(px(1.5));
                                dash.move_to(at(lerp(f0)));
                                dash.line_to(at(lerp(f1)));
                                if let Ok(dash) = dash.build() {
                                    window.paint_path(dash, amber.opacity(strength));
                                }
                            }
                        }
                    }
                    // A pulsing dot where a running step reaches now.
                    for s in mine.iter().filter(|s| s.running) {
                        let c = (x(s.end), base - rise(s.state));
                        let r = 3. + 2. * pulse;
                        let mut dot = PathBuilder::fill();
                        for k in 0..=16 {
                            let a = k as f32 / 16. * std::f32::consts::TAU;
                            let p = at((c.0 + r * a.cos(), c.1 + r * a.sin()));
                            if k == 0 {
                                dot.move_to(p)
                            } else {
                                dot.line_to(p)
                            }
                        }
                        dot.close();
                        if let Ok(dot) = dot.build() {
                            let tint = if s.state == SignalState::Waiting {
                                amber
                            } else {
                                color
                            };
                            window.paint_path(dot, tint.opacity(0.9 - 0.4 * pulse));
                        }
                    }
                }
                // Hand-offs, drawn in as now passes them.
                for (from, to, at_t, _) in &handoffs {
                    let shown = now.map_or(1., |now| ((now - at_t) / 0.6).clamp(0., 1.)) as f32;
                    if shown <= 0. || from == to {
                        continue;
                    }
                    let hx = x(*at_t);
                    let y0 = baseline(*from);
                    let y1 = baseline(*to);
                    let y_end = y0 + (y1 - y0) * shown;
                    let pieces = (((y_end - y0).abs() / 5.) as usize).max(1);
                    for k in (0..pieces).step_by(2) {
                        let f0 = k as f32 / pieces as f32;
                        let f1 = ((k + 1) as f32 / pieces as f32).min(1.);
                        let mut dash = PathBuilder::stroke(px(1.25));
                        dash.move_to(at((hx, y0 + (y_end - y0) * f0)));
                        dash.line_to(at((hx, y0 + (y_end - y0) * f1)));
                        if let Ok(dash) = dash.build() {
                            window.paint_path(dash, ink.opacity(0.55));
                        }
                    }
                    if shown >= 1. {
                        let dir = if y1 > y0 { 1. } else { -1. };
                        let mut head = PathBuilder::stroke(px(1.25));
                        head.move_to(at((hx - 4., y1 - dir * 5.)));
                        head.line_to(at((hx, y1)));
                        head.line_to(at((hx + 4., y1 - dir * 5.)));
                        if let Ok(head) = head.build() {
                            window.paint_path(head, ink.opacity(0.55));
                        }
                        let mut dot = PathBuilder::fill();
                        for k in 0..=12 {
                            let a = k as f32 / 12. * std::f32::consts::TAU;
                            let p = at((hx + 2.5 * a.cos(), y1 + 2.5 * a.sin()));
                            if k == 0 {
                                dot.move_to(p)
                            } else {
                                dot.line_to(p)
                            }
                        }
                        dot.close();
                        if let Ok(dot) = dot.build() {
                            window.paint_path(dot, background);
                        }
                    }
                }
                if let Some(now) = now {
                    let nx = x(now);
                    let mut path = PathBuilder::stroke(px(1.5));
                    path.move_to(at((nx, 0.)));
                    path.line_to(at((nx, rows as f32 * ROW)));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, blue.opacity(0.7));
                    }
                }
            };
            let paint = Rc::new(paint);
            if running {
                div()
                    .absolute()
                    .inset_0()
                    .with_animation(
                        part("pulse".into()),
                        Animation::new(Duration::from_millis(1_400)).repeat(),
                        move |this, t| {
                            let paint = paint.clone();
                            let pulse = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
                            this.child(
                                canvas(|_, _, _| {}, move |b, _, w, _| paint(b, pulse, w))
                                    .absolute()
                                    .inset_0(),
                            )
                        },
                    )
                    .into_any_element()
            } else {
                canvas(|_, _, _| {}, move |b, _, w, _| paint(b, 0., w))
                    .absolute()
                    .inset_0()
                    .into_any_element()
            }
        };

        // Each step names itself inside when there is room, and is a target
        // for the pointer.
        let labels: Vec<AnyElement> = steps
            .iter()
            .enumerate()
            .map(|(ix, s)| {
                let (a, b) = (x(s.start), x(s.end).max(x(s.start) + 2.));
                let top = baseline(s.row) - rise(s.state);
                let name: Option<SharedString> = match s.state {
                    SignalState::Waiting => {
                        Some(s.label.clone().unwrap_or_else(|| "Waiting".into()))
                    }
                    _ => s.label.clone(),
                };
                let here = shown == Some(ix);
                let ui_hover = ui.clone();
                let ui_click = ui.clone();
                let step_focus = focus.clone();
                let room = b - a > 44.;
                div()
                    .id(part(format!("step-{ix}")))
                    .absolute()
                    .left(px(a))
                    .w(px((b - a).max(6.)))
                    .top(px(top - 16.))
                    .h(px(baseline(s.row) - top + 18.))
                    .role(Role::Button)
                    .aria_label(describe(ix))
                    .rounded(corner::sm(cx))
                    .when(here, |this| {
                        let lit = ink.opacity(0.05);
                        this.bg(lit).press_tint_on(lit, cx)
                    })
                    .when(!here, |this| this.press_tint(cx))
                    .cursor_pointer()
                    .on_hover(move |inside, _, cx| {
                        ui_hover.update(cx, |ui, cx| {
                            if *inside {
                                ui.hovered = Some(ix);
                            } else if ui.hovered == Some(ix) {
                                ui.hovered = None;
                            }
                            cx.notify();
                        })
                    })
                    .on_click(move |_, window, cx| {
                        // Keys move on from the step clicked.
                        window.focus(&step_focus, cx);
                        ui_click.update(cx, |ui, cx| {
                            ui.focused = Some(ix);
                            ui.hidden = false;
                            cx.notify();
                        })
                    })
                    .when(room, |this| {
                        this.children(name.map(|name| {
                            div()
                                .px_1()
                                .truncate()
                                .text_eyebrow()
                                .text_color(if s.state == SignalState::Waiting {
                                    let surface = if here {
                                        ink.opacity(0.05)
                                    } else {
                                        theme.background
                                    };
                                    crate::common::readable(amber, surface, cx)
                                } else {
                                    quiet
                                })
                                .child(name)
                        }))
                    })
                    .into_any_element()
            })
            .collect();

        let measure = canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
            .absolute()
            .inset_0();

        let live = self.now.is_some_and(|now| now < total - 1e-9);
        let names =
            v_flex()
                .w(px(gutter))
                .flex_none()
                .children(self.participants.iter().enumerate().map(|(row, p)| {
                    let color = colors[row];
                    let bits = match p.kind {
                        ParticipantKind::Person => [true; 9],
                        ParticipantKind::Agent => mark_bits(&p.id),
                    };
                    let doing = steps
                        .iter()
                        .filter(|s| s.row == row && s.running)
                        .map(|s| match s.state {
                            SignalState::Waiting => "waiting".to_string(),
                            SignalState::Tool => {
                                s.label.as_ref().map_or("tool".into(), |l| l.to_string())
                            }
                            SignalState::Thinking => "thinking".to_string(),
                        })
                        .next();
                    let mark = v_flex()
                        .flex_none()
                        .size(px(12.))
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
                        }));
                    v_flex()
                        .h(px(ROW))
                        .justify_end()
                        .pb(px(4.))
                        .child(h_flex().gap_2().child(mark).when(!narrow, |this| {
                            this.child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_label()
                                    .text_color(ink)
                                    .child(p.name.clone()),
                            )
                        }))
                        .when(!narrow, |this| {
                            let busy = doing.is_some();
                            let doing = doing.or_else(|| live.then(|| "Idle".to_string()));
                            this.children(doing.map(|d| {
                                div()
                                    .pl(px(20.))
                                    .truncate()
                                    .text_caption()
                                    .text_color(if busy { color } else { quiet.opacity(0.7) })
                                    .child(d)
                            }))
                        })
                }));

        let tick = tick_step(total, plot_w);
        let live_now = self.now.filter(|now| *now < total - 1e-9);
        let ticks: Vec<AnyElement> = {
            let mut out = Vec::new();
            let mut t = 0.;
            while t <= total + 1e-9 {
                // A tick under the now chip gives way to it.
                if live_now.is_some_and(|now| (x(now) - x(t)).abs() < 36.) {
                    t += tick;
                    continue;
                }
                out.push(
                    div()
                        .absolute()
                        .left(px(x(t) - 20.))
                        .w(px(40.))
                        .flex()
                        .justify_center()
                        .text_eyebrow()
                        .text_color(quiet)
                        .child(format_clock(t, total))
                        .into_any_element(),
                );
                t += tick;
            }
            if let Some(now) = live_now {
                out.push(
                    div()
                        .absolute()
                        .left(px(x(now) - 24.))
                        .w(px(48.))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .px_1()
                                .rounded(corner::sm(cx))
                                .bg(theme.blue.opacity(0.12))
                                .text_eyebrow()
                                .font_medium()
                                .text_color(crate::common::readable(
                                    theme.blue,
                                    theme.blue.opacity(0.12),
                                    cx,
                                ))
                                .child(format_clock(now, total)),
                        )
                        .into_any_element(),
                );
            }
            out
        };

        let plot = {
            let steps_keys = steps.clone();
            div()
                .id(part("plot".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::List)
                .aria_label(format!("{}: timing of {} steps", self.title, steps.len()))
                .when_some(shown.map(describe), |this, words| {
                    this.aria_description(words)
                })
                .flex_1()
                .min_w_0()
                .v_flex()
                .rounded(corner::md(cx))
                .focus_visible(|this| this.bg(ink.opacity(0.03)))
                .on_key_down(move |event: &KeyDownEvent, _, cx| {
                    let key = event.keystroke.key.as_str();
                    let changed = ui.update(cx, |ui, cx| {
                        let at = ui.focused.filter(|ix| *ix < steps_keys.len());
                        // A hovered step keeps its card up, so hiding then
                        // changes nothing on screen.
                        let hovered = ui.hovered.filter(|ix| *ix < steps_keys.len());
                        match (key, at) {
                            ("escape", Some(_)) if !ui.hidden && hovered.is_none() => {
                                ui.hidden = true
                            }
                            ("escape", _) => return false,
                            (_, None)
                                if !steps_keys.is_empty()
                                    && matches!(
                                        key,
                                        "left" | "right" | "up" | "down" | "home" | "end"
                                    ) =>
                            {
                                ui.focused = Some(0);
                                ui.hidden = false;
                            }
                            (_, Some(ix)) => match step_key(ix, key, &steps_keys, rows) {
                                Some(next) => {
                                    ui.focused = Some(next);
                                    ui.hidden = false;
                                }
                                None => return false,
                            },
                            _ => return false,
                        }
                        cx.notify();
                        true
                    });
                    if changed {
                        cx.stop_propagation();
                    }
                })
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(rows as f32 * ROW))
                        .child(measure)
                        .child(drawing)
                        .children(labels),
                )
                .child(div().relative().h(px(AXIS)).children(ticks))
        };

        let card = shown.map(|ix| {
            let s = &steps[ix];
            let tint = if s.state == SignalState::Waiting {
                amber
            } else {
                colors[s.row]
            };
            h_flex()
                .gap_2()
                .px_3()
                .py_2()
                .rounded(corner::container(cx))
                .bg(ink.opacity(0.04))
                .child(
                    div()
                        .flex_none()
                        .size(px(8.))
                        .rounded_full_style(cx)
                        .bg(tint),
                )
                .child(div().text_caption().text_color(ink).child(describe(ix)))
        });

        let waiting_on_person = steps.iter().any(|s| {
            s.running
                && s.state == SignalState::Waiting
                && self.participants[s.row].kind == ParticipantKind::Person
        }) || steps
            .iter()
            .any(|s| s.running && s.state == SignalState::Waiting);
        let state = if waiting_on_person {
            "Waiting on you".to_string()
        } else if let Some(now) = self.now.filter(|_| steps.iter().any(|s| s.running)) {
            format!("Running · {}", format_clock(now, total))
        } else {
            let end = steps.iter().map(|s| s.end).fold(0., f64::max);
            format!("Done in {}", format_length(end))
        };
        let counts = format!(
            "{} participants · {} steps · {} hand-offs",
            rows,
            steps.len(),
            handoffs.len()
        );
        // The tool calls so far and the time on the clock, as the header's
        // figures; the state is written out only while it waits on you.
        let calls = steps
            .iter()
            .filter(|s| s.state == SignalState::Tool)
            .count();
        let elapsed = match self.now.filter(|_| steps.iter().any(|s| s.running)) {
            Some(now) => now,
            None => steps.iter().map(|s| s.end).fold(0., f64::max),
        };
        let clock = format_clock(elapsed, total.max(60.));
        let calls_words = if calls == 1 {
            "tool call"
        } else {
            "tool calls"
        };
        // Read out everything the aside shows, not only the state.
        let aside_label = format!(
            "{}{state}, {calls} {calls_words}, {clock}",
            if waiting_on_person {
                "Waiting on you. "
            } else {
                ""
            }
        );
        let aside = h_flex()
            .id(part("state".into()))
            .role(Role::Status)
            .aria_label(aside_label)
            .gap_4()
            .text_body()
            .when(waiting_on_person, |this| {
                this.child(
                    div()
                        .text_color(crate::common::readable(amber, theme.background, cx))
                        .child("Waiting on you"),
                )
            })
            .child(
                h_flex()
                    .gap_1()
                    .child(div().font_medium().text_color(ink).child(calls.to_string()))
                    .child(div().text_color(quiet).child(calls_words)),
            )
            .child(div().font_medium().text_color(ink).child(clock))
            .into_any_element();

        // One flat white card with a plain title row, as the original has;
        // the counts are read out with the title rather than written.
        panel(cx)
            .w_full()
            .id(self.id.clone())
            .child(
                h_flex()
                    .id(part("title".into()))
                    .role(Role::Group)
                    .aria_label(self.title.clone())
                    .aria_description(counts)
                    .gap_3()
                    .px(px(18.))
                    .pt(px(16.))
                    .pb_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_label()
                            .child(self.title.clone()),
                    )
                    .child(aside),
            )
            .child(
                div()
                    .px(px(18.))
                    .pt_2()
                    .pb(px(16.))
                    .v_flex()
                    .gap_3()
                    .child(h_flex().items_start().gap_2().child(names).child(plot))
                    .children(card),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn people() -> Vec<TimingParticipant> {
        vec![
            TimingParticipant::new("you", "You").kind(ParticipantKind::Person),
            TimingParticipant::new("lead", "Lead"),
            TimingParticipant::new("coder", "Coder"),
        ]
    }

    #[test]
    fn steps_are_cleaned_and_running_ones_reach_now() {
        let segments = [
            TimingSegment::new("lead", SignalState::Tool, 4.).end(8.),
            TimingSegment::new("lead", SignalState::Thinking, 0.5).end(4.),
            TimingSegment::new("coder", SignalState::Tool, 9.),
            TimingSegment::new("coder", SignalState::Thinking, 20.).end(25.),
            TimingSegment::new("ghost", SignalState::Tool, 1.).end(2.),
            TimingSegment::new("you", SignalState::Waiting, 10.).end(30.),
        ];
        let steps = clean_segments(&people(), &segments, Some(14.));
        assert_eq!(steps.len(), 4);
        assert_eq!(steps[0].row, 0);
        assert!(steps[0].running && steps[0].end == 14.);
        assert_eq!((steps[1].start, steps[2].start), (0.5, 4.));
        assert!(steps[3].running && steps[3].end == 14.);

        let done = clean_segments(&people(), &segments, None);
        assert_eq!(done.len(), 6 - 1);
        assert!(done.iter().all(|s| !s.running));
        assert_eq!(span(&done, &[], None, None), 30. * 1.08);
        assert_eq!(span(&done, &[], None, Some(60.)), 60.);
    }

    #[test]
    fn ticks_and_clock() {
        assert_eq!(tick_step(30., 900.), 5.);
        assert_eq!(tick_step(600., 900.), 60.);
        assert_eq!(tick_step(30., 100.), 30.);
        assert_eq!(format_clock(12., 30.), "12s");
        assert_eq!(format_clock(65., 300.), "1:05");
        assert_eq!(format_clock(3_725., 7_200.), "1:02:05");
        assert_eq!(format_length(5.5), "5.5s");
        assert_eq!(format_length(42.), "42s");
        assert_eq!(format_length(125.), "2m 05s");
    }

    #[test]
    fn keys_walk_rows_and_time() {
        let segments = [
            TimingSegment::new("lead", SignalState::Thinking, 0.).end(4.),
            TimingSegment::new("lead", SignalState::Tool, 4.).end(8.),
            TimingSegment::new("coder", SignalState::Tool, 9.).end(14.),
            TimingSegment::new("you", SignalState::Thinking, 0.).end(1.),
        ];
        let steps = clean_segments(&people(), &segments, None);
        // Order: you 0, lead 0, lead 4, coder 9.
        assert_eq!(step_key(1, "right", &steps, 3), Some(2));
        assert_eq!(step_key(2, "left", &steps, 3), Some(1));
        assert_eq!(step_key(2, "down", &steps, 3), Some(3));
        assert_eq!(step_key(2, "up", &steps, 3), Some(0));
        assert_eq!(step_key(3, "down", &steps, 3), None);
        assert_eq!(step_key(1, "end", &steps, 3), Some(2));
    }
}
