// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Model router: how a gateway splits its traffic across models.
//!
//! A flow runs from the gateway on the left into one line per model, each
//! as wide as that model's share, with streaks of light travelling along it
//! as often as it takes traffic. A strategy switch on top (cheaper, balanced,
//! stronger, or whatever the owner names) changes the split; every line,
//! share bar and the blended price per 1K tokens ease to their new values.
//! Under the flow, a table carries the numbers, and a fallback rule names
//! the model that takes over when another fails. The footer says whether
//! the policy on screen is live, has unsaved changes or is deploying, and
//! offers Revert and Deploy.
//!
//! The flow is decoration: the table, the switch and the footer carry every
//! number and state in words.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::motion::transition;
use isonomic_ui::base::{PressableExt as _, TestSupportExt as _};
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use isonomic_ui::component::rolling_number::RollingNumber;
use isonomic_ui::component::spinner::Spinner;
use isonomic_ui::component::switch::Switch;
use isonomic_ui::component::{
    ActiveTheme as _, Disableable as _, Icon, PressTintExt as _, Sizable as _, h_flex, look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, Context, ElementId, EventEmitter, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas, div,
    prelude::FluentBuilder as _, px,
};

use crate::common::{KeyStopExt as _, ease_out, over, wire_port, wire_stroke};

/// Below this width the strategy switch moves under the cost and the table
/// drops its latency column.
const STACKED: f32 = 440.;
/// Below this width the fallback's pickers show a short name.
const TIGHT: f32 = 380.;
/// Height of one model's line in the flow.
const LANE: f32 = 24.;
/// Space over the first lane and under the last.
const LANE_PAD: f32 = 14.;
/// How long a streak takes from the gateway to the model, in seconds.
const STREAK_SECS: f32 = 2.4;

/// One model the gateway routes to.
#[derive(Debug, Clone)]
pub struct RouterModel {
    id: SharedString,
    name: SharedString,
    provider: Option<SharedString>,
    color: Option<Hsla>,
    p95: f32,
    cost: f32,
}

impl RouterModel {
    /// A model with its p95 latency in seconds and its price per 1K tokens.
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        p95: f32,
        cost: f32,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            provider: None,
            color: None,
            p95,
            cost,
        }
    }

    /// Who serves the model, shown on hover.
    pub fn provider(mut self, provider: impl Into<SharedString>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    /// The model's color in the flow and the table.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// The model's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// The model's name.
    pub fn name(&self) -> &SharedString {
        &self.name
    }
}

/// A way of splitting the traffic, by model id.
#[derive(Debug, Clone)]
pub struct RouterStrategy {
    id: SharedString,
    label: SharedString,
    shares: Vec<(SharedString, f32)>,
}

impl RouterStrategy {
    /// A strategy and each model's part of the traffic. Parts are scaled to
    /// add up to the whole; a strategy without any splits evenly.
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        shares: &[(&str, f32)],
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            shares: shares
                .iter()
                .map(|(id, share)| (SharedString::from(id.to_string()), *share))
                .collect(),
        }
    }

    /// The strategy's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

/// The rule for when a model fails.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RouterFallback {
    /// Whether the rule is on.
    pub enabled: bool,
    /// The model that may fail.
    pub from: SharedString,
    /// The model that takes over.
    pub to: SharedString,
}

/// A routing policy: the strategy and the fallback.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RouterPolicy {
    /// The strategy's id.
    pub strategy: SharedString,
    /// The fallback rule.
    pub fallback: RouterFallback,
}

/// What the router asks of its owner.
#[derive(Debug, Clone, PartialEq)]
pub enum ModelRouterEvent {
    /// The strategy or the fallback on screen changed.
    Change(RouterPolicy),
    /// Deploy this policy. Call [`ModelRouter::deployed`] once it is saved,
    /// or [`ModelRouter::deploy_failed`] if it was not.
    Deploy(RouterPolicy),
}

/// Each model's part of the traffic under `strategy`, adding up to 1.
pub fn shares_for(models: &[RouterModel], strategy: Option<&RouterStrategy>) -> Vec<f32> {
    let raw: Vec<f32> = models
        .iter()
        .map(|m| {
            strategy
                .and_then(|s| s.shares.iter().find(|(id, _)| *id == m.id))
                .map_or(0., |(_, share)| share.max(0.))
        })
        .collect();
    let total: f32 = raw.iter().sum();
    if models.is_empty() {
        Vec::new()
    } else if total <= f32::EPSILON {
        vec![1. / models.len() as f32; models.len()]
    } else {
        raw.iter().map(|share| share / total).collect()
    }
}

