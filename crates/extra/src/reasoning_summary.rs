// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reasoning summary: how an agent spent its time on one answer, in one
//! small card. A bar with a segment per step, the time per kind, the models
//! that took part and the sources it searched.

use std::{collections::HashMap, rc::Rc, time::Instant};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::TestSupportExt as _;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, PressTintExt as _, StyledExt as _, TextRole as _, h_flex,
    tooltip::Tooltip, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, ElementId, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, linear_color_stop,
    linear_gradient, prelude::FluentBuilder as _, px, relative,
};

use crate::common::{panel, pixel_mark};
use isonomic_ui::component::look::ink::wash_strong;

/// How hard a model thought.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Effort {
    Low,
    #[default]
    Medium,
    High,
    Max,
}

impl Effort {
    fn bars(self) -> usize {
        match self {
            Effort::Low => 1,
            Effort::Medium => 2,
            Effort::High => 3,
            Effort::Max => 4,
        }
    }

    fn words(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::Max => "max",
        }
    }
}

/// One step of the reasoning.
#[derive(Clone, Debug)]
pub struct ReasonStep {
    id: SharedString,
    kind: SharedString,
    label: Option<SharedString>,
    model: Option<SharedString>,
    ms: Option<f64>,
    running: bool,
}

impl ReasonStep {
    pub fn new(id: impl Into<SharedString>, kind: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            label: None,
            model: None,
            ms: None,
            running: false,
        }
    }

    /// What it did, in the past tense; the running one in the present.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The id of the model that did it.
    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// How long it took.
    pub fn ms(mut self, ms: f64) -> Self {
        self.ms = Some(ms);
        self
    }

    /// Still going: it counts on its own.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }
}

/// A model that took part.
#[derive(Clone, Debug)]
pub struct ReasonModel {
    id: SharedString,
    name: SharedString,
    effort: Effort,
    role: Option<SharedString>,
    provider: Option<SharedString>,
    tokens_in: Option<f64>,
    tokens_out: Option<f64>,
    cost: Option<f64>,
    note: Option<SharedString>,
}

impl ReasonModel {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            effort: Effort::Medium,
            role: None,
            provider: None,
            tokens_in: None,
            tokens_out: None,
            cost: None,
            note: None,
        }
    }

    pub fn id(&self) -> &SharedString {
        &self.id
    }

    pub fn effort(mut self, effort: Effort) -> Self {
        self.effort = effort;
        self
    }

    /// What it did, e.g. "Researching".
    pub fn role(mut self, role: impl Into<SharedString>) -> Self {
        self.role = Some(role.into());
        self
    }

    /// Who makes it.
    pub fn provider(mut self, provider: impl Into<SharedString>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    /// What it read and wrote.
    pub fn tokens(mut self, input: f64, output: f64) -> Self {
        self.tokens_in = Some(input);
        self.tokens_out = Some(output);
        self
    }

    /// What it cost, in dollars.
    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = Some(cost);
        self
    }

    /// Why it was picked.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }
}

/// A source the agent searched.
#[derive(Clone, Debug)]
pub struct ReasonSource {
    name: SharedString,
    detail: Option<SharedString>,
    href: Option<SharedString>,
}

impl ReasonSource {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            detail: None,
            href: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }
}

/// A kind of step: its name, colour and icon.
#[derive(Clone, Debug)]
pub struct ReasonKind {
    pub label: SharedString,
    pub color: Option<Hsla>,
    pub icon: Option<CatalogIcon>,
}

/// The built-in kinds: name, icon and which palette slot colours them.
fn built_in(kind: &str) -> Option<(&'static str, CatalogIcon, usize)> {
    Some(match kind {
        "search" => ("Searching", CatalogIcon::Search, 5),
        "analyze" => ("Analyzing", CatalogIcon::Analytics, 1),
        "code" => ("Coding", CatalogIcon::Code, 2),
        "test" => ("Testing", CatalogIcon::TestTool, 3),
        "write" => ("Writing", CatalogIcon::Edit, 4),
        "plan" => ("Planning", CatalogIcon::Idea, 0),
        _ => return None,
    })
}

