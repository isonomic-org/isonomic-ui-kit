// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Critical path: an agent run's spans on a timeline, one lane per agent.
//! The chain that decides when the run ends is in full tint; everything
//! else is quiet. Stretching a span (drag its end, or Shift and an arrow)
//! is a what-if: every span that waits for it slides along and the run's end
//! and its critical path follow.

use std::{cell::Cell, collections::HashMap, rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{TestSupportExt as _, Transition, transition};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, TextRole as _,
    button::Button, h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, App, Bounds, ElementId, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, ParentElement as _, PathBuilder,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Window, canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::common::{pixel_mark, resting_shadow, round_corners, stretch, wire_port, wire_stroke};

type DurationFormat = Rc<dyn Fn(f64) -> String>;
type ChangeHandler = Rc<dyn Fn(&WhatIf, &mut Window, &mut App)>;

/// Height of one lane.
const LANE: f32 = 36.;
/// Width of the lane names.
const NAMES: f32 = 168.;
/// Shortest a span can be stretched down to, in ms.
const SHORTEST: f64 = 100.;

/// One agent's lane.
#[derive(Clone, Debug, PartialEq)]
pub struct CriticalLane {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    /// The mark of the model or provider behind the lane, shown at the end
    /// of its name.
    pub icon: Option<isonomic_ui::assets::IconName>,
}

impl CriticalLane {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            icon: None,
        }
    }

    /// Show the mark of the model or provider behind the lane at the end of
    /// its name.
    pub fn icon(mut self, icon: isonomic_ui::assets::IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }
}

/// What a span is: a model call, a tool call or an agent step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanKind {
    Llm,
    Tool,
    Agent,
}

/// One step of the run.
#[derive(Clone, Debug, PartialEq)]
pub struct CriticalSpan {
    pub id: SharedString,
    pub name: SharedString,
    pub lane: SharedString,
    pub kind: SpanKind,
    /// How long it took, in ms.
    pub duration: f64,
    /// When it really started, in ms; a wait after it could have started is
    /// kept in every what-if.
    pub start: Option<f64>,
    /// The spans it waits for.
    pub deps: Vec<SharedString>,
    pub detail: Option<SharedString>,
    pub failed: bool,
    /// The marks of the tools or apps it used, shown small at its start.
    pub icons: Vec<isonomic_ui::assets::IconName>,
}

impl CriticalSpan {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        lane: impl Into<SharedString>,
        kind: SpanKind,
        duration: f64,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            lane: lane.into(),
            kind,
            duration,
            start: None,
            deps: Vec::new(),
            detail: None,
            failed: false,
            icons: Vec::new(),
        }
    }

    pub fn start(mut self, start: f64) -> Self {
        self.start = Some(start);
        self
    }

    pub fn after(mut self, deps: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.deps = deps.into_iter().map(Into::into).collect();
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Add the mark of a tool or app it used, shown small at its start.
    pub fn icon(mut self, icon: isonomic_ui::assets::IconName) -> Self {
        self.icons.push(icon);
        self
    }

    pub fn failed(mut self, failed: bool) -> Self {
        self.failed = failed;
        self
    }
}

/// Where every span lands for a set of durations.
#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    pub starts: Vec<f64>,
    pub ends: Vec<f64>,
    /// When the run ends.
    pub end: f64,
    /// The spans that decide the end, first to last.
    pub critical: Vec<usize>,
    /// How much each span could grow without moving the end.
    pub slack: Vec<f64>,
}

/// What a what-if did, for `on_change`.
#[derive(Clone, Debug, PartialEq)]
pub struct WhatIf {
    pub durations: Vec<f64>,
    pub end: f64,
    pub base_end: f64,
    pub critical: Vec<SharedString>,
}

/// The spans each span waits for: its named deps and the span before it in
/// its lane. Unknown ids are left out.
fn predecessors(spans: &[CriticalSpan]) -> Vec<Vec<usize>> {
    let index: HashMap<&str, usize> = spans
        .iter()
        .enumerate()
        .map(|(ix, span)| (span.id.as_ref(), ix))
        .collect();
    let mut last_in_lane: HashMap<&str, usize> = HashMap::new();
    spans
        .iter()
        .enumerate()
        .map(|(ix, span)| {
            let mut before: Vec<usize> = span
                .deps
                .iter()
                .filter_map(|dep| index.get(dep.as_ref()).copied())
                .filter(|dep| *dep != ix)
                .collect();
            if let Some(prev) = last_in_lane.insert(span.lane.as_ref(), ix) {
                before.push(prev);
            }
            before.sort_unstable();
            before.dedup();
            before
        })
        .collect()
}