/// The price per 1K tokens of the whole split.
pub fn blended_cost(models: &[RouterModel], shares: &[f32]) -> f32 {
    // An empty floating-point sum starts at -0.0, which would print as $-0.0000.
    models
        .iter()
        .zip(shares)
        .fold(0., |total, (model, share)| total + model.cost * share)
}

/// A price per 1K tokens, as "$0.0046".
pub fn cost_text(cost: f32) -> String {
    if cost >= 1. {
        format!("${cost:.2}")
    } else {
        format!("${cost:.4}")
    }
}

/// A latency in seconds, as "1.34 s".
pub fn latency_text(seconds: f32) -> String {
    format!("{seconds:.2} s")
}

/// A share, as "42%".
pub fn percent_text(share: f32) -> String {
    format!("{}%", (share * 100.).round() as i32)
}

/// The two models of a fallback rule, by index: names that are missing fall
/// back to the first models, and never the same model twice. `None` when
/// there are fewer than two models.
pub fn fallback_pair(models: &[RouterModel], from: &str, to: &str) -> Option<(usize, usize)> {
    if models.len() < 2 {
        return None;
    }
    let from = models.iter().position(|m| m.id == from).unwrap_or(0);
    let to = models
        .iter()
        .position(|m| m.id == to)
        .filter(|to| *to != from)
        .unwrap_or(if from == 0 { 1 } else { 0 });
    Some((from, to))
}

/// What one route says to a screen reader.
pub fn spoken_route(model: &RouterModel, share: f32) -> String {
    format!(
        "{}, {} of traffic, p95 {:.2} seconds, {} per 1K tokens",
        model.name,
        percent_text(share),
        model.p95,
        cost_text(model.cost)
    )
}

/// The point `t` (0 to 1) of the way along a polyline.
fn along(points: &[(f32, f32)], t: f32) -> Option<(f32, f32)> {
    let lengths: Vec<f32> = points
        .windows(2)
        .map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt())
        .collect();
    let total: f32 = lengths.iter().sum();
    if total <= 0. {
        return points.first().copied();
    }
    let mut left = t.clamp(0., 1.) * total;
    for (w, len) in points.windows(2).zip(&lengths) {
        if left <= *len {
            let k = if *len > 0. { left / len } else { 0. };
            return Some((
                w[0].0 + (w[1].0 - w[0].0) * k,
                w[0].1 + (w[1].1 - w[0].1) * k,
            ));
        }
        left -= len;
    }
    points.last().copied()
}

/// The path of one lane: a shared trunk from the gateway, a curve out to the
/// lane's height, then straight on to the model.
fn lane_path(start: (f32, f32), end: (f32, f32)) -> Vec<(f32, f32)> {
    let w = end.0 - start.0;
    let trunk = start.0 + w * 0.2;
    let bend = start.0 + w * 0.56;
    let mut out = vec![start, (trunk, start.1)];
    let steps = 20;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        // A cubic with both handles flat, so the lane leaves and arrives level.
        let u = 1. - t;
        let x = u * u * u * trunk
            + 3. * u * u * t * (trunk + (bend - trunk) * 0.5)
            + 3. * u * t * t * (trunk + (bend - trunk) * 0.5)
            + t * t * t * bend;
        let y = start.1 + (end.1 - start.1) * (3. * u * t * t + t * t * t);
        out.push((x, y));
    }
    out.push(end);
    out
}

/// How the policy on screen stands against the live one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Live,
    Unsaved,
    Deploying,
}

/// A gateway's traffic split, its strategy and its fallback.
pub struct ModelRouter {
    id: SharedString,
    title: SharedString,
    environment: Option<SharedString>,
    models: Vec<RouterModel>,
    strategies: Vec<RouterStrategy>,
    live: RouterPolicy,
    current: RouterPolicy,
    version: u32,
    deploying: bool,
    hovered: Option<usize>,
    started: Instant,
    width: Rc<Cell<f32>>,
}

impl EventEmitter<ModelRouterEvent> for ModelRouter {}

