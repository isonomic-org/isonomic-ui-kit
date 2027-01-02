// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Agent router: a router agent sorting incoming requests to the agents that
//! handle them.
//!
//! The request being read sits on top, the router under it with how sure it
//! is, and the agents side by side at the bottom, each with its task queue.
//! When a request is sent on, a light runs from the request into the router
//! and on to the agent, and the request drops into that agent's queue. People
//! get no card: a line leaves the router's side with a tag counting what
//! waits for a person. Opening a request shows every agent's score, the
//! reason, and buttons to send it elsewhere.
//!
//! The map is one tab stop: the arrows walk the cards (the request on top,
//! the router, each agent, then the queued requests), Enter or Space opens a
//! request or, on an agent, keeps its requests clear and fades the rest, and
//! Escape closes or clears.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::shimmer::ShimmerText;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Sizable as _, ThemeStyled as _, h_flex, look, v_flex,
};
use isonomic_ui::{
    AnyElement, App, Bounds, Context, ElementId, EventEmitter, FocusHandle, Focusable, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder,
    Pixels, Render, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    canvas, div, point, prelude::FluentBuilder as _, px,
};

use crate::common::{round_corners, wire_port, wire_stroke};

/// How long the light takes for each leg.
const LEG: Duration = Duration::from_millis(520);
const LINK_H: f32 = 28.;
const FORK_H: f32 = 32.;

/// Where a request came in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RouteChannel {
    /// An email.
    #[default]
    Email,
    /// A chat.
    Chat,
    /// A ticket.
    Ticket,
    /// A call.
    Call,
}

impl RouteChannel {
    fn icon(self) -> AssetIcon {
        match self {
            RouteChannel::Email => AssetIcon::Email,
            RouteChannel::Chat => AssetIcon::Chat,
            RouteChannel::Ticket => AssetIcon::Ticket,
            RouteChannel::Call => AssetIcon::Phone,
        }
    }

    fn word(self) -> &'static str {
        match self {
            RouteChannel::Email => "Email",
            RouteChannel::Chat => "Chat",
            RouteChannel::Ticket => "Ticket",
            RouteChannel::Call => "Call",
        }
    }
}

/// Where a request stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RouteStatus {
    /// Waiting to be read.
    #[default]
    New,
    /// The router is reading it.
    Routing,
    /// Sent to an agent.
    Routed,
    /// Sent to a person.
    Escalated,
    /// Handled.
    Done,
}

impl RouteStatus {
    fn word(self) -> &'static str {
        match self {
            RouteStatus::New => "New",
            RouteStatus::Routing => "Routing",
            RouteStatus::Routed => "Routed",
            RouteStatus::Escalated => "Needs a person",
            RouteStatus::Done => "Done",
        }
    }
}

/// The router, or an agent it sends to.
#[derive(Debug, Clone)]
pub struct RouterAgent {
    id: SharedString,
    name: SharedString,
    model: Option<SharedString>,
    activity: Option<SharedString>,
    load: f32,
    color: Option<Hsla>,
    human: bool,
}

impl RouterAgent {
    /// An agent.
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            activity: None,
            load: 0.,
            color: None,
            human: false,
        }
    }

    /// A person: no card, a line off the router's side instead.
    pub fn human(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            human: true,
            ..Self::new(id, name)
        }
    }

    /// The model it runs on.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// What it is doing now.
    pub fn activity(mut self, activity: impl Into<SharedString>) -> Self {
        self.activity = Some(activity.into());
        self
    }

    /// How busy it is, 0 to 1.
    pub fn load(mut self, load: f32) -> Self {
        self.load = load.clamp(0., 1.);
        self
    }

    /// Its color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// The agent's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

/// An incoming request.
#[derive(Debug, Clone)]
pub struct RouteRequest {
    id: SharedString,
    title: SharedString,
    from: SharedString,
    channel: RouteChannel,
    preview: Option<SharedString>,
    status: RouteStatus,
    to: Option<SharedString>,
    confidence: Option<f32>,
    scores: Vec<(SharedString, f32)>,
    reason: Option<SharedString>,
    tags: Vec<SharedString>,
}

impl RouteRequest {
    /// A request with its subject.
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            from: SharedString::default(),
            channel: RouteChannel::Email,
            preview: None,
            status: RouteStatus::New,
            to: None,
            confidence: None,
            scores: Vec::new(),
            reason: None,
            tags: Vec::new(),
        }
    }

    /// Who sent it and how.
    pub fn from(mut self, from: impl Into<SharedString>, channel: RouteChannel) -> Self {
        self.from = from.into();
        self.channel = channel;
        self
    }

    /// The first line of the message.
    pub fn preview(mut self, preview: impl Into<SharedString>) -> Self {
        self.preview = Some(preview.into());
        self
    }

    /// Where it stands.
    pub fn status(mut self, status: RouteStatus) -> Self {
        self.status = status;
        self
    }

    /// Who it went to and how sure the router was, 0 to 1.
    pub fn to(mut self, agent: impl Into<SharedString>, confidence: f32) -> Self {
        self.to = Some(agent.into());
        self.confidence = Some(confidence.clamp(0., 1.));
        self
    }

    /// Every agent's score, 0 to 1.
    pub fn scores(mut self, scores: &[(&str, f32)]) -> Self {
        self.scores = scores
            .iter()
            .map(|(a, s)| (SharedString::from(a.to_string()), s.clamp(0., 1.)))
            .collect();
        self
    }

    /// Why it went where it went.
    pub fn reason(mut self, reason: impl Into<SharedString>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    /// Up to three small tags.
    pub fn tags(mut self, tags: &[&str]) -> Self {
        self.tags = tags
            .iter()
            .take(3)
            .map(|t| SharedString::from(t.to_string()))
            .collect();
        self
    }

    /// The request's id.
    pub fn id(&self) -> &SharedString {
        &self.id
    }
}

