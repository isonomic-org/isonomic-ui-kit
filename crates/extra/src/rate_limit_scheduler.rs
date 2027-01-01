// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rate limit scheduler: a forecast of token use against a per-minute limit, over the day's runs.
//!
//! [`RateLimitScheduler`] draws what has been used so far, the forecast for
//! every planned run after now, the picked run on its own and the limit,
//! with a callout at the peak. Under the chart each run is a row with a bar
//! for when it goes, and Spread out moves runs that haven't started so
//! their peaks don't stack up. It works the timing out but never runs
//! anything.
//!
//! Keyboard: the chart is a Tab stop where Left and Right move a cursor by
//! half an hour; each run is a Tab stop where Enter picks it and Left and
//! Right move a picked run half an hour. Escape clears the cursor, then
//! the pick.
//!
//! The module also keeps the call queue model: [`RateLimit`] budgets,
//! [`QueuedCall`]s and [`schedule`], which works out when each call goes.
//! [`RateLimitCard`] is the compact card for those limits: each one a
//! striped level with what is left and when it resets, and a throttled
//! block with the retry countdown and the calls waiting.

mod buckets;

pub use buckets::{
    BucketLevel, RateLimitCard, bucket_count, bucket_level, bucket_words, per_window, waiting_words,
};

use std::rc::Rc;

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, ThemeStyled as _,
    button::Button, h_flex, v_flex,
};
use isonomic_ui::{
    AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div, fill, point,
    prelude::FluentBuilder as _, px, relative, size,
};

use crate::common::{KeyStopExt as _, Tone, dashed_line, resting_shadow, smooth_through};

/// A budget of calls per window, shared by everything that uses it.
#[derive(Debug, Clone, PartialEq)]
pub struct RateLimit {
    /// Identifies it.
    pub id: SharedString,
    /// What it limits, such as a service name.
    pub name: SharedString,
    /// Calls allowed per window.
    pub limit: u32,
    /// How long a window lasts, in seconds.
    pub window_secs: u32,
    /// Calls already spent in this window.
    pub used: u32,
    /// Seconds until this window resets.
    pub resets_in: u32,
    /// Whether the owner has held its calls back.
    pub paused: bool,
    /// For a refilling bucket, how much comes back each second; `None` for
    /// a fixed window that resets all at once.
    pub refill_per_sec: Option<f32>,
}

impl RateLimit {
    /// Create a fresh limit.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        limit: u32,
        window_secs: u32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            limit,
            window_secs: window_secs.max(1),
            used: 0,
            resets_in: window_secs.max(1),
            paused: false,
            refill_per_sec: None,
        }
    }

    /// Make it a refilling bucket holding up to `capacity`, gaining
    /// `per_sec` back every second. Pass what's spent with `spent`; the
    /// reset time is not used.
    pub fn bucket(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        capacity: u32,
        per_sec: f32,
    ) -> Self {
        let per_sec = per_sec.max(0.001);
        let mut limit = Self::new(
            id,
            name,
            capacity,
            (capacity as f32 / per_sec).ceil() as u32,
        );
        limit.refill_per_sec = Some(per_sec);
        limit
    }

    /// Say how much of this window is spent and when it resets.
    pub fn spent(mut self, used: u32, resets_in: u32) -> Self {
        self.used = used;
        self.resets_in = resets_in;
        self
    }

    /// Hold its calls back.
    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }
}

/// A call waiting for room under a limit.
#[derive(Debug, Clone, PartialEq)]
pub struct QueuedCall {
    /// Identifies it.
    pub id: SharedString,
    /// What it does.
    pub label: SharedString,
    /// The limit it spends.
    pub limit: SharedString,
    /// How many calls' worth of budget it needs.
    pub cost: u32,
    /// Who asked for it, if worth saying.
    pub source: Option<SharedString>,
    /// Set when it was turned away and waits to try again.
    pub retry: Option<CallRetry>,
}

/// A call's countdown to trying again after being turned away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallRetry {
    /// Seconds until it tries again.
    pub in_secs: u32,
    /// The whole wait, in seconds, so the countdown can be drawn.
    pub of_secs: u32,
    /// Which try comes next, from 2.
    pub attempt: u32,
}

impl QueuedCall {
    /// Create a call that costs one.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        limit: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            limit: limit.into(),
            cost: 1,
            source: None,
            retry: None,
        }
    }

    /// Say it was turned away and tries again (`attempt`, from 2) in
    /// `in_secs` of an `of_secs` wait.
    pub fn retry(mut self, in_secs: u32, of_secs: u32, attempt: u32) -> Self {
        self.retry = Some(CallRetry {
            in_secs,
            of_secs: of_secs.max(in_secs).max(1),
            attempt: attempt.max(2),
        });
        self
    }

    /// Set how much budget it needs.
    pub fn cost(mut self, cost: u32) -> Self {
        self.cost = cost.max(1);
        self
    }

    /// Say who asked for it.
    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        self.source = Some(source.into());
        self
    }
}