impl ModelRouter {
    /// A router with its title, which is also its accessible name.
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            environment: None,
            models: Vec::new(),
            strategies: Vec::new(),
            live: RouterPolicy::default(),
            current: RouterPolicy::default(),
            version: 1,
            deploying: false,
            hovered: None,
            started: Instant::now(),
            width: Rc::new(Cell::new(0.)),
        }
    }

    /// Where the policy runs, shown in the header and the footer.
    pub fn environment(mut self, environment: impl Into<SharedString>) -> Self {
        self.environment = Some(environment.into());
        self
    }

    /// The models, top to bottom.
    pub fn models(mut self, models: Vec<RouterModel>) -> Self {
        self.models = models;
        self
    }

    /// The strategies on the switch, in order.
    pub fn strategies(mut self, strategies: Vec<RouterStrategy>) -> Self {
        self.strategies = strategies;
        self
    }

    /// The policy that is live now; the screen starts from it.
    pub fn live(mut self, policy: RouterPolicy) -> Self {
        self.current = policy.clone();
        self.live = policy;
        self
    }

    /// The live policy's version.
    pub fn version(mut self, version: u32) -> Self {
        self.version = version;
        self
    }

    /// The policy on screen.
    pub fn policy(&self) -> &RouterPolicy {
        &self.current
    }

    /// The live policy's version.
    pub fn current_version(&self) -> u32 {
        self.version
    }

    /// Whether the policy on screen differs from the live one.
    pub fn is_dirty(&self) -> bool {
        self.current != self.live
    }

    /// Whether a deploy is under way.
    pub fn is_deploying(&self) -> bool {
        self.deploying
    }

    /// Pick a strategy by id.
    pub fn set_strategy(&mut self, id: impl Into<SharedString>, cx: &mut Context<Self>) {
        let id = id.into();
        if self.deploying || self.current.strategy == id {
            return;
        }
        self.current.strategy = id;
        cx.emit(ModelRouterEvent::Change(self.current.clone()));
        cx.notify();
    }

    /// Change the fallback rule.
    pub fn set_fallback(&mut self, fallback: RouterFallback, cx: &mut Context<Self>) {
        if self.deploying || self.current.fallback == fallback {
            return;
        }
        self.current.fallback = fallback;
        cx.emit(ModelRouterEvent::Change(self.current.clone()));
        cx.notify();
    }

    /// Go back to the live policy.
    pub fn revert(&mut self, cx: &mut Context<Self>) {
        if self.deploying || !self.is_dirty() {
            return;
        }
        self.current = self.live.clone();
        cx.emit(ModelRouterEvent::Change(self.current.clone()));
        cx.notify();
    }

    /// Ask the owner to deploy the policy on screen.
    pub fn deploy(&mut self, cx: &mut Context<Self>) {
        if self.deploying || !self.is_dirty() {
            return;
        }
        self.deploying = true;
        cx.emit(ModelRouterEvent::Deploy(self.current.clone()));
        cx.notify();
    }

    /// The deploy went through: the policy on screen is live, one version up.
    pub fn deployed(&mut self, cx: &mut Context<Self>) {
        if !self.deploying {
            return;
        }
        self.deploying = false;
        self.live = self.current.clone();
        self.version += 1;
        cx.notify();
    }

    /// The deploy did not go through; the changes stay on screen.
    pub fn deploy_failed(&mut self, cx: &mut Context<Self>) {
        self.deploying = false;
        cx.notify();
    }

    fn strategy(&self, id: &str) -> Option<&RouterStrategy> {
        self.strategies
            .iter()
            .find(|s| s.id == id)
            .or(self.strategies.first())
    }

    fn standing(&self) -> Standing {
        if self.deploying {
            Standing::Deploying
        } else if self.is_dirty() {
            Standing::Unsaved
        } else {
            Standing::Live
        }
    }

    fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("mr-{}-{part}", self.id).into())
    }

    fn color(&self, ix: usize, cx: &App) -> Hsla {
        let theme = cx.theme();
        self.models[ix].color.unwrap_or(match ix % 5 {
            0 => theme.chart_1,
            1 => theme.chart_2,
            2 => theme.chart_3,
            3 => theme.chart_4,
            _ => theme.chart_5,
        })
    }

    fn card_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(isonomic_ui::hsla(0., 0., 1., 0.07))
        } else {
            theme.background
        }
    }

    /// How far a model is faded while another is pointed at.
    fn fade(&self, ix: usize) -> f32 {
        match self.hovered {
            Some(h) if h != ix => 0.35,
            _ => 1.,
        }
    }

    fn set_hovered(&mut self, ix: usize, on: bool, cx: &mut Context<Self>) {
        let next = if on {
            Some(ix)
        } else if self.hovered == Some(ix) {
            None
        } else {
            self.hovered
        };
        if next != self.hovered {
            self.hovered = next;
            cx.notify();
        }
    }

    /// A small round mark in the model's color.
    fn mark(color: Hsla, size: f32) -> AnyElement {
        div()
            .size(px(size))
            .flex_none()
            .rounded_full()
            .bg(color.opacity(0.18))
            .flex()
            .items_center()
            .justify_center()
            .child(div().size(px(size * 0.42)).rounded_full().bg(color))
            .into_any_element()
    }

    fn render_header(&self, cx: &App) -> AnyElement {
        h_flex()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_body_large()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look::ink::strong(cx))
                    .child(self.title.clone()),
            )
            .when_some(self.environment.clone(), |this, env| {
                this.child(
                    h_flex()
                        .id(self.key("env"))
                        .flex_shrink_1()
                        .min_w_0()
                        .h(px(24.))
                        .px(px(8.))
                        .gap(px(6.))
                        .rounded(corner::md(cx))
                        .bg(look::ink::wash(cx))
                        .child(
                            div()
                                .size(px(6.))
                                .flex_none()
                                .rounded_full_style(cx)
                                .bg(cx.theme().success),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(13.))
                                .line_height(px(20.))
                                .text_color(look::ink::muted(cx))
                                .child(env.clone()),
                        )
                        .tooltip(move |window, cx| {
                            isonomic_ui::component::tooltip::Tooltip::new(env.clone())
                                .build(window, cx)
                        }),
                )
            })
            .into_any_element()
    }

    fn render_cost(&self, cost: f32, live_cost: f32, cx: &App) -> AnyElement {
        let price = cost_text(cost);
        let caption = if self.is_dirty() {
            let delta = cost - live_cost;
            let sign = if delta < 0. { "−" } else { "+" };
            format!("Blended cost  ·  {sign}{} vs live", cost_text(delta.abs()))
        } else {
            "Blended cost  ·  Live policy".to_string()
        };
        v_flex()
            .id(self.key("cost"))
            .role(Role::Status)
            .aria_label(format!("Blended cost {price} per 1K tokens"))
            .test_support()
            .min_w_0()
            .child(
                div()
                    .text_body()
                    .text_color(look::ink::subtle(cx))
                    .child(caption),
            )
            .child(
                h_flex()
                    .items_baseline()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(22.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(
                                RollingNumber::new(self.key("cost-value"), price)
                                    .line_height(px(30.)),
                            ),
                    )
                    .child(
                        div()
                            .text_body()
                            .text_color(look::ink::subtle(cx))
                            .child("/ 1K tokens"),
                    ),
            )
            .into_any_element()
    }

    fn render_switch(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let selected = self
            .strategies
            .iter()
            .position(|s| s.id == self.current.strategy)
            .unwrap_or(0);
        let ids: Vec<SharedString> = self.strategies.iter().map(|s| s.id.clone()).collect();
        let entity = cx.entity().downgrade();
        let count = ids.len();
        // A single Tab stop follows the current choice. Arrow keys can
        // still focus any of the other radio buttons directly.
        let stops: Vec<FocusHandle> = ids
            .iter()
            .enumerate()
            .map(|(ix, id)| {
                window
                    .use_keyed_state(self.key(format!("strategy-focus-{id}")), cx, |_, cx| {
                        cx.focus_handle()
                    })
                    .read(cx)
                    .clone()
                    .tab_stop(ix == selected)
            })
            .collect();
        let on_fill = look::ink::wash_strong(cx);
        // Plain words, the chosen one on a soft pill; the arrows, Home and
        // End move the choice along.
        h_flex()
            .id(self.key("strategy"))
            .role(Role::RadioGroup)
            .aria_label("Strategy")
            .gap(px(2.))
            .on_key_down({
                let entity = entity.clone();
                let stops = stops.clone();
                move |ev: &KeyDownEvent, window, cx| {
                    if count == 0 {
                        return;
                    }
                    let next = match ev.keystroke.key.as_str() {
                        "left" | "up" => (selected + count - 1) % count,
                        "right" | "down" => (selected + 1) % count,
                        "home" => 0,
                        "end" => count - 1,
                        _ => return,
                    };
                    cx.stop_propagation();
                    if next != selected
                        && let Some(id) = ids.get(next).cloned()
                    {
                        if let Some(stop) = stops.get(next) {
                            stop.focus(window, cx);
                        }
                        _ = entity.update(cx, |this, cx| this.set_strategy(id, cx));
                    }
                }
            })
            .children(self.strategies.iter().enumerate().map(|(ix, s)| {
                let on = ix == selected;
                let id = s.id.clone();
                let entity = entity.clone();
                div()
                    .id(self.key(format!("strategy-{}", s.id)))
                    .when_some(stops.get(ix), |this, stop| this.track_focus(stop))
                    .role(Role::RadioButton)
                    .aria_label(s.label.clone())
                    .aria_toggled(if on {
                        isonomic_ui::Toggled::True
                    } else {
                        isonomic_ui::Toggled::False
                    })
                    .h(px(30.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded(corner::md(cx))
                    .text_body_large()
                    .when(on, |this| {
                        this.bg(on_fill)
                            .text_color(look::ink::strong(cx))
                            .press_tint_on(on_fill, cx)
                    })
                    .when(!on, |this| {
                        this.text_color(look::ink::subtle(cx)).press_tint(cx)
                    })
                    .key_stop_inside(cx)
                    .pressable(true)
                    .on_click(move |_, _, cx| {
                        let id = id.clone();
                        _ = entity.update(cx, |this, cx| this.set_strategy(id, cx));
                    })
                    .child(s.label.clone())
            }))
            .into_any_element()
    }

    fn render_flow(&self, shares: &[f32], cx: &mut Context<Self>) -> AnyElement {
        let n = self.models.len();
        let height = n as f32 * LANE + LANE_PAD * 2.;
        let colors: Vec<Hsla> = (0..n).map(|ix| self.color(ix, cx)).collect();
        let lane_colors = colors.clone();
        let fades: Vec<f32> = (0..n).map(|ix| self.fade(ix)).collect();
        let shares = shares.to_vec();
        let trunk = look::ink::hairline(cx).opacity(1.);
        let port_fill = Self::card_fill(cx);
        let port_ring = look::ink::muted(cx);
        let clock = (!cx.reduce_motion()).then(|| self.started.elapsed().as_secs_f32());
        let flow = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let ox = f32::from(bounds.origin.x);
                let oy = f32::from(bounds.origin.y);
                let w = f32::from(bounds.size.width);
                let start = (ox + 5., oy + height / 2.);
                let end_x = ox + w - 4.;
                wire_stroke(&[start, (start.0 + w * 0.2, start.1)], 1.5, trunk, window);
                for ix in 0..n {
                    let y = oy + LANE_PAD + LANE * (ix as f32 + 0.5);
                    let path = lane_path(start, (end_x, y));
                    let color = colors[ix];
                    let fade = fades[ix];
                    let share = shares[ix];
                    wire_stroke(&path, 2. + share * 9., color.opacity(0.14 * fade), window);
                    wire_stroke(&path, 1.5, color.opacity(0.55 * fade), window);
                    if let Some(clock) = clock {
                        let count = (share * 8.).round().max(1.) as usize;
                        for k in 0..count {
                            let phase = ix as f32 * 0.37 + k as f32 / count as f32;
                            let t = (clock / STREAK_SECS + phase).fract();
                            let glow = (t * std::f32::consts::PI).sin();
                            let pts: Vec<(f32, f32)> = (0..=6)
                                .filter_map(|s| along(&path, (t - 0.09 * s as f32 / 6.).max(0.)))
                                .collect();
                            wire_stroke(&pts, 2.5, color.opacity(0.85 * glow * fade), window);
                        }
                    }
                    wire_port((end_x, y), color.opacity(fade), color.opacity(fade), window);
                }
                wire_port(start, port_fill, port_ring, window);
            },
        )
        .flex_1()
        .h(px(height));
        let labels = v_flex()
            .flex_none()
            .max_w(isonomic_ui::relative(0.45))
            .py(px(LANE_PAD))
            .children(self.models.iter().enumerate().map(|(ix, m)| {
                h_flex()
                    .id(self.key(format!("lane-{}", m.id)))
                    .h(px(LANE))
                    .gap(px(6.))
                    .pl(px(6.))
                    .opacity(self.fade(ix))
                    .on_hover(
                        cx.listener(move |this, on: &bool, _, cx| this.set_hovered(ix, *on, cx)),
                    )
                    .child(Self::mark(lane_colors[ix], 14.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .text_color(look::ink::muted(cx))
                            .child(m.name.clone()),
                    )
                    .when_some(m.provider.clone(), |this, provider| {
                        let tip: SharedString = format!("{} by {provider}", m.name).into();
                        this.tooltip(move |window, cx| {
                            isonomic_ui::component::tooltip::Tooltip::new(tip.clone())
                                .build(window, cx)
                        })
                    })
            }));
        h_flex()
            .w_full()
            .items_start()
            .child(flow)
            .child(labels)
            .into_any_element()
    }

    fn render_table(&self, shares: &[f32], narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let head = |text: &'static str, w: f32, right: bool| {
            div()
                .flex_none()
                .w(px(w))
                .pl(px(12.))
                .when(right, |d| d.text_right())
                .text_size(px(12.))
                .line_height(px(20.))
                .text_color(look::ink::subtle(cx))
                .child(text)
        };
        let cell = |text: String, w: f32| {
            div()
                .flex_none()
                .w(px(w))
                .pl(px(12.))
                .text_right()
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(look::ink::muted(cx))
                .child(text)
        };
        v_flex()
            .id(self.key("table"))
            .role(Role::Table)
            .aria_label(format!("{} routes", self.title))
            .child(
                h_flex()
                    .id(self.key("table-head"))
                    .role(Role::Row)
                    .h(px(28.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_body_large()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child("Routes"),
                    )
                    .child(head("Share", 78., false))
                    .when(!narrow, |this| this.child(head("p95", 60., true)))
                    .child(head("$ / 1K", 68., true)),
            )
            .children(self.models.iter().enumerate().map(|(ix, m)| {
                let share = shares[ix];
                let color = self.color(ix, cx);
                h_flex()
                    .id(self.key(format!("row-{}", m.id)))
                    .test_support()
                    .role(Role::Row)
                    .aria_label(spoken_route(m, share))
                    .h(px(32.))
                    .rounded(corner::md(cx))
                    .opacity(self.fade(ix))
                    .on_hover(
                        cx.listener(move |this, on: &bool, _, cx| this.set_hovered(ix, *on, cx)),
                    )
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(8.))
                            .child(Self::mark(color, 16.))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_body_large()
                                    .text_color(look::ink::strong(cx))
                                    .child(m.name.clone()),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .w(px(78.))
                            .pl(px(12.))
                            .gap(px(8.))
                            .child(
                                div()
                                    .w(px(22.))
                                    .h(px(3.))
                                    .rounded_full_style(cx)
                                    .bg(look::ink::wash_strong(cx))
                                    .child(
                                        div()
                                            .h_full()
                                            .rounded_full_style(cx)
                                            .w(isonomic_ui::relative(share.clamp(0., 1.)))
                                            .bg(color),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(20.))
                                    .text_color(look::ink::muted(cx))
                                    .child(
                                        RollingNumber::new(
                                            self.key(format!("share-text-{}", m.id)),
                                            percent_text(share),
                                        )
                                        .line_height(px(20.)),
                                    ),
                            ),
                    )
                    .when(!narrow, |this| this.child(cell(latency_text(m.p95), 60.)))
                    .child(cell(cost_text(m.cost), 68.))
            }))
            .into_any_element()
    }

    fn render_fallback(&self, tight: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let fb = &self.current.fallback;
        let (from, to) = fallback_pair(&self.models, &fb.from, &fb.to)?;
        let enabled = fb.enabled;
        let entity = cx.entity().downgrade();
        let picker = |side: &'static str, picked: usize, other: usize| {
            let model = &self.models[picked];
            let label: SharedString = if tight {
                model
                    .name
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_string()
                    .into()
            } else {
                model.name.clone()
            };
            let choices: Vec<(SharedString, SharedString)> = self
                .models
                .iter()
                .enumerate()
                .filter(|(ix, _)| *ix != other)
                .map(|(_, m)| (m.id.clone(), m.name.clone()))
                .collect();
            let current = model.id.clone();
            let other_id = self.models[other].id.clone();
            let entity = entity.clone();
            Button::new(self.key(format!("fallback-{side}")))
                .outline()
                .label(label)
                .dropdown_caret(true)
                .disabled(self.deploying)
                .accessibility_label(if side == "from" {
                    format!("When {} fails, choose model", model.name)
                } else {
                    format!("Take over with {}, choose model", model.name)
                })
                .dropdown_menu(move |mut menu, _, _| {
                    for (id, name) in &choices {
                        let id = id.clone();
                        let other_id = other_id.clone();
                        let entity = entity.clone();
                        menu = menu.item(
                            PopupMenuItem::new(name.clone())
                                .checked(id == current)
                                .on_click(move |_, _, cx| {
                                    let id = id.clone();
                                    let other_id = other_id.clone();
                                    _ = entity.update(cx, |this, cx| {
                                        let mut next = this.current.fallback.clone();
                                        if side == "from" {
                                            next.from = id;
                                            next.to = other_id;
                                        } else {
                                            next.to = id;
                                            next.from = other_id;
                                        }
                                        this.set_fallback(next, cx);
                                    });
                                }),
                        );
                    }
                    menu
                })
        };
        let from_btn = picker("from", from, to);
        let to_btn = picker("to", to, from);
        let toggle_entity = entity.clone();
        Some(
            h_flex()
                .id(self.key("fallback"))
                .role(Role::Group)
                .aria_label(if enabled {
                    format!(
                        "Fallback on: when {} fails, {} takes over",
                        self.models[from].name, self.models[to].name
                    )
                } else {
                    "Fallback off".to_string()
                })
                .min_h(px(44.))
                .px(px(10.))
                .gap(px(8.))
                .rounded(corner::container(cx))
                .bg(look::ink::wash(cx))
                .child(
                    Switch::new(self.key("fallback-switch"))
                        .color(cx.theme().info)
                        .checked(enabled)
                        .disabled(self.deploying)
                        .accessibility_label("Fallback")
                        .on_click(move |on: &bool, _, cx| {
                            let on = *on;
                            _ = toggle_entity.update(cx, |this, cx| {
                                let mut next = this.current.fallback.clone();
                                next.enabled = on;
                                if let Some((f, t)) =
                                    fallback_pair(&this.models, &next.from, &next.to)
                                {
                                    next.from = this.models[f].id.clone();
                                    next.to = this.models[t].id.clone();
                                }
                                this.set_fallback(next, cx);
                            });
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_body_large()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look::ink::strong(cx))
                        .child("Fallback"),
                )
                .child(
                    h_flex()
                        .flex_none()
                        .gap(px(2.))
                        .opacity(if enabled { 1. } else { 0.5 })
                        .child(from_btn)
                        .child(
                            Icon::new(AssetIcon::ArrowRight)
                                .size(px(12.))
                                .text_color(look::ink::subtle(cx)),
                        )
                        .child(to_btn),
                )
                .into_any_element(),
        )
    }

    fn render_footer(&self, cx: &mut Context<Self>) -> AnyElement {
        let standing = self.standing();
        let theme = cx.theme();
        let env = self
            .environment
            .clone()
            .map_or(String::new(), |e| format!(" on {e}"));
        let text = match standing {
            Standing::Live => format!("Policy v{}  ·  Live{env}", self.version),
            Standing::Unsaved => format!("Unsaved changes  ·  v{} is live", self.version),
            Standing::Deploying => format!("Deploying v{}{env}", self.version + 1),
        };
        let dot = match standing {
            Standing::Deploying => Spinner::new()
                .arc()
                .xsmall()
                .color(theme.info)
                .into_any_element(),
            _ => div()
                .size(px(6.))
                .flex_none()
                .rounded_full_style(cx)
                .bg(if standing == Standing::Live {
                    theme.success
                } else {
                    theme.warning
                })
                .into_any_element(),
        };
        h_flex()
            .justify_between()
            .gap(px(8.))
            .child(
                h_flex()
                    .id(self.key("standing"))
                    .test_support()
                    .role(Role::Status)
                    .aria_label(text.clone())
                    .min_w_0()
                    .gap(px(8.))
                    .child(dot)
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(look::ink::subtle(cx))
                            .child(text),
                    ),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(6.))
                    .when(standing == Standing::Unsaved, |this| {
                        this.child(
                            Button::new(self.key("revert"))
                                .ghost()
                                .label("Revert")
                                .on_click(cx.listener(|this, _, _, cx| this.revert(cx))),
                        )
                    })
                    .child(
                        Button::new(self.key("deploy"))
                            .primary()
                            .label(if self.deploying {
                                "Deploying"
                            } else {
                                "Deploy policy"
                            })
                            .loading(self.deploying)
                            .disabled(standing != Standing::Unsaved)
                            // Unavailable, it still reads as a filled button.
                            .when(standing != Standing::Unsaved && !self.deploying, |this| {
                                this.bg(cx.theme().primary)
                                    .text_color(cx.theme().primary_foreground)
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.deploy(cx))),
                    ),
            )
            .into_any_element()
    }
}

