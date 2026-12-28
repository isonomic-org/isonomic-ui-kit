// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Trace timeline: a run's spans as a folding tree beside bars on a shared time axis, with time, tokens and cost per step.
//!
//! The left side is the span tree: each span indented under the one that
//! started it, foldable. The right side lines each span up as a bar on one
//! time axis, so overlaps and waits show at a glance; running spans reach
//! the live edge. Each bar ends with its duration and cost, over gridlines
//! at round times and, while live, a marker at the present moment. The
//! selected span's figures and share of the whole show underneath.
//!
//! Opt-in extras: a flame graph view (every span a block, stacked by
//! depth, width by time), zooming into one span so the axis spans only its
//! time, with a trail back out, and a breakdown strip that splits the time,
//! tokens or cost of the zoomed span across the steps it started.

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, PressTintExt as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, look,
    tooltip::Tooltip,
    v_flex,
};
use isonomic_ui::{
    App, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{Tone, resting_shadow};
use crate::toggle_button_set::{PressMode, ToggleButtonSet, ToggleItem};

/// One span of a trace.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceSpan {
    /// Identifies it.
    pub id: SharedString,
    /// What it was.
    pub label: SharedString,
    /// When it started, in milliseconds from the start of the run.
    pub start: u32,
    /// When it ended, or `None` while running.
    pub end: Option<u32>,
    /// Tokens it used on its own.
    pub tokens: u32,
    /// What it cost on its own, in hundredths of a cent.
    pub cost: u32,
    /// Whether it failed.
    pub failed: bool,
    /// Spans it started.
    pub children: Vec<TraceSpan>,
}

/// A visible row: the span's id and depth.
pub fn trace_rows<'a>(
    spans: &'a [TraceSpan],
    open: &[SharedString],
) -> Vec<(&'a TraceSpan, usize)> {
    fn walk<'a>(
        spans: &'a [TraceSpan],
        open: &[SharedString],
        depth: usize,
        out: &mut Vec<(&'a TraceSpan, usize)>,
    ) {
        for span in spans {
            out.push((span, depth));
            if open.contains(&span.id) {
                walk(&span.children, open, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(spans, open, 0, &mut out);
    out
}

/// Write milliseconds short: "640 ms", "2.4 s", "1 m 5 s".
pub fn span_time(ms: u32) -> String {
    match ms {
        0..=999 => format!("{ms} ms"),
        1_000..=59_999 => format!("{:.1} s", ms as f32 / 1000.),
        _ => format!("{} m {} s", ms / 60_000, (ms % 60_000) / 1000),
    }
}

/// How the spans are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TraceView {
    /// The span tree beside bars on a time axis.
    #[default]
    Timeline,
    /// Every span a block, stacked by depth, width by time.
    Flame,
}

/// What the breakdown splits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TraceMetric {
    /// Wall time.
    #[default]
    Time,
    /// Tokens used.
    Tokens,
    /// Money spent.
    Cost,
}

fn token_words(tokens: u64) -> String {
    if tokens >= 1000 {
        format!("{:.1}k", tokens as f64 / 1000.)
    } else {
        tokens.to_string()
    }
}

fn cost_words(cost: u64) -> String {
    let cents = cost as f64 / 100.;
    if cents < 100. {
        format!("{cents:.1}\u{a2}")
    } else {
        format!("${:.2}", cents / 100.)
    }
}

fn find<'a>(spans: &'a [TraceSpan], id: &str) -> Option<&'a TraceSpan> {
    spans.iter().find_map(|s| {
        if s.id.as_ref() == id {
            Some(s)
        } else {
            find(&s.children, id)
        }
    })
}

/// The spans from the top of the run down to `id`, outermost first; empty
/// when it is not in the trace.
pub fn span_path<'a>(spans: &'a [TraceSpan], id: &str) -> Vec<&'a TraceSpan> {
    for span in spans {
        if span.id.as_ref() == id {
            return vec![span];
        }
        let mut below = span_path(&span.children, id);
        if !below.is_empty() {
            below.insert(0, span);
            return below;
        }
    }
    Vec::new()
}

/// How much of a stretch of time a set of spans covers, counting overlaps once.
pub fn covered(mut intervals: Vec<(u32, u32)>) -> u32 {
    intervals.sort_unstable();
    let mut total = 0;
    let mut reach: Option<(u32, u32)> = None;
    for (from, to) in intervals {
        match reach {
            Some((start, end)) if from <= end => reach = Some((start, end.max(to))),
            Some((start, end)) => {
                total += end - start;
                reach = Some((from, to));
            }
            None => reach = Some((from, to)),
        }
    }
    total + reach.map_or(0, |(start, end)| end - start)
}