/// Earliest start and end of every span, given what each waits for. `extra`
/// turns the moment a span is ready into the moment it starts.
fn lay_out(
    before: &[Vec<usize>],
    durations: &[f64],
    extra: &dyn Fn(usize, f64) -> f64,
) -> (Vec<f64>, Vec<f64>) {
    fn visit(
        ix: usize,
        before: &[Vec<usize>],
        durations: &[f64],
        extra: &dyn Fn(usize, f64) -> f64,
        state: &mut [u8],
        starts: &mut [f64],
        ends: &mut [f64],
    ) {
        if state[ix] != 0 {
            return;
        }
        state[ix] = 1;
        let mut ready: f64 = 0.;
        for &dep in &before[ix] {
            if state[dep] == 1 {
                continue; // closes a cycle
            }
            visit(dep, before, durations, extra, state, starts, ends);
            ready = ready.max(ends[dep]);
        }
        starts[ix] = extra(ix, ready);
        ends[ix] = starts[ix] + durations.get(ix).copied().unwrap_or(0.).max(0.);
        state[ix] = 2;
    }
    let count = before.len();
    let mut starts = vec![0.; count];
    let mut ends = vec![0.; count];
    let mut state = vec![0u8; count];
    for ix in 0..count {
        visit(
            ix,
            before,
            durations,
            extra,
            &mut state,
            &mut starts,
            &mut ends,
        );
    }
    (starts, ends)
}

/// Lays out the run for `durations`. Each span starts when the last thing it
/// waits for ends, plus the wait it really had; cycles are broken by
/// ignoring the edge that closes them.
pub fn schedule(spans: &[CriticalSpan], durations: &[f64]) -> Schedule {
    let before = predecessors(spans);
    let count = spans.len();
    // The wait each span really had, from the run as recorded.
    let recorded: Vec<f64> = spans.iter().map(|span| span.duration.max(0.)).collect();
    // First pass on the recorded durations finds each span's own wait.
    let waits: Vec<f64> = {
        let (starts, _) = lay_out(&before, &recorded, &|_, ready| ready);
        spans
            .iter()
            .zip(&starts)
            .map(|(span, at)| span.start.map_or(0., |real| (real - at).max(0.)))
            .collect()
    };

    let (starts, ends) = lay_out(&before, durations, &|ix, ready| ready + waits[ix]);
    let end = ends.iter().copied().fold(0., f64::max);

    // Latest each span may end without moving the run's end.
    let mut latest = vec![end; count];
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by(|a, b| starts[*b].total_cmp(&starts[*a]));
    for &ix in &order {
        for &dep in &before[ix] {
            let room = latest[ix] - durations[ix].max(0.) - waits[ix];
            if room < latest[dep] {
                latest[dep] = room;
            }
        }
    }
    let slack: Vec<f64> = (0..count)
        .map(|ix| (latest[ix] - ends[ix]).max(0.))
        .collect();

    // Walk back from the last span along whatever held each one up.
    let mut critical = Vec::new();
    let near = |a: f64, b: f64| (a - b).abs() < 0.5;
    let mut at = (0..count).find(|ix| near(ends[*ix], end) && count > 0);
    while let Some(ix) = at {
        critical.push(ix);
        at = before[ix]
            .iter()
            .copied()
            .filter(|dep| near(ends[*dep] + waits[ix], starts[ix]))
            .max_by(|a, b| ends[*a].total_cmp(&ends[*b]));
        if critical.len() > count {
            break;
        }
    }
    critical.reverse();

    Schedule {
        starts,
        ends,
        end,
        critical,
        slack,
    }
}

/// "3.4 s", "1m 42s", "420 ms".
pub fn format_duration(ms: f64) -> String {
    if ms < 1000. {
        format!("{} ms", ms.round() as u64)
    } else if ms < 60_000. {
        format!("{:.1} s", ms / 1000.)
    } else {
        let seconds = (ms / 1000.).round() as u64;
        format!("{}m {}s", seconds / 60, seconds % 60)
    }
}

/// The next span to land on for a key, given every span's lane row and
/// start.
pub fn step(at: usize, key: &str, rows: &[usize], starts: &[f64]) -> Option<usize> {
    let row = *rows.get(at)?;
    let mut same: Vec<usize> = (0..rows.len()).filter(|ix| rows[*ix] == row).collect();
    same.sort_by(|a, b| starts[*a].total_cmp(&starts[*b]));
    let place = same.iter().position(|ix| *ix == at)?;
    let nearest_on = |row: usize| {
        (0..rows.len())
            .filter(|ix| rows[*ix] == row)
            .min_by(|a, b| {
                (starts[*a] - starts[at])
                    .abs()
                    .total_cmp(&(starts[*b] - starts[at]).abs())
            })
    };
    let last_row = rows.iter().copied().max()?;
    match key {
        "left" => same.get(place.checked_sub(1)?).copied(),
        "right" => same.get(place + 1).copied(),
        "home" => same.first().copied(),
        "end" => same.last().copied(),
        "up" => (0..row).rev().find_map(nearest_on),
        "down" => (row + 1..=last_row).find_map(nearest_on),
        _ => None,
    }
}