/// "11s", "1m 05s", "2h 00m"; a time that isn't a number counts as 0.
pub fn format_ms(ms: f64) -> String {
    let ms = if ms.is_finite() { ms.max(0.) } else { 0. };
    let s = ms / 1000.;
    if s < 10. && ms > 0. && s.fract() > 0.05 {
        return format!("{s:.1}s");
    }
    let s = s.round() as u64;
    match s {
        0..=59 => format!("{s}s"),
        60..=3599 => format!("{}m {:02}s", s / 60, s % 60),
        _ => format!("{}h {:02}m", s / 3600, (s % 3600) / 60),
    }
}

/// "12,345"; "1.9M" and "48K" for tokens.
pub fn format_count(n: f64, short: bool) -> String {
    let n = if n.is_finite() { n.max(0.) } else { 0. };
    if short && n >= 1_000_000. {
        return format!("{:.1}M", n / 1_000_000.).replace(".0M", "M");
    }
    if short && n >= 10_000. {
        return format!("{}K", (n / 1000.).round());
    }
    let digits = (n.round() as u64).to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Time per kind, in the order kinds first appear.
pub fn per_kind(steps: &[ReasonStep], times: &[f64]) -> Vec<(SharedString, f64)> {
    let mut out: Vec<(SharedString, f64)> = Vec::new();
    for (s, t) in steps.iter().zip(times) {
        match out.iter_mut().find(|(k, _)| *k == s.kind) {
            Some((_, total)) => *total += t,
            None => out.push((s.kind.clone(), *t)),
        }
    }
    out
}

/// One answer's reasoning in a card.
#[derive(IntoElement)]
pub struct ReasoningSummary {
    id: ElementId,
    steps: Vec<ReasonStep>,
    models: Vec<ReasonModel>,
    sources: Vec<ReasonSource>,
    source_count: Option<usize>,
    running: bool,
    estimate: Option<f64>,
    kinds: HashMap<SharedString, ReasonKind>,
    agent: SharedString,
    agent_color: Option<Hsla>,
    default_open: bool,
    style: StyleRefinement,
}

impl ReasoningSummary {
    pub fn new(id: impl Into<ElementId>, steps: impl IntoIterator<Item = ReasonStep>) -> Self {
        Self {
            id: id.into(),
            steps: steps.into_iter().collect(),
            models: Vec::new(),
            sources: Vec::new(),
            source_count: None,
            running: false,
            estimate: None,
            kinds: HashMap::new(),
            agent: "agent".into(),
            agent_color: None,
            default_open: false,
            style: StyleRefinement::default(),
        }
    }

    pub fn models(mut self, models: impl IntoIterator<Item = ReasonModel>) -> Self {
        self.models = models.into_iter().collect();
        self
    }

    /// The sources searched; `count` when there were more than these.
    pub fn sources(
        mut self,
        sources: impl IntoIterator<Item = ReasonSource>,
        count: Option<usize>,
    ) -> Self {
        self.sources = sources.into_iter().collect();
        self.source_count = count;
        self
    }

    /// Still reasoning.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// How long it will likely take, in ms.
    pub fn estimate(mut self, ms: f64) -> Self {
        self.estimate = Some(ms);
        self
    }

    /// A kind of your own, or a change to a built-in one.
    pub fn kind(
        mut self,
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        color: Option<Hsla>,
        icon: Option<CatalogIcon>,
    ) -> Self {
        self.kinds.insert(
            id.into(),
            ReasonKind {
                label: label.into(),
                color,
                icon,
            },
        );
        self
    }

    /// The agent behind it: its id picks its mark.
    pub fn agent(mut self, id: impl Into<SharedString>, color: Option<Hsla>) -> Self {
        self.agent = id.into();
        self.agent_color = color;
        self
    }

    /// Steps open from the start.
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }
}