/// What the router tells its owner.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentRouterEvent {
    /// A request was opened.
    Select(SharedString),
    /// A person asked to send a request to another agent.
    Reroute(SharedString, SharedString),
}

/// How sure, in words: "94% sure".
pub fn sure_text(confidence: f32) -> String {
    format!("{}% sure", (confidence.clamp(0., 1.) * 100.).round() as u32)
}

/// What a screen reader hears for a request.
pub fn spoken_request(request: &RouteRequest, to_name: Option<&str>) -> String {
    let mut out = request.title.to_string();
    if !request.from.is_empty() {
        out.push_str(", from ");
        out.push_str(&request.from);
    }
    out.push_str(": ");
    out.push_str(request.status.word());
    if let Some(name) = to_name {
        out.push_str(", to ");
        out.push_str(name);
    }
    if let Some(c) = request.confidence {
        out.push_str(", ");
        out.push_str(&sure_text(c));
    }
    out
}

/// A point along a polyline, `t` from 0 to 1 over its whole length.
pub fn along(points: &[(f32, f32)], t: f32) -> Option<(f32, f32)> {
    let first = *points.first()?;
    let lengths: Vec<f32> = points
        .windows(2)
        .map(|w| ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt())
        .collect();
    let total: f32 = lengths.iter().sum();
    if total <= 0. {
        return Some(first);
    }
    let mut left = t.clamp(0., 1.) * total;
    for (ix, len) in lengths.iter().enumerate() {
        if left <= *len {
            let k = if *len > 0. { left / len } else { 0. };
            let (a, b) = (points[ix], points[ix + 1]);
            return Some((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k));
        }
        left -= len;
    }
    points.last().copied()
}

/// The centre of column `ix` of `n` across `width` with `gap` between.
pub fn column_centre(width: f32, n: usize, gap: f32, ix: usize) -> f32 {
    if n == 0 {
        return width / 2.;
    }
    let w = (width - gap * (n as f32 - 1.)) / n as f32;
    ix as f32 * (w + gap) + w / 2.
}

/// What the map's cursor rests on.
#[derive(Debug, Clone, PartialEq)]
enum Stop {
    Incoming,
    Router,
    Agent(usize),
    Queued(SharedString),
}

/// The light on its way: which request, to which agent column (or the
/// person line), and when it set off.
#[derive(Debug, Clone)]
struct Flight {
    to: Option<usize>,
    started: Instant,
}

impl Flight {
    fn elapsed(&self, cx: &App) -> Duration {
        cx.background_executor()
            .now()
            .saturating_duration_since(self.started)
    }
}

/// A router and the agents it sends requests to.
pub struct AgentRouter {
    id: SharedString,
    title: SharedString,
    router: RouterAgent,
    agents: Vec<RouterAgent>,
    requests: Vec<RouteRequest>,
    open: Option<SharedString>,
    spotlight: Option<usize>,
    cursor: usize,
    flight: Option<Flight>,
    focus: FocusHandle,
    width: Rc<Cell<f32>>,
}

impl EventEmitter<AgentRouterEvent> for AgentRouter {}