/// When a queued call will go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallTiming {
    /// In this many seconds; zero is now.
    At(u32),
    /// Its limit is paused.
    Held,
    /// It costs more than its limit ever allows, or its limit is unknown.
    Never,
}

/// Work out when each queued call will go, in queue order.
///
/// Calls spend their limit's budget first come, first served. A call that
/// doesn't fit what's left waits for the next reset, when the full budget
/// comes back.
///
/// A refilling bucket instead lets a call wait only until enough has come
/// back. A call counting down to a retry goes no sooner than its retry.
pub fn schedule(limits: &[RateLimit], calls: &[QueuedCall]) -> Vec<CallTiming> {
    struct Budget {
        left: u32,
        at: u32,
        level: f32,
        clock: f32,
    }
    let mut budgets: Vec<Budget> = limits
        .iter()
        .map(|limit| Budget {
            left: limit.limit.saturating_sub(limit.used),
            at: 0,
            level: limit.limit.saturating_sub(limit.used) as f32,
            clock: 0.,
        })
        .collect();
    calls
        .iter()
        .map(|call| {
            let Some(ix) = limits.iter().position(|l| l.id == call.limit) else {
                return CallTiming::Never;
            };
            let limit = &limits[ix];
            if limit.paused {
                return CallTiming::Held;
            }
            if call.cost > limit.limit {
                return CallTiming::Never;
            }
            let budget = &mut budgets[ix];
            let retry = call.retry.map_or(0, |r| r.in_secs);
            if let Some(rate) = limit.refill_per_sec {
                let cost = call.cost as f32;
                if budget.level + 1e-4 < cost {
                    budget.clock += (cost - budget.level) / rate;
                    budget.level = cost;
                }
                budget.level -= cost;
                return CallTiming::At((budget.clock - 1e-4).ceil().max(0.) as u32).later(retry);
            }
            if call.cost > budget.left {
                budget.at = if budget.at == 0 {
                    limit.resets_in
                } else {
                    budget.at + limit.window_secs
                };
                budget.left = limit.limit;
            }
            budget.left -= call.cost;
            CallTiming::At(budget.at).later(retry)
        })
        .collect()
}

impl CallTiming {
    fn later(self, secs: u32) -> Self {
        match self {
            CallTiming::At(at) => CallTiming::At(at.max(secs)),
            other => other,
        }
    }
}

/// How fast a bucket refills, as people say it: "2 a second", "1 every 4s".
pub fn refill_words(per_sec: f32) -> String {
    if per_sec >= 1. {
        let whole = (per_sec * 10.).round() / 10.;
        if whole.fract() == 0. {
            format!("{whole:.0} a second")
        } else {
            format!("{whole:.1} a second")
        }
    } else {
        format!("1 every {}s", (1. / per_sec.max(0.001)).round() as u32)
    }
}

/// Seconds until a bucket is full again; zero when it is.
pub fn bucket_full_in(limit: &RateLimit) -> u32 {
    match limit.refill_per_sec {
        Some(rate) => (limit.used as f32 / rate.max(0.001)).ceil() as u32,
        None => limit.resets_in,
    }
}

/// A retry countdown in words: "Try 2 in 12s".
pub fn retry_words(retry: &CallRetry) -> String {
    match retry.in_secs {
        0 => format!("Try {} now", retry.attempt),
        secs => format!("Try {} {}", retry.attempt, wait_words(secs)),
    }
}

/// Write a wait as people say it: "now", "in 40s", "in 2m 5s".
pub fn wait_words(secs: u32) -> String {
    match secs {
        0 => "now".into(),
        1..=59 => format!("in {secs}s"),
        _ if secs % 60 == 0 => format!("in {}m", secs / 60),
        _ => format!("in {}m {}s", secs / 60, secs % 60),
    }
}

/// A run planned on the day, drawn as its token use over time.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledRun {
    /// Identifies the run.
    pub id: SharedString,
    /// What it is, such as "Lead research".
    pub name: SharedString,
    /// When it starts, in minutes after midnight. May pass midnight.
    pub start: u32,
    /// How long it lasts, in minutes.
    pub length: u32,
    /// Its busiest rate, in thousands of tokens a minute.
    pub peak_k: u32,
    /// Whether it is already going.
    pub running: bool,
}

impl ScheduledRun {
    /// Create a run.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        start: u32,
        length: u32,
        peak_k: u32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            start,
            length: length.max(10),
            peak_k,
            running: false,
        }
    }

    /// Mark the run as already going.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// Its rate at a minute, in thousands of tokens a minute: a quick climb
    /// to its peak, then a long tail.
    pub fn rate_at(&self, minute: f32) -> f32 {
        let t = minute - self.start as f32;
        let length = self.length as f32;
        if t < 0. || t > length {
            return 0.;
        }
        let rise = (length * 0.15).max(10.);
        if t < rise {
            self.peak_k as f32 * (1. - (std::f32::consts::PI * t / rise).cos()) / 2.
        } else {
            self.peak_k as f32 * (-(t - rise) / (length * 0.22)).exp()
        }
    }

    /// Every token it spends, in thousands.
    pub fn tokens_k(&self) -> f32 {
        (self.start..self.start + self.length)
            .map(|m| self.rate_at(m as f32 + 0.5))
            .sum()
    }
}