/// An agent run's spans on lanes, as a card.
#[derive(IntoElement)]
pub struct CriticalPath {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    lanes: Vec<CriticalLane>,
    spans: Vec<CriticalSpan>,
    step: f64,
    hint: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    format: DurationFormat,
}

impl CriticalPath {
    pub fn new(
        id: impl Into<ElementId>,
        lanes: impl IntoIterator<Item = CriticalLane>,
        spans: impl IntoIterator<Item = CriticalSpan>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Agent run".into(),
            lanes: lanes.into_iter().collect(),
            spans: spans.into_iter().collect(),
            step: 500.,
            hint: Some(
                "Drag the end of a span, or press Shift and an arrow, to see a what-if".into(),
            ),
            on_change: None,
            format: Rc::new(format_duration),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// How much Shift and an arrow change a span, in ms.
    pub fn step(mut self, step: f64) -> Self {
        self.step = step.max(1.);
        self
    }

    /// The quiet line under the timeline until the first edit; `None` hides it.
    pub fn hint(mut self, hint: Option<SharedString>) -> Self {
        self.hint = hint;
        self
    }

    /// Called after every edit and on reset.
    pub fn on_change(mut self, handler: impl Fn(&WhatIf, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    pub fn format_duration(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }
}

impl Styled for CriticalPath {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What the card keeps between frames.
struct Ui {
    durations: Vec<f64>,
    focused: Option<usize>,
    open: bool,
    drag: Option<(usize, Pixels, f64)>,
}

impl RenderOnce for CriticalPath {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let corner_sm = corner::sm(cx);
        let corner_lg = corner::lg(cx);
        let corner_full = corner::full(cx);
        let corner_container = corner::container(cx);
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let spans = Rc::new(self.spans.clone());
        let base: Vec<f64> = spans.iter().map(|span| span.duration.max(0.)).collect();
        let count = spans.len();

        let ui = window.use_keyed_state(part("ui".into()), cx, {
            let base = base.clone();
            move |_, _| Ui {
                durations: base,
                focused: None,
                open: false,
                drag: None,
            }
        });
        if ui.read(cx).durations.len() != count {
            let base = base.clone();
            ui.update(cx, |ui, _| ui.durations = base);
        }
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let area = window
            .use_keyed_state(part("area".into()), cx, |_, _| {
                Rc::new(Cell::new(Bounds::default()))
            })
            .read(cx)
            .clone();

        let durations = ui.read(cx).durations.clone();
        let edited = durations != base;
        let before = schedule(&spans, &base);
        let now = schedule(&spans, &durations);
        let scale = before.end.max(now.end).max(1.);
        let focused = ui.read(cx).focused.filter(|ix| *ix < count);
        let open = ui.read(cx).open;

        let rows: Vec<usize> = spans
            .iter()
            .map(|span| {
                self.lanes
                    .iter()
                    .position(|lane| lane.id == span.lane)
                    .unwrap_or(self.lanes.len())
            })
            .collect();
        let lane_count = self.lanes.len() + usize::from(rows.contains(&self.lanes.len()));

        // Every span glides to its place after an edit, a beat after the
        // one before it on the path.
        let placed: Vec<(f32, f32)> = (0..count)
            .map(|ix| {
                let delay = now.critical.iter().position(|at| *at == ix).unwrap_or(0) as u64;
                let ease = Transition::new(Duration::from_millis(220 + 30 * delay.min(8)));
                let left = transition(
                    part(format!("left-{ix}")),
                    (now.starts[ix] / scale) as f32,
                    ease.clone(),
                    window,
                    cx,
                );
                let width = transition(
                    part(format!("width-{ix}")),
                    (durations[ix].max(0.) / scale) as f32,
                    ease,
                    window,
                    cx,
                );
                (left, width)
            })
            .collect();
        let end_at = transition(
            part("end".into()),
            (now.end / scale) as f32,
            Transition::new(Duration::from_millis(220)),
            window,
            cx,
        );

        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let line = theme.foreground.opacity(0.08);
        let background = theme.background;
        let secondary = isonomic_ui::component::look::ink::muted(cx);
        let theme_radius_lg = theme.radius_lg;
        let ring_color = theme.ring;
        let tint = |span: &CriticalSpan| -> Hsla {
            if span.failed {
                theme.red
            } else {
                match span.kind {
                    // Model calls in indigo, tool calls in a paler cyan.
                    SpanKind::Llm => {
                        if theme.mode.is_dark() {
                            isonomic_ui::component::indigo_500()
                        } else {
                            isonomic_ui::component::indigo_600()
                        }
                    }
                    SpanKind::Tool => theme.cyan,
                    SpanKind::Agent => theme.muted_foreground,
                }
            }
        };
        let colors: Vec<Hsla> = spans.iter().map(tint).collect();
        // Each lane's mark takes the colour of its first span.
        let lane_marks: Vec<Hsla> = (0..lane_count)
            .map(|row| {
                (0..count)
                    .find(|&ix| rows[ix] == row)
                    .map(|ix| colors[ix])
                    .unwrap_or(quiet)
            })
            .collect();
        let ticks = axis_times(scale);
        let on_path: Vec<bool> = (0..count).map(|ix| now.critical.contains(&ix)).collect();
        let format = self.format.clone();

        let describe = |ix: usize| {
            let span = &spans[ix];
            let lane = self
                .lanes
                .get(rows[ix])
                .map(|lane| lane.name.clone())
                .unwrap_or_else(|| span.lane.clone());
            let mut words = format!("{}, {}, {}", span.name, lane, format(durations[ix]));
            if durations[ix] != base[ix] {
                words.push_str(&format!(", was {}", format(base[ix])));
            }
            if on_path[ix] {
                words.push_str(", on the critical path");
            } else {
                words.push_str(&format!(", {} slack", format(now.slack[ix])));
            }
            if span.failed {
                words.push_str(", failed");
            }
            words
        };
        let path_names: Vec<SharedString> = now
            .critical
            .iter()
            .map(|ix| spans[*ix].name.clone())
            .collect();
        let result = if edited {
            let change = now.end - before.end;
            let way = if change < 0. { "earlier" } else { "later" };
            if change.abs() < 0.5 {
                format!(
                    "Run end unchanged. Critical path: {}",
                    path_names.join(", ")
                )
            } else {
                format!(
                    "Run ends {} {way}. Critical path: {}",
                    format(change.abs()),
                    path_names.join(", ")
                )
            }
        } else {
            format!("Run ends at {}", format(now.end))
        };

        let notify = {
            let on_change = self.on_change.clone();
            let spans = spans.clone();
            let base_end = before.end;
            Rc::new(
                move |durations: &[f64], window: &mut Window, cx: &mut App| {
                    if let Some(on_change) = &on_change {
                        let now = schedule(&spans, durations);
                        on_change(
                            &WhatIf {
                                durations: durations.to_vec(),
                                end: now.end,
                                base_end,
                                critical: now
                                    .critical
                                    .iter()
                                    .map(|ix| spans[*ix].id.clone())
                                    .collect(),
                            },
                            window,
                            cx,
                        );
                    }
                },
            )
        };

        // The lanes, their bars, the arrows between them and the end line.
        let bar_rows: Vec<Vec<usize>> = (0..lane_count)
            .map(|row| (0..count).filter(|ix| rows[*ix] == row).collect())
            .collect();
        let arrows = {
            let before_list = predecessors(&spans);
            let placed = placed.clone();
            let rows = rows.clone();
            let on_path = on_path.clone();
            let deps: Vec<Vec<usize>> = spans
                .iter()
                .enumerate()
                .map(|(ix, span)| {
                    before_list[ix]
                        .iter()
                        .copied()
                        .filter(|dep| span.deps.contains(&spans[*dep].id))
                        .collect()
                })
                .collect();
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, _, window, _| {
                    let width = bounds.size.width.to_f64() as f32;
                    let x = |at: f32| bounds.left() + px(at * width);
                    let y = |row: usize| bounds.top() + px(LANE * row as f32 + LANE / 2.);
                    for (ix, deps) in deps.iter().enumerate() {
                        for &dep in deps {
                            let from = point(x(placed[dep].0 + placed[dep].1), y(rows[dep]));
                            let to = point(x(placed[ix].0), y(rows[ix]));
                            let main = on_path[ix] && on_path[dep];
                            let color = ink.opacity(if main { 0.6 } else { 0.28 });
                            paint_link(
                                (from.x.to_f64() as f32, from.y.to_f64() as f32),
                                (to.x.to_f64() as f32, to.y.to_f64() as f32),
                                color,
                                background,
                                !main,
                                window,
                            );
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
        };

        let measure = {
            let area = area.clone();
            canvas(move |bounds, _, _| area.set(bounds), |_, _, _, _| {})
                .absolute()
                .inset_0()
        };

        let bars = {
            let on_path = on_path.clone();
            let spans = spans.clone();
            let ui = ui.clone();
            let ui_move = ui.clone();
            let ui_up = ui.clone();
            let notify_move = notify.clone();
            div()
                .id(part("bars".into()))
                .relative()
                .flex_1()
                .min_w_0()
                .h(px(LANE * lane_count as f32))
                .child(measure)
                .children((0..lane_count).map(|row| {
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(LANE * row as f32 + LANE - 1.))
                        .h(px(1.))
                        .bg(line)
                }))
                .children(ticks.iter().map(|at| {
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(isonomic_ui::relative((*at / scale) as f32))
                        .w(px(1.))
                        .bg(line.opacity(0.7))
                }))
                .child(
                    div().absolute().inset_0().with_animation(
                        part("grow".into()),
                        Animation::new(Duration::from_millis(700))
                            .with_easing(|t| 1. - (1. - t).powi(3)),
                        move |this, grown| {
                            this.children(bar_rows.iter().enumerate().flat_map(|(row, ixs)| {
                                let placed = placed.clone();
                                let colors = colors.clone();
                                let on_path = on_path.clone();
                                let spans = spans.clone();
                                let ui = ui.clone();
                                let count = ixs.len().max(1) as f32;
                                ixs.iter().enumerate().map(move |(order, &ix)| {
                                    // Bars grow in from the left, one after another.
                                    let own =
                                        ((grown * (count + 2.) - order as f32) / 2.).clamp(0., 1.);
                                    let (left, width) = placed[ix];
                                    let here = focused == Some(ix);
                                    let (fill, edge, dim) = span_paint(colors[ix], on_path[ix]);
                                    let ring = ring_color;
                                    let ui = ui.clone();
                                    let pick = ui.clone();
                                    div()
                                        .id(("span", ix))
                                        .role(Role::Button)
                                        .aria_label(spans[ix].name.clone())
                                        .absolute()
                                        .top(px(LANE * row as f32 + 7.))
                                        .h(px(LANE - 14.))
                                        .left(isonomic_ui::relative(left))
                                        .w(isonomic_ui::relative(width * own))
                                        .min_w(px(3.))
                                        .rounded(corner_sm)
                                        // Keep the original half-strength fill and edge off the path.
                                        .bg(fill.opacity(dim))
                                        .border_1()
                                        .border_color(edge.opacity(dim))
                                        .text_color(if on_path[ix] { ink } else { secondary })
                                        .cursor_pointer()
                                        .hover(|this| {
                                            this.text_color(ink)
                                                .border_color(edge)
                                                .bg(colors[ix].opacity(0.22))
                                        })
                                        .active(|this| this.bg(colors[ix].opacity(0.3)))
                                        .on_click(move |_, _, cx| {
                                            pick.update(cx, |ui, cx| {
                                                let again = ui.focused == Some(ix) && ui.open;
                                                ui.focused = Some(ix);
                                                ui.open = !again;
                                                cx.notify();
                                            })
                                        })
                                        // Keep the ring clear of neighbouring spans.
                                        .when(here, |this| {
                                            this.shadow(vec![isonomic_ui::BoxShadow {
                                                color: ring,
                                                offset: point(px(0.), px(0.)),
                                                blur_radius: px(0.),
                                                spread_radius: px(2.),
                                                inset: true,
                                            }])
                                        })
                                        .px_1()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .overflow_hidden()
                                        .children(
                                            spans[ix]
                                                .icons
                                                .iter()
                                                .map(|icon| Icon::new(*icon).xsmall().flex_none()),
                                        )
                                        .child(
                                            div()
                                                .min_w_0()
                                                .truncate()
                                                .text_caption()
                                                .child(spans[ix].name.clone()),
                                        )
                                        .child(
                                            // The end is a handle: drag it to stretch the span.
                                            div()
                                                .id(("handle", ix))
                                                .absolute()
                                                .right_0()
                                                .top_0()
                                                .bottom_0()
                                                .w(px(8.))
                                                .cursor(isonomic_ui::CursorStyle::ResizeLeftRight)
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    move |event, window, cx| {
                                                        ui.update(cx, |ui, cx| {
                                                            ui.drag = Some((
                                                                ix,
                                                                event.position.x,
                                                                ui.durations[ix],
                                                            ));
                                                            ui.focused = Some(ix);
                                                            cx.notify();
                                                        });
                                                        window.prevent_default();
                                                        cx.stop_propagation();
                                                    },
                                                ),
                                        )
                                })
                            }))
                        },
                    ),
                )
                .child(arrows)
                .child(
                    div()
                        .absolute()
                        .top(px(-4.))
                        .bottom_0()
                        .left(isonomic_ui::relative(end_at))
                        .w(px(1.5))
                        .bg(ink.opacity(0.6))
                        .child(
                            div()
                                .absolute()
                                .top(px(-3.))
                                .left(px(-2.25))
                                .size(px(6.))
                                .rounded(corner_full)
                                .bg(ink),
                        ),
                )
                .on_mouse_move(move |event: &MouseMoveEvent, window, cx| {
                    let Some((ix, from_x, from)) = ui_move.read(cx).drag else {
                        return;
                    };
                    if !event.dragging() {
                        return;
                    }
                    let width = area.get().size.width.to_f64().max(1.);
                    let delta = (event.position.x - from_x).to_f64() / width * scale;
                    let durations = ui_move.update(cx, |ui, cx| {
                        ui.durations[ix] = (from + delta).max(SHORTEST);
                        cx.notify();
                        ui.durations.clone()
                    });
                    notify_move(&durations, window, cx);
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                    ui_up.update(cx, |ui, _| ui.drag = None)
                })
        };

        let names = v_flex()
            .w(px(NAMES))
            .flex_none()
            .children((0..lane_count).map(|row| {
                let (name, model, icon) = self
                    .lanes
                    .get(row)
                    .map(|lane| (lane.name.clone(), lane.model.clone(), lane.icon))
                    .unwrap_or_else(|| ("Other".into(), None, None));
                let mark = lane_marks.get(row).copied().unwrap_or(quiet);
                h_flex()
                    .h(px(LANE))
                    .gap_2()
                    .pl(px(16.))
                    .pr(px(10.))
                    .child(pixel_mark(
                        part(format!("mark-{row}")),
                        &name,
                        mark,
                        false,
                        true,
                        4.,
                    ))
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_body()
                                    .line_height(px(16.))
                                    .text_color(ink)
                                    .child(name),
                            )
                            .when_some(model, |this, model| {
                                this.child(
                                    div()
                                        .truncate()
                                        .text_caption()
                                        .line_height(px(14.))
                                        .text_color(quiet)
                                        .child(model),
                                )
                            }),
                    )
                    .when_some(icon, |this, icon| {
                        this.child(div().flex_1())
                            .child(Icon::new(icon).xsmall().flex_none().text_color(ink))
                    })
            }));

        let card = focused.filter(|_| open).map(|ix| {
            let span = &spans[ix];
            v_flex()
                .gap_1()
                .p_3()
                .rounded(corner_container)
                .bg(line)
                .child(div().text_label().text_color(ink).child(span.name.clone()))
                .child(
                    div()
                        .text_caption()
                        .text_color(crate::common::control_label(quiet, cx))
                        .child(describe(ix)),
                )
                .when_some(span.detail.clone(), |this, detail| {
                    this.child(div().text_body().text_color(ink).child(detail))
                })
        });

        let timeline = {
            let ui = ui.clone();
            let notify = notify.clone();
            let rows = rows.clone();
            let starts = now.starts.clone();
            let base = base.clone();
            let step_ms = self.step;
            h_flex()
                .id(part("timeline".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(format!("{}. {result}", self.title))
                .when_some(focused.map(describe), |this, words| {
                    this.aria_description(words)
                })
                .items_start()
                .pr_4()
                .rounded(corner_lg)
                .focus_visible(|this| this.bg(line))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let key = event.keystroke.key.as_str();
                    let shift = event.keystroke.modifiers.shift;
                    let at = ui.read(cx).focused;
                    let mut edit = None;
                    ui.update(cx, |ui, cx| {
                        match (key, shift, at) {
                            (_, _, None) if count > 0 && key != "escape" => {
                                ui.focused = Some(0);
                            }
                            ("left" | "right", true, Some(ix)) => {
                                let sign = if key == "left" { -1. } else { 1. };
                                ui.durations[ix] =
                                    (ui.durations[ix] + sign * step_ms).max(SHORTEST);
                                edit = Some(ui.durations.clone());
                            }
                            ("enter" | "space", _, Some(_)) => ui.open = !ui.open,
                            ("escape", _, _) => ui.open = false,
                            ("r", _, _) => {
                                ui.durations = base.clone();
                                edit = Some(ui.durations.clone());
                            }
                            (_, _, Some(ix)) => match step(ix, key, &rows, &starts) {
                                Some(next) => ui.focused = Some(next),
                                None => return,
                            },
                            _ => return,
                        }
                        cx.notify();
                    });
                    if let Some(durations) = edit {
                        notify(&durations, window, cx);
                    }
                    cx.stop_propagation();
                })
                .child(names)
                .child(bars)
        };

        let reset = {
            let ui = ui.clone();
            let notify = notify.clone();
            let base = base.clone();
            let focus = focus;
            // Always shown, so the header never shifts; it waits, dimmed,
            // until a span is stretched.
            Button::new(part("reset".into()))
                .outline()
                .small()
                .h(px(28.))
                .icon(Icon::new(CatalogIcon::Undo))
                .label("Reset")
                .disabled(!edited)
                .on_click(move |_, window, cx| {
                    ui.update(cx, |ui, cx| {
                        ui.durations = base.clone();
                        cx.notify();
                    });
                    notify(&base, window, cx);
                    focus.focus(window, cx);
                })
        };

        let headline = if edited {
            let change = now.end - before.end;
            let sign = if change < 0. { "−" } else { "+" };
            format!(
                "Ends at {} ({sign}{}, was {})",
                format(now.end),
                format(change.abs()),
                format(before.end)
            )
        } else {
            format!("Ends at {} · {} spans", format(now.end), count)
        };

        // One card: a header over a hairline, then the lanes.
        let header = h_flex()
            .debug_selector(|| "critical-path-header".into())
            .items_center()
            .gap_3()
            .min_h(px(60.))
            .pl(px(16.))
            .pr(px(12.))
            .border_b_1()
            .border_color(isonomic_ui::component::look::ink::hairline(cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .truncate()
                            .text_label()
                            .line_height(px(16.))
                            .text_color(ink)
                            .child(self.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_caption()
                            .line_height(px(15.))
                            .text_color(quiet)
                            .child(headline),
                    ),
            )
            .child(reset);
        let eyebrow = h_flex()
            .pr_4()
            .text_color(quiet)
            .child(
                div()
                    .w(px(NAMES))
                    .flex_none()
                    .pl(px(16.))
                    .text_eyebrow()
                    .child("AGENT"),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h(px(16.))
                    .text_caption()
                    .children(ticks.iter().map(|at| {
                        div()
                            .absolute()
                            .top_0()
                            .left(isonomic_ui::relative((*at / scale) as f32))
                            .whitespace_nowrap()
                            .child(format(*at))
                    })),
            );

        v_flex()
            .id(self.id.clone())
            .w_full()
            .rounded(card_radius(theme_radius_lg))
            .bg(background)
            .shadow(resting_shadow(cx))
            .child(header)
            .child(
                v_flex()
                    .py_3()
                    .gap_2()
                    .child(eyebrow)
                    .child(timeline)
                    .children(card.map(|card| div().px_4().child(card)))
                    .when(!edited, |this| {
                        // Under the timeline, quieter than the result.
                        this.when_some(self.hint.clone(), |this, hint| {
                            this.child(
                                div()
                                    .pl(px(NAMES))
                                    .pr_4()
                                    .text_caption()
                                    .text_color(isonomic_ui::component::look::ink::faint(cx))
                                    .child(hint),
                            )
                        })
                    })
                    .when(edited, |this| {
                        this.child(div().px_4().text_caption().text_color(quiet).child(result))
                    }),
            )
            .refine_style(&self.style)
    }
}

/// Even times along the axis, about five of them, at tidy values.
fn axis_times(end: f64) -> Vec<f64> {
    let rough = (end / 5.).max(1.);
    let unit = 10f64.powf(rough.log10().floor());
    let step = [1., 2., 5., 10.]
        .into_iter()
        .map(|n| n * unit)
        .find(|step| *step >= rough)
        .unwrap_or(10. * unit);
    (0..)
        .map(|n| n as f64 * step)
        .take_while(|at| *at < end)
        .collect()
}

/// Draw a link from the end of one span to the start of the next: a port
/// where it leaves, a rounded turn, and an arrowhead where it lands. Links
/// off the path are dashed.
fn paint_link(
    from: (f32, f32),
    to: (f32, f32),
    color: Hsla,
    paper: Hsla,
    dashed: bool,
    window: &mut Window,
) {
    const REACH: f32 = 8.;
    // On half pixels, so a thin line stays crisp.
    let crisp = |(x, y): (f32, f32)| (x.floor() + 0.5, y.floor() + 0.5);
    let (from, to) = (crisp(from), crisp(to));
    let tip = (to.0 - 1., to.1);
    let points = if (from.1 - to.1).abs() < 1. {
        if tip.0 - from.0 < REACH {
            return;
        }
        vec![from, tip]
    } else {
        // Down the gap before the next span, or in from above when there
        // is no gap to turn in.
        let bend = from.0 + REACH;
        if tip.0 - bend >= 5. {
            vec![from, (bend, from.1), (bend, tip.1), tip]
        } else {
            let edge = if to.1 > from.1 { -1. } else { 1. };
            let land = (to.0 + 7., to.1 + edge * (LANE / 2. - 7.));
            let bend = land.0.max(from.0 + REACH);
            vec![from, (bend, from.1), (bend, land.1)]
        }
    };
    let line = round_corners(&points, 5.);
    if dashed {
        let length: f32 = line
            .windows(2)
            .map(|pair| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1))
            .sum();
        let mut at = 0.;
        while at < length {
            let dash = stretch(&line, at / length, ((at + 3.) / length).min(1.));
            wire_stroke(&dash, 1., color, window);
            at += 6.;
        }
    } else {
        wire_stroke(&line, 1.25, color, window);
    }
    let (Some(&end), Some(&before)) = (points.last(), points.get(points.len() - 2)) else {
        return;
    };
    let (dx, dy) = (end.0 - before.0, end.1 - before.1);
    let far = dx.hypot(dy).max(0.01);
    let (ux, uy) = (dx / far, dy / far);
    let at = |along: f32, across: f32| {
        point(
            px(end.0 + ux * along - uy * across),
            px(end.1 + uy * along + ux * across),
        )
    };
    let mut head = PathBuilder::fill();
    head.move_to(at(0., 0.));
    head.line_to(at(-5., 3.));
    head.line_to(at(-5., -3.));
    head.close();
    if let Ok(head) = head.build() {
        window.paint_path(head, color);
    }
    wire_port(from, paper, color, window);
}

/// A card's corners: 4px rounder than the theme's large radius.
fn card_radius(large: Pixels) -> Pixels {
    large + px(4.)
}

/// How a span is painted: a light tint, a firmer edge, and whether it sits
/// back. On the critical path it is at full strength; off it, at half.
fn span_paint(color: Hsla, on_path: bool) -> (Hsla, Hsla, f32) {
    (
        color.opacity(0.10),
        color.opacity(0.30),
        if on_path { 1. } else { 0.5 },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> Vec<CriticalSpan> {
        vec![
            CriticalSpan::new("plan", "plan", "lead", SpanKind::Llm, 2_000.),
            CriticalSpan::new("search", "search", "research", SpanKind::Tool, 5_000.)
                .after(["plan"]),
            CriticalSpan::new("read", "read", "research", SpanKind::Tool, 1_000.),
            CriticalSpan::new("draft", "draft", "writer", SpanKind::Llm, 3_000.).after(["plan"]),
            CriticalSpan::new("merge", "merge", "lead", SpanKind::Llm, 1_000.)
                .after(["read", "draft"]),
        ]
    }

    fn durations(spans: &[CriticalSpan]) -> Vec<f64> {
        spans.iter().map(|span| span.duration).collect()
    }

    #[test]
    fn spans_wait_for_their_deps_and_their_lane() {
        let spans = run();
        let plan = schedule(&spans, &durations(&spans));
        assert_eq!(plan.starts, vec![0., 2_000., 7_000., 2_000., 8_000.]);
        assert_eq!(plan.end, 9_000.);
        let names: Vec<&str> = plan
            .critical
            .iter()
            .map(|ix| spans[*ix].id.as_ref())
            .collect();
        assert_eq!(names, ["plan", "search", "read", "merge"]);
        assert_eq!(plan.slack[3], 3_000.);
        assert_eq!(plan.slack[1], 0.);
    }

    #[test]
    fn a_what_if_moves_the_end_and_can_switch_the_path() {
        let spans = run();
        let mut what_if = durations(&spans);
        what_if[1] = 1_000.;
        let plan = schedule(&spans, &what_if);
        assert_eq!(plan.end, 6_000.);
        let names: Vec<&str> = plan
            .critical
            .iter()
            .map(|ix| spans[*ix].id.as_ref())
            .collect();
        assert_eq!(names, ["plan", "draft", "merge"]);
    }

    #[test]
    fn a_real_wait_is_kept_and_cycles_are_ignored() {
        let mut spans = run();
        spans[3] = spans[3].clone().start(2_500.);
        spans[0] = spans[0].clone().after(["merge"]);
        let plan = schedule(&spans, &durations(&spans));
        assert_eq!(plan.starts[3], 2_500.);
        assert!(plan.end.is_finite());
    }

    #[test]
    fn keys_walk_lanes_and_times_read_well() {
        let spans = run();
        let plan = schedule(&spans, &durations(&spans));
        let rows = vec![0, 1, 1, 2, 0];
        assert_eq!(step(1, "right", &rows, &plan.starts), Some(2));
        assert_eq!(step(1, "left", &rows, &plan.starts), None);
        assert_eq!(step(0, "down", &rows, &plan.starts), Some(1));
        assert_eq!(step(0, "end", &rows, &plan.starts), Some(4));
        assert_eq!(format_duration(420.), "420 ms");
        assert_eq!(format_duration(3_400.), "3.4 s");
        assert_eq!(format_duration(102_000.), "1m 42s");
    }
}