impl Focusable for AgentRouter {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl AgentRouter {
    /// A router map with its title.
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        router: RouterAgent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            router,
            agents: Vec::new(),
            requests: Vec::new(),
            open: None,
            spotlight: None,
            cursor: 0,
            flight: None,
            focus: cx.focus_handle().tab_stop(true),
            width: Rc::new(Cell::new(0.)),
        }
    }

    /// The agents and people it sends to.
    pub fn agents(mut self, agents: Vec<RouterAgent>) -> Self {
        self.agents = agents;
        self
    }

    /// The requests, newest first.
    pub fn requests(mut self, requests: Vec<RouteRequest>) -> Self {
        self.requests = requests;
        self
    }

    /// Replace the requests; a request newly sent on runs the light.
    pub fn set_requests(&mut self, requests: Vec<RouteRequest>, cx: &mut Context<Self>) {
        let sent = requests.iter().find(|r| {
            matches!(r.status, RouteStatus::Routed | RouteStatus::Escalated)
                && self
                    .requests
                    .iter()
                    .find(|old| old.id == r.id)
                    .is_none_or(|old| old.status != r.status || old.to != r.to)
        });
        if let Some(sent) = sent
            && !cx.reduce_motion()
        {
            let to = sent.to.as_ref().and_then(|to| self.column_of(to));
            self.flight = Some(Flight {
                to,
                started: cx.background_executor().now(),
            });
        }
        self.requests = requests;
        cx.notify();
    }

    /// Update the router's line, load or model.
    pub fn set_router(&mut self, router: RouterAgent, cx: &mut Context<Self>) {
        self.router = router;
        cx.notify();
    }

    /// The request that is open.
    pub fn opened(&self) -> Option<&SharedString> {
        self.open.as_ref()
    }

    /// The agent whose requests are kept clear.
    pub fn spotlight(&self) -> Option<&SharedString> {
        self.spotlight
            .and_then(|ix| self.cards().get(ix).copied())
            .map(|a| &a.id)
    }

    /// Open a request, or close the open one.
    pub fn open_request(&mut self, id: Option<SharedString>, cx: &mut Context<Self>) {
        if let Some(id) = &id {
            cx.emit(AgentRouterEvent::Select(id.clone()));
        }
        self.open = id;
        cx.notify();
    }

    fn cards(&self) -> Vec<&RouterAgent> {
        self.agents.iter().filter(|a| !a.human).collect()
    }

    fn column_of(&self, agent: &str) -> Option<usize> {
        self.cards().iter().position(|a| a.id.as_ref() == agent)
    }

    fn agent_name(&self, id: &str) -> Option<&SharedString> {
        self.agents
            .iter()
            .find(|a| a.id.as_ref() == id)
            .map(|a| &a.name)
    }

    fn incoming(&self) -> Option<&RouteRequest> {
        self.requests
            .iter()
            .find(|r| r.status == RouteStatus::Routing)
            .or_else(|| self.requests.iter().find(|r| r.status == RouteStatus::New))
    }

    fn queue(&self, agent: &str) -> Vec<&RouteRequest> {
        self.requests
            .iter()
            .filter(|r| {
                r.to.as_deref() == Some(agent)
                    && matches!(r.status, RouteStatus::Routed | RouteStatus::Escalated)
            })
            .collect()
    }

    fn waiting_for_people(&self) -> usize {
        self.requests
            .iter()
            .filter(|r| {
                r.status == RouteStatus::Escalated
                    && r.to
                        .as_ref()
                        .is_some_and(|to| self.agents.iter().any(|a| a.human && &a.id == to))
            })
            .count()
    }

    fn stops(&self) -> Vec<Stop> {
        let mut out = Vec::new();
        if self.incoming().is_some() {
            out.push(Stop::Incoming);
        }
        out.push(Stop::Router);
        let cards = self.cards();
        for ix in 0..cards.len() {
            out.push(Stop::Agent(ix));
        }
        for agent in cards {
            for r in self.queue(&agent.id) {
                out.push(Stop::Queued(r.id.clone()));
            }
        }
        out
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let stops = self.stops();
        let last = stops.len().saturating_sub(1);
        match event.keystroke.key.as_str() {
            "down" | "right" => self.cursor = (self.cursor + 1).min(last),
            "up" | "left" => self.cursor = self.cursor.saturating_sub(1),
            "home" => self.cursor = 0,
            "end" => self.cursor = last,
            "enter" | "space" => match stops.get(self.cursor) {
                Some(Stop::Incoming) => {
                    let id = self.incoming().map(|r| r.id.clone());
                    self.toggle_open(id, cx);
                }
                Some(Stop::Queued(id)) => self.toggle_open(Some(id.clone()), cx),
                Some(Stop::Agent(ix)) => {
                    self.spotlight = if self.spotlight == Some(*ix) {
                        None
                    } else {
                        Some(*ix)
                    };
                }
                _ => return,
            },
            "escape" => {
                if self.open.is_some() {
                    self.open = None;
                } else if self.spotlight.is_some() {
                    self.spotlight = None;
                } else {
                    return;
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn toggle_open(&mut self, id: Option<SharedString>, cx: &mut Context<Self>) {
        if id.is_some() && self.open == id {
            self.open_request(None, cx);
        } else {
            self.open_request(id, cx);
        }
    }

    fn key(&self, part: impl std::fmt::Display) -> ElementId {
        ElementId::Name(format!("ar-{}-{part}", self.id).into())
    }

    fn card_fill(cx: &App) -> Hsla {
        let theme = cx.theme();
        if theme.mode.is_dark() {
            theme.background.blend(isonomic_ui::hsla(0., 0., 1., 0.07))
        } else {
            theme.background
        }
    }

    fn status_colors(cx: &App) -> (Hsla, Hsla) {
        let ink = cx.theme().info;
        let tint = ink.opacity(0.14);
        let surface = Self::card_fill(cx).blend(tint);
        (tint, crate::common::readable(ink, surface, cx))
    }

    fn agent_color(&self, agent: &RouterAgent, ix: usize, cx: &App) -> Hsla {
        let theme = cx.theme();
        agent.color.unwrap_or(match ix % 5 {
            0 => theme.chart_1,
            1 => theme.chart_2,
            2 => theme.chart_3,
            3 => theme.chart_4,
            _ => theme.chart_5,
        })
    }

    fn is_cursor(&self, stop: &Stop, window: &Window) -> bool {
        self.focus.is_focused(window) && self.stops().get(self.cursor) == Some(stop)
    }

    /// A 3x3 mark of small squares in the agent's color.
    fn mark(color: Hsla, cx: &App) -> AnyElement {
        div()
            .size(px(20.))
            .flex_none()
            .rounded(corner::md(cx) * (5. / 6.))
            .bg(color.opacity(0.14))
            .flex()
            .items_center()
            .justify_center()
            .child(v_flex().gap(px(1.5)).children((0..3).map(|r| {
                h_flex().gap(px(1.5)).children((0..3).map(move |c| {
                    div()
                        .size(px(2.5))
                        .rounded(corner::hair(cx) / 2.)
                        .bg(color.opacity(if (r + c) % 2 == 0 { 1. } else { 0.45 }))
                }))
            })))
            .into_any_element()
    }

    /// The last thing a card handed on: a small corner arrow and its title.
    fn last_line(text: impl Into<SharedString>, cx: &App) -> AnyElement {
        h_flex()
            .gap(px(6.))
            .min_w_0()
            .text_caption()
            .text_color(look::ink::subtle(cx))
            .child(
                div()
                    .flex_none()
                    .mb(px(3.))
                    .ml(px(2.))
                    .w(px(6.))
                    .h(px(5.))
                    .border_l_1()
                    .border_b_1()
                    .rounded_bl(corner::xs(cx))
                    .border_color(look::ink::subtle(cx)),
            )
            .child(div().min_w_0().truncate().child(text.into()))
            .into_any_element()
    }

    fn bar(value: f32, color: Hsla, cx: &App) -> AnyElement {
        div()
            .flex_1()
            .h(px(4.))
            .rounded_full_style(cx)
            .bg(look::ink::wash_strong(cx))
            .child(
                div()
                    .h_full()
                    .rounded_full_style(cx)
                    .w(isonomic_ui::relative(value.clamp(0., 1.)))
                    .bg(color),
            )
            .into_any_element()
    }

    fn render_incoming(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(req) = self.incoming() else {
            return div()
                .h(px(56.))
                .flex()
                .items_center()
                .justify_center()
                .text_caption()
                .text_color(look::ink::subtle(cx))
                .child("No new requests")
                .into_any_element();
        };
        let (tint, ink) = Self::status_colors(cx);
        let at = self.is_cursor(&Stop::Incoming, window);
        let id = req.id.clone();
        let routing = req.status == RouteStatus::Routing;
        h_flex()
            .justify_center()
            .child(
                v_flex()
                    .id(self.key("incoming"))
                    .test_support()
                    .role(Role::Button)
                    .aria_label(spoken_request(req, None))
                    .w(px(240.))
                    .max_w_full()
                    .p(px(10.))
                    .gap(px(4.))
                    .rounded(corner::container(cx))
                    .bg(Self::card_fill(cx))
                    .shadow(look::surface::resting(cx))
                    .cursor_pointer()
                    .hover(|s| s.shadow(look::surface::resting_hover(cx)))
                    .active(|s| s.opacity(0.85))
                    .when(at, |d| d.focus_ring_style(window, cx))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.toggle_open(Some(id.clone()), cx)),
                    )
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(
                                Icon::new(req.channel.icon())
                                    .size(px(14.))
                                    .text_color(look::ink::icon(cx)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_body()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look::ink::strong(cx))
                                    .child(req.title.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .px(px(5.))
                                    .rounded(corner::sm(cx))
                                    .bg(tint)
                                    .text_color(ink)
                                    .text_size(px(11.))
                                    .line_height(px(16.))
                                    .child(req.status.word()),
                            ),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_caption()
                            .text_color(look::ink::subtle(cx))
                            .child(format!("{}  ·  {}", req.from, req.channel.word())),
                    )
                    .when_some(req.preview.clone(), |d, p| {
                        d.child(
                            div()
                                .truncate()
                                .text_caption()
                                .text_color(look::ink::muted(cx))
                                .child(p),
                        )
                    })
                    .when(routing, |d| {
                        d.child(
                            div().text_caption().child(
                                ShimmerText::new("Matching an agent").id(self.key("matching")),
                            ),
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_router(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let at = self.is_cursor(&Stop::Router, window);
        let reading = self
            .requests
            .iter()
            .find(|r| r.status == RouteStatus::Routing);
        let last_sent = self
            .requests
            .iter()
            .find(|r| matches!(r.status, RouteStatus::Routed | RouteStatus::Escalated));
        let sure = reading
            .and_then(|r| r.confidence)
            .or_else(|| last_sent.and_then(|r| r.confidence));
        let line = match (reading, &self.router.activity) {
            (Some(r), _) => format!("Reading \u{201c}{}\u{201d}", r.title),
            (None, Some(a)) => a.to_string(),
            (None, None) => "Waiting for requests".into(),
        };
        let people = self.waiting_for_people();
        // The hand-off to a person runs out to the right, when there is room.
        // Someone waiting on a person always shows, even before the width is
        // known.
        let room = (self.width.get() - 240.) / 2.;
        let fits = room >= 110.;
        let has_people = people > 0 || (self.agents.iter().any(|a| a.human) && fits);
        let tail = if fits { (room - 110.).min(320.) } else { 0. };
        let branch = theme.info.opacity(0.5);
        h_flex()
            .justify_center()
            .child(
                v_flex()
                    .id(self.key("router"))
                    .test_support()
                    .role(Role::Group)
                    .aria_label(format!(
                        "{}, {}{}",
                        self.router.name,
                        if reading.is_some() { "routing" } else { "idle" },
                        sure.map(|s| format!(", {}", sure_text(s)))
                            .unwrap_or_default()
                    ))
                    .relative()
                    .w(px(240.))
                    .max_w_full()
                    .p(px(10.))
                    .gap(px(6.))
                    .rounded(corner::container(cx))
                    .bg(Self::card_fill(cx))
                    .shadow(look::surface::resting(cx))
                    .when(at, |d| d.focus_ring_style(window, cx))
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(Self::mark(theme.info, cx))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(13.))
                                            .line_height(px(18.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look::ink::strong(cx))
                                            .child(self.router.name.clone()),
                                    )
                                    .when_some(self.router.model.clone(), |d, m| {
                                        d.child(
                                            div()
                                                .truncate()
                                                .text_size(px(11.))
                                                .line_height(px(14.))
                                                .text_color(look::ink::subtle(cx))
                                                .child(m),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .px(px(5.))
                                    .rounded(corner::sm(cx))
                                    .border_1()
                                    .border_color(look::ink::hairline(cx))
                                    .text_size(px(11.))
                                    .line_height(px(16.))
                                    .text_color(look::ink::subtle(cx))
                                    .child(if reading.is_some() { "Routing" } else { "Idle" }),
                            ),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_caption()
                            .text_color(look::ink::muted(cx))
                            .child(line),
                    )
                    .when_some(sure, |d, s| {
                        d.child(
                            h_flex()
                                .gap(px(8.))
                                .child(Self::bar(s, theme.info, cx))
                                .child(
                                    div()
                                        .flex_none()
                                        .text_size(px(11.))
                                        .line_height(px(16.))
                                        .text_color(look::ink::subtle(cx))
                                        .child(sure_text(s)),
                                ),
                        )
                    })
                    .when_some(last_sent, |d, r| {
                        d.child(Self::last_line(r.title.clone(), cx))
                    })
                    .when(has_people, |d| {
                        let (ink, fill, line) = if people > 0 {
                            (
                                theme.warning,
                                theme.warning.opacity(0.14),
                                theme.warning.opacity(0.6),
                            )
                        } else {
                            (theme.info, theme.info.opacity(0.12), branch)
                        };
                        d.child(
                            h_flex()
                                .absolute()
                                .left_full()
                                .top(px(48.))
                                .ml(px(-3.))
                                .child(
                                    div()
                                        .flex_none()
                                        .size(px(7.))
                                        .rounded_full_style(cx)
                                        .border(px(1.5))
                                        .border_color(line)
                                        .bg(Self::card_fill(cx)),
                                )
                                .child(div().w(px(40.)).h(px(1.5)).bg(line))
                                .child(
                                    div()
                                        .id(self.key("people"))
                                        .test_support()
                                        .role(Role::Status)
                                        .aria_label(if people > 0 {
                                            format!("{people} waiting for a person")
                                        } else {
                                            "Hands off to a person when unsure".to_string()
                                        })
                                        .px(px(6.))
                                        .rounded(corner::sm(cx))
                                        .bg(fill)
                                        .text_color(crate::common::readable(
                                            ink,
                                            theme.background.blend(look::ink::wash(cx)).blend(fill),
                                            cx,
                                        ))
                                        .text_size(px(11.))
                                        .line_height(px(18.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(if people > 0 {
                                            format!("Human {people}")
                                        } else {
                                            "Human".to_string()
                                        }),
                                )
                                .when(tail > 0., |d| {
                                    d.child(div().w(px(tail)).h(px(1.5)).bg(line))
                                }),
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_agent(
        &self,
        ix: usize,
        agent: &RouterAgent,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let color = self.agent_color(agent, ix, cx);
        let at = self.is_cursor(&Stop::Agent(ix), window);
        let queue = self.queue(&agent.id);
        let dim = self.spotlight.is_some_and(|s| s != ix);
        let lit = self
            .flight
            .as_ref()
            .is_some_and(|f| f.to == Some(ix) && f.elapsed(cx) >= LEG * 2);
        let head = v_flex()
            .id(self.key(format!("agent-{}", agent.id)))
            .test_support()
            .role(Role::Button)
            .aria_label(format!(
                "{}, {} in queue{}",
                agent.name,
                queue.len(),
                if self.spotlight == Some(ix) {
                    ", kept clear"
                } else {
                    ""
                }
            ))
            .p(px(10.))
            .gap(px(6.))
            .rounded(corner::container(cx))
            .bg(if lit {
                Self::card_fill(cx).blend(color.opacity(0.16))
            } else {
                Self::card_fill(cx)
            })
            .shadow(look::surface::resting(cx))
            .cursor_pointer()
            .hover(|s| s.shadow(look::surface::resting_hover(cx)))
            .active(|s| s.opacity(0.85))
            .when(at, |d| d.focus_ring_style(window, cx))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.cursor = this
                    .stops()
                    .iter()
                    .position(|s| *s == Stop::Agent(ix))
                    .unwrap_or(this.cursor);
                this.spotlight = if this.spotlight == Some(ix) {
                    None
                } else {
                    Some(ix)
                };
                cx.notify();
            }))
            .child(
                h_flex().gap(px(8.)).child(Self::mark(color, cx)).child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look::ink::strong(cx))
                                .child(agent.name.clone()),
                        )
                        .when_some(agent.model.clone(), |d, m| {
                            d.child(
                                div()
                                    .truncate()
                                    .text_size(px(11.))
                                    .line_height(px(14.))
                                    .text_color(look::ink::subtle(cx))
                                    .child(m),
                            )
                        }),
                ),
            )
            .child(
                div()
                    .truncate()
                    .text_caption()
                    .text_color(look::ink::muted(cx))
                    .child(
                        agent
                            .activity
                            .clone()
                            .unwrap_or_else(|| "Waiting for work".into()),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(Self::bar(agent.load, color, cx))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(look::ink::subtle(cx))
                            .child(format!("{} in queue", queue.len())),
                    ),
            )
            .child(Self::last_line(
                queue
                    .last()
                    .map(|r| r.title.clone())
                    .unwrap_or_else(|| "Nothing yet".into()),
                cx,
            ));
        let items: Vec<AnyElement> = queue
            .iter()
            .map(|r| self.render_queued(r, window, cx))
            .collect();
        let queue_fill = cx
            .theme()
            .background
            .blend(look::ink::wash(cx))
            .blend(look::ink::wash(cx));
        v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(8.))
            .when(dim, |d| d.opacity(0.45))
            .child(head)
            .child(
                v_flex()
                    .p(px(8.))
                    .gap(px(6.))
                    .rounded(corner::container(cx))
                    .bg(look::ink::wash(cx))
                    .child(
                        h_flex()
                            .justify_between()
                            .px(px(2.))
                            .text_caption()
                            .text_color(crate::common::readable(
                                look::ink::subtle(cx),
                                queue_fill,
                                cx,
                            ))
                            .child("Task queue")
                            .child(queue.len().to_string()),
                    )
                    .when(items.is_empty(), |d| {
                        d.child(
                            div()
                                .py(px(12.))
                                .text_center()
                                .text_caption()
                                .text_color(crate::common::readable(
                                    look::ink::faint(cx),
                                    queue_fill,
                                    cx,
                                ))
                                .child("No tasks yet"),
                        )
                    })
                    .children(items),
            )
            .into_any_element()
    }

    fn render_queued(
        &self,
        req: &RouteRequest,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let at = self.is_cursor(&Stop::Queued(req.id.clone()), window);
        let id = req.id.clone();
        let to_name = req
            .to
            .as_deref()
            .and_then(|t| self.agent_name(t))
            .map(|s| s.to_string());
        let open = self.open.as_ref() == Some(&req.id);
        v_flex()
            .child(
                v_flex()
                    .id(self.key(format!("req-{}", req.id)))
                    .test_support()
                    .role(Role::Button)
                    .aria_label(spoken_request(req, to_name.as_deref()))
                    .aria_expanded(open)
                    .p(px(8.))
                    .gap(px(4.))
                    .rounded(corner::lg(cx))
                    .bg(Self::card_fill(cx))
                    .shadow(look::surface::resting(cx))
                    .cursor_pointer()
                    .hover(|s| s.shadow(look::surface::resting_hover(cx)))
                    .active(|s| s.opacity(0.85))
                    .when(at, |d| d.focus_ring_style(window, cx))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.toggle_open(Some(id.clone()), cx)),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(req.title.clone()),
                    )
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(look::ink::subtle(cx))
                            .child(Icon::new(req.channel.icon()).size(px(12.)))
                            .child(div().flex_1().min_w_0().truncate().child(req.from.clone()))
                            .when_some(req.confidence, |d, c| {
                                d.child(format!("{}%", (c * 100.).round() as u32))
                            }),
                    )
                    .when(!req.tags.is_empty(), |d| {
                        d.child(
                            h_flex()
                                .flex_wrap()
                                .gap(px(4.))
                                .children(req.tags.iter().map(|t| {
                                    div()
                                        .px(px(5.))
                                        .rounded(corner::sm(cx))
                                        .bg(look::ink::wash(cx))
                                        .text_size(px(11.))
                                        .line_height(px(16.))
                                        .text_color(look::ink::muted(cx))
                                        .child(t.clone())
                                })),
                        )
                    }),
            )
            .when(open, |d| d.child(self.render_open(req, &theme, cx)))
            .into_any_element()
    }

    fn render_open(
        &self,
        req: &RouteRequest,
        theme: &isonomic_ui::component::Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cards: Vec<(usize, RouterAgent)> = self
            .agents
            .iter()
            .enumerate()
            .map(|(i, a)| (i, a.clone()))
            .collect();
        v_flex()
            .id(self.key(format!("open-{}", req.id)))
            .test_support()
            .role(Role::Dialog)
            .aria_label(format!("Why {} went where it went", req.title))
            .mt(px(6.))
            .p(px(10.))
            .gap(px(8.))
            .rounded(corner::lg(cx))
            .bg(Self::card_fill(cx))
            .shadow(look::surface::floating(cx))
            .text_caption()
            .when_some(req.reason.clone(), |d, r| {
                d.child(div().text_color(look::ink::muted(cx)).child(r))
            })
            .children(req.scores.iter().map(|(agent, score)| {
                let name = self
                    .agent_name(agent)
                    .cloned()
                    .unwrap_or_else(|| agent.clone());
                let chosen = req.to.as_ref() == Some(agent);
                h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(76.))
                            .flex_none()
                            .truncate()
                            .text_color(if chosen {
                                look::ink::strong(cx)
                            } else {
                                look::ink::subtle(cx)
                            })
                            .child(name),
                    )
                    .child(Self::bar(
                        *score,
                        if chosen {
                            theme.info
                        } else {
                            look::ink::faint_mark(cx)
                        },
                        cx,
                    ))
                    .child(
                        div()
                            .w(px(32.))
                            .flex_none()
                            .text_right()
                            .text_color(look::ink::subtle(cx))
                            .child(format!("{}%", (score * 100.).round() as u32)),
                    )
            }))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .children(cards.into_iter().map(|(i, a)| {
                        let rid = req.id.clone();
                        let aid = a.id.clone();
                        let chosen = req.to.as_ref() == Some(&a.id);
                        Button::new(self.key(format!("send-{}-{}", req.id, i)))
                            .xsmall()
                            .when(chosen, |b| b.primary())
                            .when(!chosen, |b| b.outline())
                            .label(a.name.clone())
                            .accessibility_label(if chosen {
                                format!("Sent to {}", a.name)
                            } else {
                                format!("Send to {}", a.name)
                            })
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.emit(AgentRouterEvent::Reroute(rid.clone(), aid.clone()))
                            }))
                    })),
            )
            .into_any_element()
    }

    /// Draw the stub from the request to the router, with the light on its
    /// first leg.
    fn render_link(&self, cx: &App) -> AnyElement {
        let line = cx.theme().info.opacity(0.5);
        let port = cx.theme().background;
        let light = cx.theme().info;
        let t = self
            .flight
            .as_ref()
            .map(|f| f.elapsed(cx).as_secs_f32() / LEG.as_secs_f32())
            .filter(|t| *t < 1.);
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let x = f32::from(bounds.origin.x) + f32::from(bounds.size.width) / 2.;
                let y0 = f32::from(bounds.origin.y);
                let y1 = y0 + f32::from(bounds.size.height);
                wire_stroke(&[(x, y0), (x, y1)], 1.5, line, window);
                wire_port((x, y0), port, line, window);
                if let Some(t) = t {
                    paint_light(bounds, (x, y0 + (y1 - y0) * t), light, window);
                }
            },
        )
        .h(px(LINK_H))
        .w_full()
        .into_any_element()
    }

    /// Draw the fork from the router down to every agent, with the light on
    /// its second leg.
    fn render_fork(&self, gap: f32, cx: &App) -> AnyElement {
        let n = self.cards().len();
        let line = cx.theme().info.opacity(0.5);
        let port = cx.theme().background;
        let light = self
            .flight
            .as_ref()
            .and_then(|f| f.to.map(|to| (to, f.elapsed(cx))))
            .and_then(|(to, e)| {
                let t = (e.as_secs_f32() - LEG.as_secs_f32()) / LEG.as_secs_f32();
                (0. ..1.).contains(&t).then_some((to, t))
            });
        let color = light
            .map(|(to, _)| {
                let cards = self.cards();
                self.agent_color(cards[to], to, cx)
            })
            .unwrap_or(cx.theme().info);
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let w = f32::from(bounds.size.width);
                let ox = f32::from(bounds.origin.x);
                let oy = f32::from(bounds.origin.y);
                let mid = oy + FORK_H / 2.;
                let centre = ox + w / 2.;
                let bottom = oy + FORK_H;
                wire_stroke(&[(centre, oy), (centre, mid)], 1.5, line, window);
                if n > 1 {
                    // The outer branches turn down with soft corners.
                    let a = ox + column_centre(w, n, gap, 0);
                    let b = ox + column_centre(w, n, gap, n - 1);
                    let span = round_corners(&[(a, bottom), (a, mid), (b, mid), (b, bottom)], 8.);
                    wire_stroke(&span, 1.5, line, window);
                    for ix in 1..n - 1 {
                        let x = ox + column_centre(w, n, gap, ix);
                        wire_stroke(&[(x, mid), (x, bottom)], 1.5, line, window);
                    }
                } else {
                    wire_stroke(&[(centre, mid), (centre, bottom)], 1.5, line, window);
                }
                wire_port((centre, oy), port, line, window);
                if let Some((to, t)) = light {
                    let x = ox + column_centre(w, n, gap, to);
                    let path = [(centre, oy), (centre, mid), (x, mid), (x, oy + FORK_H)];
                    if let Some(p) = along(&path, t) {
                        paint_light(bounds, p, color, window);
                    }
                }
            },
        )
        .h(px(FORK_H))
        .w_full()
        .into_any_element()
    }
}