/// The combined rate of all runs at a minute, in thousands of tokens a minute.
pub fn rate_at(runs: &[ScheduledRun], minute: f32) -> f32 {
    runs.iter().map(|run| run.rate_at(minute)).sum()
}

/// The busiest minute from `from` to `to` and its rate.
pub fn peak(runs: &[ScheduledRun], from: u32, to: u32) -> (u32, f32) {
    (from..=to)
        .map(|m| (m, rate_at(runs, m as f32)))
        .fold(
            (from, 0.),
            |best, now| if now.1 > best.1 { now } else { best },
        )
}

/// Move runs that haven't started so the combined rate stays under most of
/// the limit: each, in start order, goes to the first half hour from its
/// start, before `to`, where the peak so far stays below 80% of `limit_k`,
/// or else wherever the peak is lowest. Running runs stay put.
pub fn spread_out(runs: &[ScheduledRun], limit_k: u32, to: u32) -> Vec<ScheduledRun> {
    let mut order: Vec<usize> = (0..runs.len()).collect();
    order.sort_by_key(|&ix| (!runs[ix].running, runs[ix].start));
    let mut placed: Vec<ScheduledRun> = Vec::new();
    let mut out = runs.to_vec();
    let target = limit_k as f32 * 0.8;
    for ix in order {
        let run = &runs[ix];
        if run.running {
            placed.push(run.clone());
            continue;
        }
        let last = to.saturating_sub(run.length / 2).max(run.start);
        let mut best = (run.start, f32::MAX);
        let mut start = run.start;
        while start <= last {
            let mut trial = placed.clone();
            let mut moved = run.clone();
            moved.start = start;
            trial.push(moved);
            let (_, high) = peak(&trial, start, start + run.length);
            if high <= target {
                best = (start, high);
                break;
            }
            if high < best.1 {
                best = (start, high);
            }
            start += 30;
        }
        out[ix].start = best.0;
        placed.push(out[ix].clone());
    }
    out
}