/// One block of the flame graph.
#[derive(Debug, Clone, PartialEq)]
pub struct FlameBlock {
    /// The span it draws.
    pub id: SharedString,
    /// Its row, 0 at the top.
    pub depth: usize,
    /// Where it starts across the axis, 0 to 1.
    pub from: f32,
    /// Where it ends across the axis, 0 to 1.
    pub to: f32,
}

/// Lay out the flame graph of `spans` over the time from `window.0` to
/// `window.1`: blocks clipped to it, those wholly outside left out.
pub fn flame_blocks(spans: &[TraceSpan], window: (u32, u32), now: u32) -> Vec<FlameBlock> {
    fn walk(
        spans: &[TraceSpan],
        window: (u32, u32),
        now: u32,
        depth: usize,
        out: &mut Vec<FlameBlock>,
    ) {
        let (w0, w1) = window;
        let wide = (w1.saturating_sub(w0)).max(1) as f32;
        for span in spans {
            let end = span.end.unwrap_or(now).max(span.start);
            let (from, to) = (span.start.max(w0), end.min(w1));
            if to < from || (to == from && end > span.start) {
                continue;
            }
            out.push(FlameBlock {
                id: span.id.clone(),
                depth,
                from: (from - w0) as f32 / wide,
                to: (to - w0) as f32 / wide,
            });
            walk(&span.children, window, now, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(spans, window, now, 0, &mut out);
    out
}

/// Round times along the axis from `from` to `to`, as fractions of it and
/// their labels: about four steps of 1, 2 or 5 times a power of ten.
pub fn axis_ticks(from: u32, to: u32) -> Vec<(f32, SharedString)> {
    let wide = to.saturating_sub(from).max(1);
    let rough = wide as f64 / 4.;
    let power = 10f64.powf(rough.log10().floor());
    let step = [1., 2., 5., 10.]
        .into_iter()
        .map(|m| m * power)
        .find(|s| *s >= rough)
        .unwrap_or(10. * power)
        .max(1.) as u32;
    let mut at = from.div_ceil(step) * step;
    let mut out = Vec::new();
    while at <= to {
        let label = if step >= 1000 && step % 1000 == 0 {
            format!("{}s", at / 1000)
        } else if step >= 100 && at >= 1000 {
            format!("{:.1}s", at as f32 / 1000.)
        } else {
            format!("{at}ms")
        };
        out.push(((at - from) as f32 / wide as f32, label.into()));
        at += step;
    }
    out
}

/// The time a span's view covers: its own start to end, or to `now` while
/// running.
pub fn zoom_window(span: &TraceSpan, now: u32) -> (u32, u32) {
    let end = span.end.unwrap_or(now).max(span.start + 1);
    (span.start, end)
}

/// Where an arrow key moves the flame graph's cursor from `at`, among the
/// spans under `roots`: left and right to the neighbouring sibling, up to
/// the parent, down to the first child. `None` when the key does not move.
pub fn flame_step(roots: &[TraceSpan], at: Option<&str>, key: &str) -> Option<SharedString> {
    let Some(at) = at.filter(|at| find(roots, at).is_some()) else {
        return match key {
            "left" | "right" | "up" | "down" | "home" => roots.first().map(|s| s.id.clone()),
            _ => None,
        };
    };
    let path = span_path(roots, at);
    let here = path.last()?;
    let siblings: &[TraceSpan] = match path.len() {
        0 | 1 => roots,
        n => &path[n - 2].children,
    };
    let ix = siblings.iter().position(|s| s.id == here.id)?;
    match key {
        "left" => ix.checked_sub(1).map(|ix| siblings[ix].id.clone()),
        "right" => siblings.get(ix + 1).map(|s| s.id.clone()),
        "up" => (path.len() > 1).then(|| path[path.len() - 2].id.clone()),
        "down" => here.children.first().map(|s| s.id.clone()),
        "home" => roots.first().map(|s| s.id.clone()),
        _ => None,
    }
}

/// One part of the breakdown.
#[derive(Debug, Clone, PartialEq)]
pub struct BreakdownPart {
    /// The span it stands for, or `None` for work the parent did itself.
    pub id: Option<SharedString>,
    /// Its name.
    pub label: SharedString,
    /// How much of the metric it holds.
    pub value: u64,
}

/// Split a metric over what `root` started, plus the part it did itself;
/// with no root, over the run's top-level spans. Parts holding nothing are
/// left out.
pub fn breakdown_parts(
    spans: &[TraceSpan],
    root: Option<&TraceSpan>,
    metric: TraceMetric,
    now: u32,
) -> Vec<BreakdownPart> {
    let value = |span: &TraceSpan| -> u64 {
        match metric {
            TraceMetric::Time => (span.end.unwrap_or(now).saturating_sub(span.start)) as u64,
            TraceMetric::Tokens => span.totals().0,
            TraceMetric::Cost => span.totals().1,
        }
    };
    let items = root.map_or(spans, |root| &root.children);
    let mut parts: Vec<BreakdownPart> = items
        .iter()
        .map(|span| BreakdownPart {
            id: Some(span.id.clone()),
            label: span.label.clone(),
            value: value(span),
        })
        .collect();
    if let Some(root) = root {
        let own = match metric {
            TraceMetric::Time => {
                let (from, to) = zoom_window(root, now);
                let inner = root
                    .children
                    .iter()
                    .map(|c| {
                        let end = c.end.unwrap_or(now).clamp(from, to);
                        (c.start.clamp(from, to), end)
                    })
                    .collect();
                (to - from).saturating_sub(covered(inner)) as u64
            }
            TraceMetric::Tokens => root.tokens as u64,
            TraceMetric::Cost => root.cost as u64,
        };
        parts.push(BreakdownPart {
            id: None,
            label: "Own work".into(),
            value: own,
        });
    }
    parts.retain(|part| part.value > 0);
    parts
}

/// Each part's share of the whole, in percent, rounded so they add up to 100.
pub fn breakdown_shares(parts: &[BreakdownPart]) -> Vec<u32> {
    let total: u64 = parts.iter().map(|p| p.value).sum();
    if total == 0 {
        return vec![0; parts.len()];
    }
    let mut shares: Vec<u32> = parts
        .iter()
        .map(|p| (p.value * 100 / total) as u32)
        .collect();
    let mut rest = 100 - shares.iter().sum::<u32>();
    // Hand the rounding leftovers to the largest remainders.
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by_key(|&ix| std::cmp::Reverse((parts[ix].value * 100) % total));
    for ix in order {
        if rest == 0 {
            break;
        }
        shares[ix] += 1;
        rest -= 1;
    }
    shares
}

/// The spoken name of the flame graph: where it is zoomed and which block
/// the cursor is on.
pub fn flame_words(zoom: Option<&TraceSpan>, at: Option<&TraceSpan>, now: u32) -> String {
    let duration = |span: &TraceSpan| {
        span.end
            .map(|e| span_time(e - span.start))
            .unwrap_or_else(|| "running".into())
    };
    let mut words = String::from("Flame graph");
    match zoom {
        Some(zoom) => words.push_str(&format!(", zoomed to {}, {}", zoom.label, duration(zoom))),
        None => words.push_str(&format!(", whole run, {}", span_time(now))),
    }
    if let Some(at) = at {
        words.push_str(&format!(
            ". On {}, {}{}",
            at.label,
            duration(at),
            if at.failed { ", failed" } else { "" }
        ));
    }
    words.push_str(". Arrows move, Enter zooms in, Escape zooms out");
    words
}

type SpanHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type ZoomHandler = Rc<dyn Fn(Option<&SharedString>, &mut Window, &mut App)>;
type ViewHandler = Rc<dyn Fn(TraceView, &mut Window, &mut App)>;
type MetricHandler = Rc<dyn Fn(TraceMetric, &mut Window, &mut App)>;

/// A run's spans on a shared time axis.
#[derive(IntoElement)]
pub struct TraceTimeline {
    id: ElementId,
    style: StyleRefinement,
    title: Option<SharedString>,
    spans: Vec<TraceSpan>,
    now: u32,
    open: Vec<SharedString>,
    selected: Option<SharedString>,
    on_select: Option<SpanHandler>,
    on_toggle: Option<SpanHandler>,
    view: TraceView,
    on_view: Option<ViewHandler>,
    zoom: Option<SharedString>,
    on_zoom: Option<ZoomHandler>,
    breakdown: Option<TraceMetric>,
    on_breakdown: Option<MetricHandler>,
}

const FLAME_ROW: f32 = 24.;

fn depth_color(depth: usize, cx: &App) -> Hsla {
    let theme = cx.theme();
    match depth % 5 {
        0 => theme.chart_1,
        1 => theme.chart_2,
        2 => theme.chart_3,
        3 => theme.chart_4,
        _ => theme.chart_5,
    }
}

mod render;
mod state;

#[cfg(test)]
mod tests;