impl Render for ModelRouter {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let measured = self.width.clone();
        let ruler_entity = cx.entity().downgrade();
        let ruler = canvas(
            |bounds, _, _| f32::from(bounds.size.width),
            move |_, now, window, cx| {
                let before = measured.get();
                measured.set(now);
                if (before - now).abs() > 0.5 {
                    _ = ruler_entity.update(cx, |_, cx| cx.notify());
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let width = self.width.get();
        let stacked = width > 0. && width < STACKED;
        let tight = width > 0. && width < TIGHT;

        let target = shares_for(&self.models, self.strategy(&self.current.strategy));
        let shares: Vec<f32> = self
            .models
            .iter()
            .zip(&target)
            .map(|(m, share)| {
                transition(
                    self.key(format!("share-{}", m.id)),
                    *share,
                    over(420, ease_out()),
                    window,
                    cx,
                )
            })
            .collect();
        let cost = blended_cost(&self.models, &target);
        let live_cost = blended_cost(
            &self.models,
            &shares_for(&self.models, self.strategy(&self.live.strategy)),
        );
        if !self.models.is_empty() && !cx.reduce_motion() {
            window.request_animation_frame();
        }

        let body = if self.models.is_empty() {
            div()
                .py(px(28.))
                .text_center()
                .text_body()
                .text_color(look::ink::subtle(cx))
                .child("No models to route to")
                .into_any_element()
        } else {
            v_flex()
                .gap(px(12.))
                .child(self.render_flow(&shares, cx))
                .child(self.render_table(&shares, stacked, cx))
                .children(self.render_fallback(tight, cx))
                .into_any_element()
        };

        let cost_el = self.render_cost(cost, live_cost, cx);
        let switch = (self.strategies.len() > 1).then(|| self.render_switch(window, cx));
        v_flex()
            .id(self.key("root"))
            .role(Role::Region)
            .aria_label(self.title.clone())
            .relative()
            .w_full()
            .pt(px(16.))
            .px(px(18.))
            .pb(px(14.))
            .gap(px(14.))
            .rounded(cx.theme().radius_2xl())
            .bg(Self::card_fill(cx))
            .shadow(look::surface::resting(cx))
            .child(ruler)
            .child(self.render_header(cx))
            .child(if stacked {
                v_flex()
                    .gap(px(10.))
                    .child(cost_el)
                    .children(switch)
                    .into_any_element()
            } else {
                h_flex()
                    .justify_between()
                    .items_end()
                    .gap(px(12.))
                    .child(cost_el)
                    .children(switch)
                    .into_any_element()
            })
            .child(body)
            .child(self.render_footer(cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn models() -> Vec<RouterModel> {
        vec![
            RouterModel::new("a", "Atlas", 2.1, 0.012),
            RouterModel::new("b", "Brook", 1.3, 0.005),
            RouterModel::new("c", "Cinder", 0.6, 0.001),
        ]
    }

    #[isonomic_ui::test]
    fn tab_and_space_preserve_the_current_strategy(cx: &mut isonomic_ui::TestAppContext) {
        use isonomic_ui::test::TestWindowExt as _;
        cx.update(isonomic_ui::init);
        cx.update(|cx| cx.set_reduce_motion(true));
        let (router, cx) = cx.add_window_view(|window, cx| {
            ModelRouter::new("test", "Model router", window, cx)
                .models(models())
                .strategies(vec![
                    RouterStrategy::new("cost", "Cost", &[("b", 1.)]),
                    RouterStrategy::new("balanced", "Balanced", &[("a", 1.)]),
                    RouterStrategy::new("quality", "Quality", &[("c", 1.)]),
                ])
                .live(RouterPolicy {
                    strategy: "balanced".into(),
                    ..Default::default()
                })
        });
        cx.update(|window, cx| {
            window.render_frame(cx);
            window.focus_next(cx);
            window.render_frame(cx);
            window.press("space", cx);
            assert!(!router.read(cx).is_dirty());
            window.press("right", cx);
            assert_eq!(router.read(cx).policy().strategy.as_ref(), "quality");
            window.press("right", cx);
            assert_eq!(router.read(cx).policy().strategy.as_ref(), "cost");
            window.press("down", cx);
            assert!(!router.read(cx).is_dirty());
        });
    }

    #[test]
    fn shares_scale_to_a_whole_and_split_evenly_without_any() {
        let m = models();
        let s = RouterStrategy::new("x", "X", &[("a", 2.), ("b", 6.), ("missing", 5.)]);
        let shares = shares_for(&m, Some(&s));
        assert_eq!(shares, vec![0.25, 0.75, 0.]);
        let even = shares_for(&m, Some(&RouterStrategy::new("e", "E", &[])));
        assert!(even.iter().all(|s| (s - 1. / 3.).abs() < 1e-6));
        assert!(shares_for(&[], Some(&s)).is_empty());
    }

    #[test]
    fn an_empty_route_has_a_positive_zero_price() {
        let cost = blended_cost(&[], &[]);
        assert!(cost.is_sign_positive());
        assert_eq!(cost_text(cost), "$0.0000");
        assert_eq!(cost_text(blended_cost(&models(), &[])), "$0.0000");
    }

    #[test]
    fn the_blended_cost_weighs_each_price_by_its_share() {
        let m = models();
        let cost = blended_cost(&m, &[0.5, 0.5, 0.]);
        assert!((cost - 0.0085).abs() < 1e-6);
        assert_eq!(cost_text(cost), "$0.0085");
        assert_eq!(cost_text(1.5), "$1.50");
        assert_eq!(latency_text(1.344), "1.34 s");
        assert_eq!(percent_text(0.416), "42%");
    }

    #[test]
    fn a_fallback_never_names_one_model_twice() {
        let m = models();
        assert_eq!(fallback_pair(&m, "b", "c"), Some((1, 2)));
        assert_eq!(fallback_pair(&m, "b", "b"), Some((1, 0)));
        assert_eq!(fallback_pair(&m, "gone", "gone"), Some((0, 1)));
        assert_eq!(fallback_pair(&m[..1], "a", "b"), None);
    }

    #[test]
    fn routes_are_spoken_with_every_number() {
        let m = models();
        assert_eq!(
            spoken_route(&m[1], 0.42),
            "Brook, 42% of traffic, p95 1.30 seconds, $0.0050 per 1K tokens"
        );
    }

    #[test]
    fn lanes_start_level_and_end_at_their_model() {
        let path = lane_path((0., 50.), (200., 10.));
        assert_eq!(path.first(), Some(&(0., 50.)));
        assert_eq!(path.last(), Some(&(200., 10.)));
        assert_eq!(along(&path, 0.), Some((0., 50.)));
        assert_eq!(along(&path, 1.), Some((200., 10.)));
    }
}