/// Write minutes after midnight as a clock time: "16:24".
pub fn clock(minute: u32) -> String {
    let minute = minute % (24 * 60);
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// Write thousands of tokens briefly: "91k", "41M".
pub fn tokens_words(k: f32) -> String {
    if k >= 1000. {
        let m = k / 1000.;
        if m >= 10. {
            format!("{m:.0}M")
        } else {
            format!("{m:.1}M")
        }
    } else {
        format!("{:.0}k", k)
    }
}

type PickHandler = Rc<dyn Fn(Option<&SharedString>, &mut Window, &mut App)>;
type ShiftHandler = Rc<dyn Fn(&SharedString, u32, &mut Window, &mut App)>;
type SpreadHandler = Rc<dyn Fn(Vec<ScheduledRun>, &mut Window, &mut App)>;
type AddHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A forecast of token use against a per-minute limit, over the day's runs.
///
/// The chart shows what has been used so far, the forecast for every run
/// after now, the picked run on its own, and the limit. Under it each run
/// is a row with a bar for when it goes. Spread out moves runs so their
/// peaks don't stack up.
///
/// Keyboard: the chart is a Tab stop where Left and Right move a cursor by
/// half an hour and Escape clears it. Each run is a Tab stop; Enter picks
/// it, Left and Right move a picked run half an hour, and Escape unpicks.
#[derive(IntoElement)]
pub struct RateLimitScheduler {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    limit_k: u32,
    runs: Vec<ScheduledRun>,
    from: u32,
    to: u32,
    now: u32,
    history: Vec<(u32, u32)>,
    markers: Vec<(u32, SharedString)>,
    picked: Option<SharedString>,
    pace: Option<i32>,
    on_pick: Option<PickHandler>,
    on_shift: Option<ShiftHandler>,
    on_spread: Option<SpreadHandler>,
    on_add: Option<AddHandler>,
}

impl RateLimitScheduler {
    /// Create a forecast for runs against a limit, in thousands of tokens a minute.
    pub fn new(id: impl Into<ElementId>, limit_k: u32, runs: Vec<ScheduledRun>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Rate limit".into(),
            limit_k: limit_k.max(1),
            runs,
            from: 6 * 60,
            to: 29 * 60,
            now: 6 * 60,
            history: Vec::new(),
            markers: Vec::new(),
            picked: None,
            pace: None,
            on_pick: None,
            on_shift: None,
            on_spread: None,
            on_add: None,
        }
    }

    /// Set the heading. "Rate limit" by default.
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// The stretch of time shown, in minutes after midnight; `to` may pass
    /// midnight. 06:00 to 05:00 the next day by default.
    pub fn span(mut self, from: u32, to: u32) -> Self {
        self.from = from;
        self.to = to.max(from + 60);
        self
    }

    /// The time now, in minutes after midnight.
    pub fn now(mut self, minute: u32) -> Self {
        self.now = minute;
        self
    }

    /// What was used before now: minutes and thousands of tokens a minute.
    pub fn history(mut self, points: Vec<(u32, u32)>) -> Self {
        self.history = points;
        self
    }

    /// Mark a time on the chart, such as a nightly batch.
    pub fn marker(mut self, minute: u32, label: impl Into<SharedString>) -> Self {
        self.markers.push((minute, label.into()));
        self
    }

    /// Show this run picked: its own curve on the chart and its row lit.
    pub fn picked(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.picked = id.map(Into::into);
        self
    }

    /// How far today runs above (or below) plan, in percent, to forecast the peak at that pace.
    pub fn pace(mut self, percent: i32) -> Self {
        self.pace = Some(percent);
        self
    }

    /// Run when a run is picked, or the pick is cleared.
    pub fn on_pick(
        mut self,
        handler: impl Fn(Option<&SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }

    /// Run when a run is moved, with its new start.
    pub fn on_shift(
        mut self,
        handler: impl Fn(&SharedString, u32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_shift = Some(Rc::new(handler));
        self
    }

    /// Offer Spread out, run with the runs moved apart.
    pub fn on_spread(
        mut self,
        handler: impl Fn(Vec<ScheduledRun>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_spread = Some(Rc::new(handler));
        self
    }

    /// Offer Add run, run when pressed.
    pub fn on_add(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_add = Some(Rc::new(handler));
        self
    }
}

impl Styled for RateLimitScheduler {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A steady colour for each run, so its row matches it.
fn hue(ix: usize, cx: &App) -> Hsla {
    let theme = cx.theme();
    let palette = [
        theme.info,
        theme.chart_2,
        theme.success,
        theme.danger,
        theme.warning,
    ];
    palette[ix % palette.len()]
}

/// Width of the names column, which the chart's labels share.
const GUTTER: f32 = 180.;
/// Height of the plot.
const PLOT: f32 = 132.;

impl RenderOnce for RateLimitScheduler {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let corner_md = corner::md(cx);
        let corner_sm = corner::sm(cx);
        let corner_full = corner::full(cx);
        let id = self.id.clone();
        let child_id = |name: &str| ElementId::NamedChild(id.clone().into(), name.into());
        let chart_focus = window
            .use_keyed_state((id.clone(), "chart-focus"), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let cursor_state = window.use_keyed_state((id.clone(), "cursor"), cx, |_, _| None::<u32>);
        let cursor = *cursor_state.read(cx);
        let ring = chart_focus.is_focused(window) && window.last_input_was_keyboard();

        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let line = theme.border;
        let fill_color = theme.background;
        let chip = theme.muted;
        let radius_lg = theme.radius_lg;
        let danger = theme.danger;
        let success = Tone::Success.color(cx);
        let success_tint = Tone::Success.tint(cx);
        let danger_tint = Tone::Danger.tint(cx);

        let (from, to, now) = (self.from, self.to, self.now);
        let span = (to - from) as f32;
        let frac = |m: u32| ((m.clamp(from, to) - from) as f32 / span).clamp(0., 1.);
        let limit = self.limit_k as f32;
        let ceiling = limit * 1.12;

        // What lies ahead: the runs from now on.
        let (peak_at, peak_k) = peak(&self.runs, now.max(from), to);
        let peak_share = (peak_k / limit * 100.).round() as u32;
        let over = peak_k > limit;
        let total_k: f32 = self.runs.iter().map(ScheduledRun::tokens_k).sum();
        let picked_ix = self
            .picked
            .as_ref()
            .and_then(|p| self.runs.iter().position(|r| &r.id == p));

        // Header.
        let status = h_flex()
            .gap_1()
            .h(px(26.))
            .px_2()
            .rounded(corner_md)
            .bg(if over { danger_tint } else { success_tint })
            .text_color(if over { danger } else { success })
            .child(if over {
                format!("Over limit \u{b7} peak {peak_share}%")
            } else {
                format!("Under limit \u{b7} peak {peak_share}%")
            });
        let spread = self.on_spread.clone().map(|handler| {
            let runs = self.runs.clone();
            let (limit_k, to) = (self.limit_k, self.to);
            Button::new(child_id("spread"))
                .outline()
                .small()
                .icon(Icon::new(CatalogIcon::ChartLine))
                .label("Spread out")
                .on_click(move |_, window, cx| handler(spread_out(&runs, limit_k, to), window, cx))
        });
        let header = h_flex()
            .gap_2()
            .items_start()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(div().text_lg().font_medium().child(self.title.clone()))
                    .child(div().text_color(quiet).child(format!(
                        "{} runs \u{b7} {} tokens \u{b7} {}k / min",
                        self.runs.len(),
                        tokens_words(total_k),
                        self.limit_k
                    ))),
            )
            .child(status)
            .children(spread);

        // Labels over the chart: now and the markers.
        let mut tops: Vec<(u32, String, bool)> = vec![(now, format!("Now {}", clock(now)), true)];
        tops.extend(
            self.markers
                .iter()
                .map(|(m, label)| (*m, format!("{label} {}", clock(*m)), false)),
        );
        let top_labels = div().relative().h(px(18.)).ml(px(GUTTER)).children(
            tops.iter()
                .filter(|(m, _, _)| (from..=to).contains(m))
                .map(|(m, label, _)| {
                    div()
                        .absolute()
                        .top_0()
                        .left(relative(frac(*m)))
                        .ml(px(-80.))
                        .w(px(160.))
                        .text_center()
                        .text_caption()
                        .text_color(quiet)
                        .child(label.clone())
                }),
        );

        // The plot.
        let runs = self.runs.clone();
        let picked_run = picked_ix.map(|ix| self.runs[ix].clone());
        let picked_hue = picked_ix.map_or(ink, |ix| hue(ix, cx));
        let history = self.history.clone();
        let plot = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let w = f32::from(bounds.size.width);
                let h = f32::from(bounds.size.height);
                let origin = bounds.origin;
                let x = |m: f32| ((m - from as f32) / span).clamp(0., 1.) * w;
                let y = |k: f32| h - (k / ceiling).min(1.) * (h - 4.);
                // The limit, and four fifths of it.
                dashed_line(origin, (0., y(limit)), (w, y(limit)), danger, window);
                dashed_line(
                    origin,
                    (0., y(limit * 0.8)),
                    (w, y(limit * 0.8)),
                    line,
                    window,
                );
                let at = |(px_, py): (f32, f32)| origin + point(px(px_), px(py));
                // What was used before now.
                if history.len() >= 2 {
                    let points: Vec<(f32, f32)> = history
                        .iter()
                        .map(|&(m, k)| (x(m as f32), y(k as f32)))
                        .collect();
                    let mut edge = PathBuilder::stroke(px(1.5));
                    edge.move_to(at(points[0]));
                    smooth_through(&points, origin, &mut edge);
                    if let Ok(path) = edge.build() {
                        window.paint_path(path, quiet);
                    }
                }
                // The forecast from now: a faint area and a dashed edge.
                let step = 5;
                let start = now.max(from);
                let forecast: Vec<(f32, f32)> = (start..=to)
                    .step_by(step)
                    .map(|m| (x(m as f32), y(rate_at(&runs, m as f32))))
                    .collect();
                if forecast.len() >= 2 {
                    let mut area = PathBuilder::fill();
                    area.move_to(at((forecast[0].0, h)));
                    for &p in &forecast {
                        area.line_to(at(p));
                    }
                    area.line_to(at((forecast[forecast.len() - 1].0, h)));
                    area.close();
                    if let Ok(path) = area.build() {
                        window.paint_path(path, quiet.opacity(0.06));
                    }
                    for (i, pair) in forecast.windows(2).enumerate() {
                        if i % 2 == 0 {
                            let mut dash = PathBuilder::stroke(px(1.2));
                            dash.move_to(at(pair[0]));
                            dash.line_to(at(pair[1]));
                            if let Ok(path) = dash.build() {
                                window.paint_path(path, quiet.opacity(0.7));
                            }
                        }
                    }
                }
                // The picked run on its own.
                if let Some(run) = &picked_run {
                    let points: Vec<(f32, f32)> = (from..=to)
                        .step_by(step)
                        .map(|m| (x(m as f32), y(run.rate_at(m as f32))))
                        .collect();
                    let mut area = PathBuilder::fill();
                    area.move_to(at((points[0].0, h)));
                    for &p in &points {
                        area.line_to(at(p));
                    }
                    area.line_to(at((points[points.len() - 1].0, h)));
                    area.close();
                    if let Ok(path) = area.build() {
                        window.paint_path(path, picked_hue.opacity(0.1));
                    }
                    let mut edge = PathBuilder::stroke(px(1.8));
                    edge.move_to(at(points[0]));
                    for &p in &points[1..] {
                        edge.line_to(at(p));
                    }
                    if let Ok(path) = edge.build() {
                        window.paint_path(path, picked_hue);
                    }
                }
                // The cursor.
                if let Some(m) = cursor {
                    window.paint_quad(fill(
                        Bounds::new(at((x(m as f32) - 0.5, 0.)), size(px(1.), px(h))),
                        ink.opacity(0.35),
                    ));
                }
            },
        )
        .absolute()
        .inset_0();

        // The callout: the cursor's reading, or else the peak.
        let (call_at, call_k, call_text) = match cursor {
            Some(m) => {
                let k = rate_at(&self.runs, m as f32);
                (m, k, format!("{} \u{b7} {}", tokens_words(k), clock(m)))
            }
            None => (
                peak_at,
                peak_k,
                format!("Peak {} \u{b7} {}", tokens_words(peak_k), clock(peak_at)),
            ),
        };
        let call_y = PLOT - (call_k / ceiling).min(1.) * (PLOT - 4.);
        let callout = div()
            .absolute()
            .left(relative(frac(call_at)))
            .top(px((call_y - 26.).max(-18.)))
            .ml(px(-56.))
            .w(px(112.))
            .flex()
            .justify_center()
            .child(
                div()
                    .px_1p5()
                    .py_0p5()
                    .rounded(corner_sm)
                    .bg(fill_color)
                    .border_1()
                    .border_color(line)
                    .text_caption()
                    .text_color(ink)
                    .whitespace_nowrap()
                    .child(call_text.clone()),
            );

        // Columns over the plot for the pointer, one per half hour.
        let slots = ((to - from) / 30).max(1);
        let columns = h_flex().absolute().inset_0().children((0..slots).map(|ix| {
            let state = cursor_state.clone();
            let minute = from + ix * 30 + 15;
            div()
                .id(child_id(&format!("slot-{ix}")))
                .flex_1()
                .h_full()
                .on_hover(move |hovered, _, cx| {
                    state.update(cx, |cursor, cx| {
                        let next = hovered.then_some(minute);
                        if *hovered || *cursor == Some(minute) {
                            *cursor = next;
                            cx.notify();
                        }
                    });
                })
        }));

        let key_focus = chart_focus.clone();
        let key_state = cursor_state;
        let y_label = |k: f32, color: Hsla| {
            div()
                .absolute()
                .right(px(10.))
                .top(px(PLOT - (k / ceiling).min(1.) * (PLOT - 4.) - 8.))
                .text_caption()
                .text_color(color)
                .child(tokens_words(k))
        };
        let chart = h_flex()
            .child(
                div()
                    .relative()
                    .w(px(GUTTER))
                    .h(px(PLOT))
                    .flex_none()
                    .child(y_label(limit, danger))
                    .child(y_label(limit * 0.8, quiet)),
            )
            .child(
                div()
                    .id(child_id("chart"))
                    .track_focus(&chart_focus)
                    .role(Role::Image)
                    .aria_label(format!(
                        "Token rate forecast against a limit of {}k a minute. {call_text}",
                        self.limit_k
                    ))
                    .relative()
                    .flex_1()
                    .h(px(PLOT))
                    .rounded(corner_sm)
                    .when(ring, |this| this.focus_ring_style(window, cx))
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        if !key_focus.is_focused(window) {
                            return;
                        }
                        let current = *key_state.read(cx);
                        let next = match event.keystroke.key.as_str() {
                            "left" => Some(current.map_or(now, |m| m.saturating_sub(30).max(from))),
                            "right" => Some(current.map_or(now, |m| (m + 30).min(to))),
                            "home" => Some(from),
                            "end" => Some(to),
                            "escape" if current.is_some() => None,
                            _ => return,
                        };
                        if next == current {
                            return;
                        }
                        key_state.update(cx, |cursor, cx| {
                            *cursor = next;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    })
                    .child(plot)
                    .child(columns)
                    .child(callout),
            );

        // Hours under the chart.
        let tick_every = 180;
        let first_tick = from.div_ceil(60) * 60;
        let ticks: Vec<u32> = (first_tick..to).step_by(tick_every).collect();
        let hours = div()
            .relative()
            .h(px(18.))
            .ml(px(GUTTER))
            .children(ticks.iter().map(|&m| {
                div()
                    .absolute()
                    .top_0()
                    .left(relative(frac(m)))
                    .ml(px(-20.))
                    .w(px(40.))
                    .text_center()
                    .text_caption()
                    .text_color(quiet)
                    .child(clock(m))
            }));

        // The runs.
        let rows: Vec<AnyElement> = self
            .runs
            .iter()
            .enumerate()
            .map(|(ix, run)| {
                let color = hue(ix, cx);
                let on = picked_ix == Some(ix);
                let resting = if on {
                    chip
                } else {
                    isonomic_ui::transparent_black()
                };
                let row_fill = crate::common::held_surface(fill_color, resting, cx);
                let bar_fill = if run.running {
                    chip
                } else {
                    color.opacity(if on { 0.22 } else { 0.12 })
                };
                let rid = run.id.clone();
                let on_pick = self.on_pick.clone();
                let on_key_pick = self.on_pick.clone();
                let on_shift = self.on_shift.clone();
                let (start, running) = (run.start, run.running);
                let key_rid = run.id.clone();
                let end = run.start + run.length * 3 / 5;
                let bar_left = frac(run.start);
                let bar_width = (frac(end) - bar_left).max(0.02);
                let dot = move |strong: bool| {
                    div()
                        .size(px(4.))
                        .rounded(corner_full)
                        .bg(color.opacity(if strong { 1. } else { 0.45 }))
                };
                let icon = v_flex()
                    .flex_none()
                    .gap(px(2.))
                    .child(h_flex().gap(px(2.)).child(dot(true)).child(dot(false)))
                    .child(h_flex().gap(px(2.)).child(dot(true)).child(dot(true)));
                h_flex()
                    .id(child_id(&format!("run-{}", run.id)))
                    .h(px(34.))
                    .rounded(corner_md)
                    .cursor_pointer()
                    .map(|this| {
                        if on {
                            this.bg(chip).press_tint_on(chip, cx)
                        } else {
                            this.press_tint(cx)
                        }
                    })
                    .key_stop(cx)
                    .role(Role::Button)
                    .aria_label(format!(
                        "{}, {}, peak {}k",
                        run.name,
                        if running {
                            "running".to_string()
                        } else {
                            format!("starts {}", clock(start))
                        },
                        run.peak_k
                    ))
                    .aria_selected(on)
                    .on_click(move |_, window, cx| {
                        if let Some(handler) = &on_pick {
                            handler(if on { None } else { Some(&rid) }, window, cx);
                        }
                    })
                    .on_key_down(move |event: &KeyDownEvent, window, cx| {
                        let key = event.keystroke.key.as_str();
                        match key {
                            "left" | "right" if on && !running => {
                                let next = if key == "left" {
                                    start.saturating_sub(30).max(from)
                                } else {
                                    (start + 30).min(to)
                                };
                                if let (Some(handler), true) = (&on_shift, next != start) {
                                    handler(&key_rid, next, window, cx);
                                    cx.stop_propagation();
                                }
                            }
                            "escape" if on => {
                                if let Some(handler) = &on_key_pick {
                                    handler(None, window, cx);
                                    cx.stop_propagation();
                                }
                            }
                            _ => {}
                        }
                    })
                    .child(
                        h_flex()
                            .w(px(GUTTER))
                            .flex_none()
                            .gap_2()
                            .pl_2()
                            .child(icon)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(if running { quiet } else { ink })
                                    .child(run.name.clone()),
                            )
                            .child(
                                div()
                                    .w(px(56.))
                                    .flex_none()
                                    .text_color(crate::common::readable(
                                        if on { color } else { quiet },
                                        row_fill,
                                        cx,
                                    ))
                                    .child(if running {
                                        "Running".to_string()
                                    } else {
                                        clock(start)
                                    }),
                            ),
                    )
                    .child(
                        div().relative().flex_1().h(px(18.)).child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left(relative(bar_left))
                                .w(relative(bar_width))
                                .rounded(corner_sm)
                                .border_1()
                                .border_color(if running { line } else { color.opacity(0.45) })
                                .bg(bar_fill)
                                .flex()
                                .items_center()
                                .justify_end()
                                .pr_1p5()
                                .text_caption()
                                .text_color(crate::common::readable(
                                    if running { quiet } else { color },
                                    row_fill.blend(bar_fill),
                                    cx,
                                ))
                                .child(format!("{}k", run.peak_k)),
                        ),
                    )
                    .into_any_element()
            })
            .collect();

        // Lines through the chart and rows: hours, now and the markers.
        let guides = div()
            .absolute()
            .top(px(18.))
            .bottom_0()
            .left(px(GUTTER))
            .right_0()
            .children(ticks.iter().map(|&m| {
                div()
                    .absolute()
                    .top(px(PLOT + 18.))
                    .bottom_0()
                    .left(relative(frac(m)))
                    .w(px(1.))
                    .bg(line.opacity(0.6))
            }))
            .children(tops.iter().filter(|(m, _, _)| (from..=to).contains(m)).map(
                |(m, _, solid)| {
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(relative(frac(*m)))
                        .w(px(1.))
                        .bg(if *solid { ink.opacity(0.55) } else { line })
                },
            ));

        let add = self.on_add.clone().map(|handler| {
            div()
                .id(child_id("add-run"))
                .flex()
                .items_center()
                .gap_2()
                .h(px(30.))
                .px_2()
                .rounded(corner_md)
                .cursor_pointer()
                .press_tint(cx)
                .key_stop(cx)
                .role(Role::Button)
                .aria_label("Add run")
                .text_color(quiet)
                .on_click(move |_, window, cx| handler(window, cx))
                .child(Icon::new(IconName::Plus).xsmall())
                .child("Add run")
        });

        let pace = self.pace.map(|percent| {
            let reach = peak_k * (100 + percent) as f32 / 100.;
            let share = (reach / limit * 100.).round() as u32;
            h_flex()
                .gap_3()
                .flex_wrap()
                .text_color(quiet)
                .child(format!(
                    "Today runs {}% {} plan \u{2013} at this pace the peak reaches",
                    percent.abs(),
                    if percent >= 0 { "above" } else { "below" }
                ))
                .child(
                    div()
                        .text_color(if share > 100 { danger } else { ink })
                        .child(format!("{share}% of the limit at {}", clock(peak_at))),
                )
        });

        let escape_pick = self.on_pick.clone();
        let has_pick = picked_ix.is_some();
        v_flex()
            .id(self.id.clone())
            .w_full()
            .gap_3()
            .p_4()
            .rounded(radius_lg)
            .border_1()
            .border_color(line)
            .bg(fill_color)
            .shadow(resting_shadow(cx))
            .text_body()
            .text_color(ink)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && has_pick {
                    if let Some(handler) = &escape_pick {
                        handler(None, window, cx);
                        cx.stop_propagation();
                    }
                }
            })
            .refine_style(&self.style)
            .child(header)
            .child(
                div()
                    .relative()
                    .child(guides)
                    .child(top_labels)
                    .child(chart)
                    .child(hours)
                    .child(v_flex().gap_0p5().children(rows))
                    .children(add),
            )
            .children(pace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_fill_this_window_then_wait_for_resets() {
        let limits = vec![RateLimit::new("bank", "Bank feed", 3, 60).spent(1, 20)];
        let calls: Vec<_> = (0..5)
            .map(|n| QueuedCall::new(format!("c{n}"), "Fetch", "bank"))
            .collect();
        assert_eq!(
            schedule(&limits, &calls),
            [
                CallTiming::At(0),
                CallTiming::At(0),
                CallTiming::At(20),
                CallTiming::At(20),
                CallTiming::At(20),
            ]
        );
    }

    #[test]
    fn a_costly_call_waits_for_a_whole_window() {
        let limits = vec![RateLimit::new("mail", "Mail", 4, 60).spent(2, 10)];
        let calls = vec![
            QueuedCall::new("a", "Send batch", "mail").cost(3),
            QueuedCall::new("b", "Send batch", "mail").cost(3),
            QueuedCall::new("c", "Huge", "mail").cost(5),
        ];
        assert_eq!(
            schedule(&limits, &calls),
            [CallTiming::At(10), CallTiming::At(70), CallTiming::Never]
        );
    }

    #[test]
    fn paused_and_unknown_limits_hold_calls() {
        let limits = vec![RateLimit::new("a", "A", 5, 60).paused(true)];
        let calls = vec![
            QueuedCall::new("x", "X", "a"),
            QueuedCall::new("y", "Y", "b"),
        ];
        assert_eq!(
            schedule(&limits, &calls),
            [CallTiming::Held, CallTiming::Never]
        );
    }

    #[test]
    fn a_bucket_lets_calls_go_as_it_refills() {
        // Holds 4, 2 used, one back every 2 seconds.
        let limits = vec![RateLimit::bucket("api", "API", 4, 0.5).spent(2, 0)];
        let calls: Vec<_> = (0..5)
            .map(|n| QueuedCall::new(format!("c{n}"), "Call", "api"))
            .collect();
        assert_eq!(
            schedule(&limits, &calls),
            [
                CallTiming::At(0),
                CallTiming::At(0),
                CallTiming::At(2),
                CallTiming::At(4),
                CallTiming::At(6),
            ]
        );
        let costly = vec![QueuedCall::new("big", "Batch", "api").cost(5)];
        assert_eq!(schedule(&limits, &costly), [CallTiming::Never]);
        assert_eq!(bucket_full_in(&limits[0]), 4);
    }

    #[test]
    fn a_retry_goes_no_sooner_than_its_countdown() {
        let limits = vec![RateLimit::new("bank", "Bank", 5, 60).spent(0, 60)];
        let calls = vec![
            QueuedCall::new("a", "A", "bank").retry(12, 30, 2),
            QueuedCall::new("b", "B", "bank"),
        ];
        assert_eq!(
            schedule(&limits, &calls),
            [CallTiming::At(12), CallTiming::At(0)]
        );
        assert_eq!(retry_words(&calls[0].retry.unwrap()), "Try 2 in 12s");
        let now = QueuedCall::new("c", "C", "bank")
            .retry(0, 5, 1)
            .retry
            .unwrap();
        assert_eq!((now.attempt, now.of_secs), (2, 5));
        assert_eq!(retry_words(&now), "Try 2 now");
    }

    #[test]
    fn refills_read_naturally() {
        assert_eq!(refill_words(2.), "2 a second");
        assert_eq!(refill_words(1.5), "1.5 a second");
        assert_eq!(refill_words(0.25), "1 every 4s");
    }

    #[test]
    fn waits_read_naturally() {
        assert_eq!(wait_words(0), "now");
        assert_eq!(wait_words(42), "in 42s");
        assert_eq!(wait_words(120), "in 2m");
        assert_eq!(wait_words(125), "in 2m 5s");
    }

    #[test]
    fn a_run_climbs_to_its_peak_then_tails_off() {
        let run = ScheduledRun::new("r", "Run", 600, 200, 80);
        assert_eq!(run.rate_at(599.), 0.);
        assert!((run.rate_at(630.) - 80.).abs() < 0.01);
        assert!(run.rate_at(700.) < 40.);
        assert_eq!(run.rate_at(801.), 0.);
    }

    #[test]
    fn spreading_out_moves_planned_runs_off_each_other() {
        let runs = vec![
            ScheduledRun::new("a", "A", 600, 200, 70).running(true),
            ScheduledRun::new("b", "B", 600, 200, 70),
        ];
        let (_, before) = peak(&runs, 600, 1200);
        assert!(before > 96.);
        let spread = spread_out(&runs, 120, 1440);
        assert_eq!(spread[0].start, 600);
        assert!(spread[1].start > 600);
        let (_, after) = peak(&spread, 600, 1440);
        assert!(after <= 96.);
    }

    #[test]
    fn clocks_and_tokens_read_briefly() {
        assert_eq!(clock(16 * 60 + 24), "16:24");
        assert_eq!(clock(25 * 60), "01:00");
        assert_eq!(tokens_words(91.4), "91k");
        assert_eq!(tokens_words(41_000.), "41M");
        assert_eq!(tokens_words(1_500.), "1.5M");
    }
}