/// A soft dot of light at `at`.
fn paint_light(_bounds: Bounds<Pixels>, at: (f32, f32), color: Hsla, window: &mut Window) {
    for (r, a) in [(7., 0.12), (4.5, 0.3), (2.5, 1.)] {
        let mut path = PathBuilder::fill();
        let steps = 16;
        for i in 0..=steps {
            let ang = i as f32 / steps as f32 * std::f32::consts::TAU;
            let p = point(px(at.0 + r * ang.cos()), px(at.1 + r * ang.sin()));
            if i == 0 {
                path.move_to(p);
            } else {
                path.line_to(p);
            }
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color.opacity(a));
        }
    }
}

impl Render for AgentRouter {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(f) = &self.flight {
            if !cx.reduce_motion() && f.elapsed(cx) < LEG * 3 {
                window.request_animation_frame();
            } else {
                self.flight = None;
            }
        }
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
        self.cursor = self.cursor.min(self.stops().len().saturating_sub(1));
        let gap = 12.;
        let routing = self
            .requests
            .iter()
            .filter(|r| r.status == RouteStatus::Routing)
            .count();
        let routed = self
            .requests
            .iter()
            .filter(|r| matches!(r.status, RouteStatus::Routed | RouteStatus::Escalated))
            .count();
        let cards: Vec<RouterAgent> = self.cards().into_iter().cloned().collect();
        let agent_els: Vec<AnyElement> = cards
            .iter()
            .enumerate()
            .map(|(ix, a)| self.render_agent(ix, a, window, cx))
            .collect();
        let incoming = self.render_incoming(window, cx);
        let router = self.render_router(window, cx);
        v_flex()
            .id(self.key("root"))
            .track_focus(&self.focus)
            .role(Role::Group)
            .aria_label(format!(
                "{}, {routing} routing, {routed} routed",
                self.title
            ))
            .on_key_down(cx.listener(Self::on_key))
            .relative()
            .w_full()
            .p(px(16.))
            .rounded(cx.theme().radius_2xl())
            .bg(look::ink::wash(cx))
            .child(ruler)
            .child(
                h_flex()
                    .justify_between()
                    .pb(px(12.))
                    .child(
                        div()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look::ink::strong(cx))
                            .child(self.title.clone()),
                    )
                    .child(
                        div()
                            .text_caption()
                            .text_color(look::ink::subtle(cx))
                            .child(match (routing, routed) {
                                (0, r) => format!("{r} routed"),
                                (n, r) => format!("{n} routing  ·  {r} routed"),
                            }),
                    ),
            )
            .child(incoming)
            .child(self.render_link(cx))
            .child(router)
            .child(self.render_fork(gap, cx))
            .child(h_flex().items_start().gap(px(gap)).children(agent_els))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[isonomic_ui::test]
    fn a_route_lights_up_on_arrival_and_stops_when_motion_is_reduced(
        cx: &mut isonomic_ui::TestAppContext,
    ) {
        cx.update(isonomic_ui::init);
        let (router, cx) = cx.add_window_view(|window, cx| {
            AgentRouter::new(
                "desk",
                "Desk",
                RouterAgent::new("router", "Router"),
                window,
                cx,
            )
            .agents(vec![RouterAgent::new("billing", "Billing")])
        });
        let routed = |id: &'static str| {
            RouteRequest::new(id, "Refund")
                .status(RouteStatus::Routed)
                .to("billing", 0.95)
        };
        router.update(cx, |router, cx| router.set_requests(vec![routed("a")], cx));
        cx.executor().advance_clock(LEG * 2);
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
            let flight = router.read(cx).flight.as_ref().expect("arrival");
            assert_eq!(flight.to, Some(0));
            assert_eq!(flight.elapsed(cx), LEG * 2);
        });
        cx.executor().advance_clock(LEG);
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
            assert!(router.read(cx).flight.is_none());
        });

        router.update(cx, |router, cx| router.set_requests(vec![routed("b")], cx));
        cx.update(|window, cx| {
            assert!(router.read(cx).flight.is_some());
            for reduced in [true, false] {
                cx.set_reduce_motion(reduced);
                window.refresh();
                window.draw(cx).clear(cx);
                assert!(router.read(cx).flight.is_none());
            }
        });
    }

    #[isonomic_ui::test]
    fn incoming_status_reads_against_the_tinted_card(cx: &mut isonomic_ui::TestAppContext) {
        use crate::contrast_color_picker::contrast_ratio;
        use isonomic_ui::component::{Theme, ThemeMode};

        cx.update(isonomic_ui::component::init);
        for mode in [ThemeMode::Light, ThemeMode::Dark] {
            cx.update(|cx| {
                Theme::change(mode, None, cx);
                let (tint, ink) = AgentRouter::status_colors(cx);
                let surface = AgentRouter::card_fill(cx).blend(tint);
                let ratio = contrast_ratio(ink, surface);
                assert!(ratio >= 4.5, "{mode:?}: {ratio}");
            });
        }
    }

    #[test]
    fn the_light_walks_the_whole_path() {
        let path = [(0., 0.), (0., 10.), (10., 10.)];
        assert_eq!(along(&path, 0.), Some((0., 0.)));
        assert_eq!(along(&path, 0.5), Some((0., 10.)));
        assert_eq!(along(&path, 0.75), Some((5., 10.)));
        assert_eq!(along(&path, 1.), Some((10., 10.)));
        assert_eq!(along(&[], 0.5), None);
    }

    #[test]
    fn columns_share_the_width() {
        assert_eq!(column_centre(320., 3, 10., 0), 50.);
        assert_eq!(column_centre(320., 3, 10., 1), 160.);
        assert_eq!(column_centre(320., 3, 10., 2), 270.);
        assert_eq!(column_centre(100., 0, 10., 0), 50.);
    }

    #[test]
    fn requests_say_where_they_went() {
        let r = RouteRequest::new("r", "Refund for order 12")
            .from("pat@example.com", RouteChannel::Email)
            .status(RouteStatus::Routed)
            .to("billing", 0.94);
        assert_eq!(
            spoken_request(&r, Some("Billing")),
            "Refund for order 12, from pat@example.com: Routed, to Billing, 94% sure"
        );
        assert_eq!(sure_text(0.876), "88% sure");
    }
}