impl Styled for ReasoningSummary {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lit {
    Kind(usize),
    Model(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Open {
    Model(usize),
    Sources,
    Steps,
}

struct Ui {
    hovered: Option<Lit>,
    kind_at: Option<usize>,
    model_at: Option<usize>,
    open: Option<Open>,
    started: HashMap<SharedString, Instant>,
}

impl RenderOnce for ReasoningSummary {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: &str| ElementId::NamedChild(self.id.clone().into(), name.into());
        let default_open = self.default_open;
        let ui = window.use_keyed_state(part("ui"), cx, move |_, _| Ui {
            hovered: None,
            kind_at: None,
            model_at: None,
            open: default_open.then_some(Open::Steps),
            started: HashMap::new(),
        });
        let still = cx.reduce_motion();

        // A running step counts from when it was first seen.
        let now = Instant::now();
        let mut times: Vec<f64> = Vec::with_capacity(self.steps.len());
        let mut counting = false;
        for s in &self.steps {
            let t = match (s.ms, s.running) {
                (Some(ms), false) => ms,
                (ms, true) => {
                    counting = true;
                    let since = ui.read(cx).started.get(&s.id).copied();
                    let since = match since {
                        Some(at) => at,
                        None => {
                            let id = s.id.clone();
                            ui.update(cx, |ui, _| {
                                ui.started.insert(id, now);
                            });
                            now
                        }
                    };
                    ms.unwrap_or(0.).max(0.) + now.duration_since(since).as_secs_f64() * 1000.
                }
                (None, false) => 0.,
            };
            times.push(if t.is_finite() { t.max(0.) } else { 0. });
        }
        if counting {
            window.request_animation_frame();
        }
        let total: f64 = times.iter().sum();
        let kinds = per_kind(&self.steps, &times);

        let theme = cx.theme().clone();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let palette = [
            theme.blue,
            theme.magenta,
            theme.green,
            theme.yellow,
            theme.cyan,
            theme.red,
        ];
        let agent_color = self.agent_color.unwrap_or(theme.blue);
        let look = |kind: &SharedString| -> (SharedString, Hsla, Option<CatalogIcon>) {
            let own = self.kinds.get(kind);
            let base = built_in(kind);
            let label = own
                .map(|k| k.label.clone())
                .or(base.map(|(l, _, _)| l.into()))
                .unwrap_or(kind.clone());
            let color = own
                .and_then(|k| k.color)
                .or(base.map(|(_, _, slot)| palette[slot]))
                .unwrap_or(quiet);
            let icon = own.and_then(|k| k.icon).or(base.map(|(_, i, _)| i));
            (label, color, icon)
        };
        let model_ix = |id: &Option<SharedString>| {
            id.as_ref()
                .and_then(|id| self.models.iter().position(|m| &m.id == id))
        };
        let model_time: Vec<f64> = (0..self.models.len())
            .map(|m| {
                self.steps
                    .iter()
                    .zip(&times)
                    .filter(|(s, _)| model_ix(&s.model) == Some(m))
                    .map(|(_, t)| t)
                    .sum()
            })
            .collect();
        let model_main_kind: Vec<Option<SharedString>> = (0..self.models.len())
            .map(|m| {
                let mine: Vec<ReasonStep> = self
                    .steps
                    .iter()
                    .filter(|s| model_ix(&s.model) == Some(m))
                    .cloned()
                    .collect();
                let mine_t: Vec<f64> = self
                    .steps
                    .iter()
                    .zip(&times)
                    .filter(|(s, _)| model_ix(&s.model) == Some(m))
                    .map(|(_, t)| *t)
                    .collect();
                per_kind(&mine, &mine_t)
                    .into_iter()
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(k, _)| k)
            })
            .collect();

        let state = ui.read(cx);
        let lit = state
            .hovered
            .or(state.kind_at.map(Lit::Kind))
            .or(state.model_at.map(Lit::Model));
        let open = state.open;
        let kind_at = state.kind_at;
        let model_at = state.model_at;
        let belongs = |s: &ReasonStep| match lit {
            None => true,
            Some(Lit::Kind(k)) => kinds.get(k).is_some_and(|(id, _)| *id == s.kind),
            Some(Lit::Model(m)) => model_ix(&s.model) == Some(m),
        };

        // The bar: a segment per step, room to grow while running, and a
        // grey track for what's probably left.
        let left = self
            .estimate
            .filter(|e| e.is_finite())
            .map(|e| (e - total).max(0.))
            .unwrap_or(if self.running { total * 0.15 } else { 0. });
        let span = (total + left).max(1.);
        let spoken: Vec<String> = kinds
            .iter()
            .map(|(k, t)| format!("{} {}", look(k).0, format_ms(*t)))
            .collect();
        let bar = h_flex()
            .id(part("bar"))
            .role(Role::Image)
            .aria_label(format!("Time per kind: {}", spoken.join(", ")))
            .w_full()
            .h(px(8.))
            .gap(px(2.))
            .children(self.steps.iter().enumerate().map(|(ix, s)| {
                let (label, color, _) = look(&s.kind);
                let tip = format!(
                    "{} · {}",
                    s.label.clone().unwrap_or(label),
                    format_ms(times[ix])
                );
                let seg = div()
                    .id(part(&format!("seg-{ix}")))
                    .relative()
                    .h_full()
                    .flex_basis(relative((times[ix] / span) as f32))
                    .min_w(px(3.))
                    .overflow_hidden()
                    .rounded(corner::xs(cx))
                    .bg(color)
                    .opacity(if belongs(s) { 1. } else { 0.2 })
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx));
                if s.running && !still {
                    seg.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .w(px(24.))
                            .with_animation(
                                part(&format!("sheen-{ix}")),
                                Animation::new(std::time::Duration::from_millis(1_200)).repeat(),
                                move |this, t| {
                                    this.left(relative(t * 1.2 - 0.2)).bg(linear_gradient(
                                        90.,
                                        linear_color_stop(Hsla::white().opacity(0.), 0.),
                                        linear_color_stop(Hsla::white().opacity(0.55), 1.),
                                    ))
                                },
                            ),
                    )
                    .into_any_element()
                } else {
                    seg.into_any_element()
                }
            }))
            .when(left > 0., |this| {
                this.child(
                    div()
                        .h_full()
                        .flex_basis(relative((left / span) as f32))
                        .rounded(corner::xs(cx))
                        .bg(ink.opacity(0.08)),
                )
            });

        let set = {
            let ui = ui.clone();
            Rc::new(move |f: &dyn Fn(&mut Ui), cx: &mut App| {
                ui.update(cx, |ui, cx| {
                    f(ui);
                    cx.notify();
                })
            })
        };

        // Kinds, two columns; one tab stop walked with the arrows.
        let kind_count = kinds.len();
        let kinds_grid = {
            let set = set.clone();
            let rows_set = set.clone();
            div()
                .id(part("kinds"))
                .tab_index(0)
                .test_support()
                .role(Role::List)
                .aria_label("Time per kind")
                .when_some(kind_at.and_then(|k| kinds.get(k)), |this, (k, t)| {
                    this.aria_description(format!("{} {}", look(k).0, format_ms(*t)))
                })
                .grid()
                .grid_cols(2)
                .gap_x_4()
                .gap_y_1()
                .rounded(corner::md(cx))
                .focus_visible(|this| this.bg(ink.opacity(0.03)))
                .on_key_down(move |event: &KeyDownEvent, _, cx| {
                    let key = event.keystroke.key.as_str();
                    let n = kind_count;
                    if n == 0 {
                        return;
                    }
                    let key = key.to_string();
                    if !matches!(
                        key.as_str(),
                        "right" | "left" | "down" | "up" | "home" | "end"
                    ) {
                        return;
                    }
                    set(
                        &move |ui: &mut Ui| {
                            let at = ui.kind_at;
                            ui.kind_at = Some(match (key.as_str(), at) {
                                ("home", _) | (_, None) => 0,
                                ("end", _) => n - 1,
                                ("right", Some(a)) => (a + 1).min(n - 1),
                                ("left", Some(a)) => a.saturating_sub(1),
                                ("down", Some(a)) => (a + 2).min(n - 1),
                                (_, Some(a)) => a.saturating_sub(2),
                            });
                        },
                        cx,
                    );
                    cx.stop_propagation();
                })
                .children(kinds.iter().enumerate().map(|(k, (id, t))| {
                    let (label, color, icon) = look(id);
                    let set = rows_set.clone();
                    let here = kind_at == Some(k);
                    let faded = lit.is_some_and(|l| l != Lit::Kind(k))
                        && !matches!(lit, Some(Lit::Model(m)) if model_main_kind[m].as_ref() == Some(id));
                    h_flex()
                        .id(part(&format!("kind-{k}")))
                        .gap_1p5()
                        .h(px(22.))
                        .px_1()
                        .rounded(corner::sm(cx))
                        .when(here, |this| this.bg(wash_strong(cx)))
                        .opacity(if faded { 0.4 } else { 1. })
                        .on_hover(move |inside, _, cx| {
                            let inside = *inside;
                            set(
                                &move |ui: &mut Ui| {
                                    if inside {
                                        ui.hovered = Some(Lit::Kind(k));
                                    } else if ui.hovered == Some(Lit::Kind(k)) {
                                        ui.hovered = None;
                                    }
                                },
                                cx,
                            )
                        })
                        .child(
                            div()
                                .flex_none()
                                .size(px(18.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(corner::sm(cx))
                                .bg(color.opacity(0.16))
                                .text_color(color)
                                .children(icon.map(|i| Icon::new(i).size(px(12.)))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_body_large()
                                .text_color(ink)
                                .child(label),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_body_large()
                                .text_color(quiet)
                                .child(format_ms(*t)),
                        )
                }))
        };

        // Models: one row each, a click opens its details.
        let model_count = self.models.len();
        let models_list = {
            let set = set.clone();
            v_flex()
                .id(part("models"))
                .tab_index(0)
                .test_support()
                .role(Role::List)
                .aria_label("Models")
                .when_some(model_at.and_then(|m| self.models.get(m)), |this, m| {
                    this.aria_description(m.name.clone())
                })
                .rounded(corner::md(cx))
                .focus_visible(|this| this.bg(ink.opacity(0.03)))
                .on_key_down({
                    let set = set.clone();
                    move |event: &KeyDownEvent, _, cx| {
                        let key = event.keystroke.key.clone();
                        let n = model_count;
                        if n == 0 {
                            return;
                        }
                        let handled = matches!(
                            key.as_str(),
                            "up" | "down" | "left" | "right" | "home" | "end" | "enter" | "space"
                        );
                        if !handled {
                            return;
                        }
                        set(
                            &|ui: &mut Ui| {
                                let at = ui.model_at;
                                ui.model_at = match key.as_str() {
                                    "down" | "right" => Some(at.map_or(0, |a| (a + 1).min(n - 1))),
                                    "up" | "left" => Some(at.map_or(0, |a| a.saturating_sub(1))),
                                    "home" => Some(0),
                                    "end" => Some(n - 1),
                                    _ => at.or(Some(0)),
                                };
                                if matches!(key.as_str(), "enter" | "space") {
                                    let m = ui.model_at.unwrap_or(0);
                                    ui.open = if ui.open == Some(Open::Model(m)) {
                                        None
                                    } else {
                                        Some(Open::Model(m))
                                    };
                                }
                            },
                            cx,
                        );
                        cx.stop_propagation();
                    }
                })
                .children(self.models.iter().enumerate().map(|(m, model)| {
                    let main = model_main_kind[m]
                        .as_ref()
                        .map(|k| look(k).1)
                        .unwrap_or(agent_color);
                    let set = set.clone();
                    let set_hover = set.clone();
                    let is_open = open == Some(Open::Model(m));
                    let here = model_at == Some(m);
                    let faded = lit.is_some_and(|l| l != Lit::Model(m))
                        && !matches!(lit, Some(Lit::Kind(k)) if model_main_kind[m].as_ref() == kinds.get(k).map(|(id, _)| id));
                    let mut words = model.name.to_string();
                    if let Some(role) = &model.role {
                        words.push_str(&format!(", {role}"));
                    }
                    words.push_str(&format!(
                        ", {}, {} effort",
                        format_ms(model_time[m]),
                        model.effort.words()
                    ));
                    h_flex()
                        .id(part(&format!("model-{m}")))
                        .gap_2()
                        .h(px(28.))
                        .px_1()
                        .rounded(corner::md(cx))
                        .cursor_pointer()
                        // An open or current chip keeps its fill and takes no tint.
                        .when(here || is_open, |this| this.bg(wash_strong(cx)))
                        .when(!(here || is_open), |this| this.press_tint(cx))
                        .opacity(if faded { 0.4 } else { 1. })
                        .role(Role::Button)
                        .aria_label(words)
                        .aria_expanded(is_open)
                        .on_hover(move |inside, _, cx| {
                            let inside = *inside;
                            set_hover(
                                &move |ui: &mut Ui| {
                                    if inside {
                                        ui.hovered = Some(Lit::Model(m));
                                    } else if ui.hovered == Some(Lit::Model(m)) {
                                        ui.hovered = None;
                                    }
                                },
                                cx,
                            )
                        })
                        .on_click(move |_, _, cx| {
                            set(
                                &move |ui: &mut Ui| {
                                    ui.model_at = Some(m);
                                    ui.open = if ui.open == Some(Open::Model(m)) {
                                        None
                                    } else {
                                        Some(Open::Model(m))
                                    };
                                },
                                cx,
                            )
                        })
                        .child(
                            div()
                                .flex_none()
                                .size(px(18.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(corner::sm(cx))
                                .bg(ink.opacity(0.07))
                                .text_eyebrow()
                                .text_color(ink)
                                .child(
                                    model
                                        .name
                                        .chars()
                                        .next()
                                        .map(String::from)
                                        .unwrap_or_default(),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink(0.3)
                                .min_w_0()
                                .truncate()
                                .text_body_large()
                                .font_medium()
                                .text_color(ink)
                                .child(model.name.clone()),
                        )
                        .child(
                            h_flex().flex_none().gap(px(1.5)).items_end().children(
                                (0..4).map(|b| {
                                    div()
                                        .w(px(3.))
                                        .h(px(4. + b as f32 * 2.))
                                        .rounded(corner::hair(cx))
                                        .bg(if b < model.effort.bars() {
                                            main
                                        } else {
                                            ink.opacity(0.12)
                                        })
                                }),
                            ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_right()
                                .text_body_large()
                                .text_color(quiet)
                                .children(model.role.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_body_large()
                                .font_medium()
                                .text_color(ink)
                                .child(format_ms(model_time[m])),
                        )
                }))
        };

        let toggle = |what: Open| {
            let set = set.clone();
            move |_: &isonomic_ui::ClickEvent, _: &mut Window, cx: &mut App| {
                set(
                    &move |ui: &mut Ui| {
                        ui.open = if ui.open == Some(what) {
                            None
                        } else {
                            Some(what)
                        };
                    },
                    cx,
                )
            }
        };
        // The foot's two openers are quiet: plain words for the sources and
        // a list mark for the steps, each edged only while open or focused.
        let pill = |name: &str, label: String, content: AnyElement, what: Open| {
            let is_open = open == Some(what);
            h_flex()
                .id(part(name))
                .tab_index(0)
                .gap_1p5()
                .h(px(26.))
                .px_1p5()
                .rounded(corner::md(cx))
                .border_1()
                .border_color(if is_open {
                    theme.blue
                } else {
                    isonomic_ui::transparent_black()
                })
                .cursor_pointer()
                .press_tint(cx)
                .focus_visible(|this| this.border_2().border_color(theme.blue))
                .role(Role::Button)
                .aria_label(label)
                .aria_expanded(is_open)
                .on_click(toggle(what))
                .text_body_large()
                .text_color(quiet)
                .child(content)
        };
        let source_total = self.source_count.unwrap_or(0).max(self.sources.len());
        let stack = h_flex().children(self.sources.iter().take(4).enumerate().map(|(n, s)| {
            div()
                .size(px(16.))
                .when(n > 0, |this| this.ml(px(-5.)))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full_style(cx)
                .border_1()
                .border_color(theme.background)
                .bg(palette[n % palette.len()].opacity(0.25))
                .text_eyebrow()
                .text_color(ink)
                .child(s.name.chars().next().map(String::from).unwrap_or_default())
        }));
        let sources_words = format!(
            "{} {}",
            format_count(source_total as f64, false),
            if source_total == 1 {
                "source"
            } else {
                "sources"
            }
        );
        let steps_words = format!(
            "{} {}",
            self.steps.len(),
            if self.steps.len() == 1 {
                "step"
            } else {
                "steps"
            }
        );
        let foot = h_flex()
            .gap_2()
            .pt_2()
            .border_t_1()
            .border_color(ink.opacity(0.06))
            .when(source_total > 0, |this| {
                this.child(pill(
                    "sources",
                    sources_words.clone(),
                    h_flex()
                        .gap_2()
                        .child(stack)
                        .child(format!("Searched {sources_words}"))
                        .into_any_element(),
                    Open::Sources,
                ))
            })
            .child(div().flex_1())
            .child(pill(
                "steps",
                steps_words,
                Icon::new(CatalogIcon::ListBulleted)
                    .size(px(14.))
                    .into_any_element(),
                Open::Steps,
            ));

        let details: Option<AnyElement> = open.map(|what| match what {
            Open::Model(m) if m < self.models.len() => {
                let model = &self.models[m];
                let mut facts = Vec::new();
                if let Some(p) = &model.provider {
                    facts.push(p.to_string());
                }
                facts.push(format!("{} effort", model.effort.words()));
                if let (Some(i), Some(o)) = (model.tokens_in, model.tokens_out) {
                    facts.push(format!(
                        "{} in · {} out",
                        format_count(i, true),
                        format_count(o, true)
                    ));
                }
                if let Some(c) = model.cost.filter(|c| c.is_finite()) {
                    facts.push(format!("${c:.2}"));
                }
                v_flex()
                    .gap_0p5()
                    .p_2p5()
                    .rounded(corner::container(cx))
                    .bg(ink.opacity(0.04))
                    .child(
                        div()
                            .text_body_large()
                            .font_medium()
                            .text_color(ink)
                            .child(model.name.clone()),
                    )
                    .child(
                        div()
                            .text_caption()
                            .text_color(quiet)
                            .child(facts.join(" · ")),
                    )
                    .children(
                        model
                            .note
                            .clone()
                            .map(|n| div().text_caption().text_color(ink).child(n)),
                    )
                    .into_any_element()
            }
            Open::Sources => v_flex()
                .gap_1()
                .children(self.sources.iter().map(|s| {
                    h_flex()
                        .gap_2()
                        .child(
                            div()
                                .flex_none()
                                .text_caption()
                                .font_medium()
                                .text_color(ink)
                                .child(s.name.clone()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_caption()
                                .text_color(quiet)
                                .child(s.detail.clone().or(s.href.clone()).unwrap_or_default()),
                        )
                }))
                .when(source_total > self.sources.len(), |this| {
                    this.child(div().text_caption().text_color(quiet).child(format!(
                        "and {} more",
                        format_count((source_total - self.sources.len()) as f64, false)
                    )))
                })
                .into_any_element(),
            _ => v_flex()
                .gap_1()
                .children(self.steps.iter().enumerate().map(|(ix, s)| {
                    let (label, color, icon) = look(&s.kind);
                    let model = model_ix(&s.model).map(|m| self.models[m].name.clone());
                    h_flex()
                        .gap_2()
                        .opacity(if belongs(s) { 1. } else { 0.4 })
                        .child(
                            div()
                                .flex_none()
                                .size(px(14.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(corner::sm(cx))
                                .bg(color.opacity(0.16))
                                .text_color(color)
                                .children(icon.map(|i| Icon::new(i).size(px(10.)))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_caption()
                                .text_color(ink)
                                .child(s.label.clone().unwrap_or(label)),
                        )
                        .children(model.map(|m| {
                            div()
                                .flex_none()
                                .max_w(px(120.))
                                .truncate()
                                .text_caption()
                                .text_color(quiet)
                                .child(m)
                        }))
                        .child(
                            div()
                                .flex_none()
                                .w(px(44.))
                                .text_right()
                                .text_caption()
                                .text_color(quiet)
                                .child(if s.running {
                                    format!("{}…", format_ms(times[ix]))
                                } else {
                                    format_ms(times[ix])
                                }),
                        )
                }))
                .into_any_element(),
        });

        // The word leads; the running time sits at the far end of the row.
        let headline = if self.running {
            "Reasoning"
        } else {
            "Reasoned"
        };
        let done_words = format!(
            "Reasoned for {}, {} {}",
            format_ms(total),
            self.steps.len(),
            if self.steps.len() == 1 {
                "step"
            } else {
                "steps"
            }
        );
        let title = div().text_body_large().text_color(ink).child(headline);
        let title = if self.running && !still {
            title
                .with_animation(
                    part("shimmer"),
                    Animation::new(std::time::Duration::from_millis(1_600)).repeat(),
                    move |this, t| {
                        let wave = 0.5 + 0.5 * (t * std::f32::consts::TAU).cos();
                        this.opacity(0.55 + 0.45 * wave)
                    },
                )
                .into_any_element()
        } else {
            title.into_any_element()
        };

        let escape = set.clone();
        panel(cx)
            .id(self.id.clone())
            .w_full()
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    escape(
                        &|ui: &mut Ui| {
                            ui.open = None;
                            ui.kind_at = None;
                            ui.model_at = None;
                        },
                        cx,
                    );
                }
            })
            .child(
                v_flex()
                    .gap_3()
                    .p_3()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(pixel_mark(
                                part("mark"),
                                &self.agent,
                                agent_color,
                                self.running,
                                still,
                                3.,
                            ))
                            .child(title)
                            .child(div().flex_1())
                            .child(
                                div()
                                    .id(part("said"))
                                    .role(Role::Status)
                                    .aria_label(if self.running {
                                        SharedString::default()
                                    } else {
                                        done_words.into()
                                    })
                                    .text_body_large()
                                    .font_medium()
                                    .text_color(ink)
                                    .child(format_ms(total)),
                            ),
                    )
                    .child(bar)
                    .when(!kinds.is_empty(), |this| this.child(kinds_grid))
                    .when(!self.models.is_empty(), |this| {
                        this.child(div().h(px(1.)).bg(ink.opacity(0.06)))
                            .child(models_list)
                    })
                    .child(foot)
                    .children(details),
            )
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_counts_read_well() {
        assert_eq!(format_ms(1800.), "1.8s");
        assert_eq!(format_ms(11_000.), "11s");
        assert_eq!(format_ms(65_000.), "1m 05s");
        assert_eq!(format_ms(7_200_000.), "2h 00m");
        assert_eq!(format_ms(f64::NAN), "0s");
        assert_eq!(format_count(12_345., false), "12,345");
        assert_eq!(format_count(1_900_000., true), "1.9M");
        assert_eq!(format_count(48_200., true), "48K");
    }

    #[test]
    fn time_adds_up_per_kind() {
        let steps = [
            ReasonStep::new("a", "search"),
            ReasonStep::new("b", "code"),
            ReasonStep::new("c", "search"),
        ];
        let kinds = per_kind(&steps, &[1000., 500., 250.]);
        assert_eq!(kinds.len(), 2);
        assert_eq!(kinds[0], ("search".into(), 1250.));
        assert!(built_in("mystery").is_none());
    }
}
