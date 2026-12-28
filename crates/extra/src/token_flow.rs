// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Token flow: where an agent run's tokens and money went, as a flow diagram
//! of cards. What filled the prompt sits on the left, the models in the
//! middle and what came of each call on the right. The cards are all the
//! same size, each with its share of the whole as a bar, and thin lines in
//! the colour of where they start join each card to the next.

use std::{cell::Cell, collections::HashMap, rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::base::{TestSupportExt as _, Transition, transition};
use isonomic_ui::component::{
    ActiveTheme as _, Icon, Selectable as _, Sizable as _, StyledExt as _, TextRole as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, AnyElement, App, Bounds, ElementId, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, canvas, div, linear_color_stop, linear_gradient, point, prelude::FluentBuilder as _,
    px,
};

use crate::common::{KeyStopExt as _, resting_shadow};

type UnitHandler = Rc<dyn Fn(FlowUnit, &mut Window, &mut App)>;

/// Height of a card with a name over its number.
const CARD: f32 = 46.;
/// Height of a card on one line, once a column holds more than seven.
const CARD_DENSE: f32 = 28.;
/// Height of every card when the cards are laid out evenly.
const EVEN_CARD: f32 = 64.;
/// Room between cards in a column.
const GAP: f32 = 10.;
/// Below this width the cards shrink to their icon and number.
const COMPACT: f32 = 600.;

/// What filled a part of the prompt. Picks the card's icon and colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SourceKind {
    #[default]
    System,
    User,
    Agent,
    Tool,
    File,
    Memory,
}

impl SourceKind {
    fn icon(self) -> CatalogIcon {
        match self {
            SourceKind::System => CatalogIcon::SettingsAdjust,
            SourceKind::User => CatalogIcon::User,
            SourceKind::Agent => CatalogIcon::Bot,
            SourceKind::Tool => CatalogIcon::Tools,
            SourceKind::File => CatalogIcon::Document,
            SourceKind::Memory => CatalogIcon::DataBase,
        }
    }

    fn color(self, cx: &App) -> Hsla {
        let theme = cx.theme();
        let data = isonomic_ui::component::look::data_palette(cx);
        match self {
            SourceKind::System => theme.muted_foreground.opacity(0.55),
            SourceKind::User => data[0],
            SourceKind::Agent => data[1],
            SourceKind::Tool => data[2],
            SourceKind::File => data[3],
            SourceKind::Memory => data[4],
        }
    }
}

/// One card of the left column.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenSource {
    id: SharedString,
    label: SharedString,
    kind: SourceKind,
    color: Option<Hsla>,
    apps: Vec<SharedString>,
    total: Option<usize>,
}

impl TokenSource {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: SourceKind::default(),
            color: None,
            apps: Vec::new(),
            total: None,
        }
    }

    /// What kind of input this is.
    pub fn kind(mut self, kind: SourceKind) -> Self {
        self.kind = kind;
        self
    }

    /// A colour of its own instead of the kind's.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// The apps behind it, shown as up to three overlapping initials.
    pub fn apps(mut self, apps: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.apps = apps.into_iter().map(Into::into).collect();
        self
    }

    /// How many apps there are in all, when more than were named.
    pub fn total(mut self, total: usize) -> Self {
        self.total = Some(total);
        self
    }
}

/// One card of the middle column.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenModel {
    id: SharedString,
    label: SharedString,
    price: Option<f64>,
    color: Option<Hsla>,
}

impl TokenModel {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            price: None,
            color: None,
        }
    }

    /// Blended price in dollars per million tokens; prices the bands that
    /// carry no cost of their own.
    pub fn price(mut self, price: f64) -> Self {
        self.price = Some(price);
        self
    }

    /// The colour its bands shade into. Without one it is a quiet hub.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

/// How a call ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutcomeTone {
    #[default]
    Delivered,
    Retried,
    Wasted,
}

impl OutcomeTone {
    fn icon(self) -> CatalogIcon {
        match self {
            OutcomeTone::Delivered => CatalogIcon::CheckmarkFilled,
            OutcomeTone::Retried => CatalogIcon::Renew,
            OutcomeTone::Wasted => CatalogIcon::CloseFilled,
        }
    }

    fn color(self, cx: &App) -> Hsla {
        match self {
            OutcomeTone::Delivered => cx.theme().green,
            OutcomeTone::Retried => cx.theme().yellow,
            OutcomeTone::Wasted => cx.theme().red,
        }
    }
}

/// One card of the right column.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenOutcome {
    id: SharedString,
    label: SharedString,
    tone: OutcomeTone,
    color: Option<Hsla>,
}

impl TokenOutcome {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            tone: OutcomeTone::default(),
            color: None,
        }
    }

    pub fn tone(mut self, tone: OutcomeTone) -> Self {
        self.tone = tone;
        self
    }

    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

/// A band: from a source to a model, or from a model to an outcome.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenLink {
    from: SharedString,
    to: SharedString,
    tokens: f64,
    cost: Option<f64>,
}

impl TokenLink {
    pub fn new(from: impl Into<SharedString>, to: impl Into<SharedString>, tokens: f64) -> Self {
        Self {
            from: from.into(),
            to: to.into(),
            tokens,
            cost: None,
        }
    }

    /// What it cost in dollars, when the model's price doesn't say.
    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = Some(cost);
        self
    }
}

/// What the bands' widths and the numbers show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlowUnit {
    #[default]
    Tokens,
    Cost,
}

/// A band between two neighbouring columns, after cleaning.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    /// 0 from a source to a model, 1 from a model to an outcome.
    pub stage: usize,
    pub from: usize,
    pub to: usize,
    pub tokens: f64,
    pub cost: f64,
}

impl Edge {
    pub fn value(&self, unit: FlowUnit) -> f64 {
        match unit {
            FlowUnit::Tokens => self.tokens,
            FlowUnit::Cost => self.cost,
        }
    }

    fn ends(&self) -> ((usize, usize), (usize, usize)) {
        ((self.stage, self.from), (self.stage + 1, self.to))
    }
}

/// Keeps the bands that run between neighbouring columns, adds up the same
/// pair given twice and prices bands that carry no cost from their model.
pub fn clean_links(
    links: &[TokenLink],
    sources: &[TokenSource],
    models: &[TokenModel],
    outcomes: &[TokenOutcome],
) -> Vec<Edge> {
    fn find<'a>(
        id: &SharedString,
        mut ids: impl Iterator<Item = &'a SharedString>,
    ) -> Option<usize> {
        ids.position(|other| other == id)
    }
    let mut edges: Vec<Edge> = Vec::new();
    for link in links {
        let tokens = link.tokens.max(0.);
        let placed = if let (Some(from), Some(to)) = (
            find(&link.from, sources.iter().map(|s| &s.id)),
            find(&link.to, models.iter().map(|m| &m.id)),
        ) {
            Some((0, from, to, to))
        } else if let (Some(from), Some(to)) = (
            find(&link.from, models.iter().map(|m| &m.id)),
            find(&link.to, outcomes.iter().map(|o| &o.id)),
        ) {
            Some((1, from, to, from))
        } else {
            None
        };
        let Some((stage, from, to, model)) = placed else {
            continue;
        };
        let price = models[model].price.unwrap_or(0.);
        let cost = link.cost.unwrap_or(tokens * price / 1_000_000.).max(0.);
        match edges
            .iter_mut()
            .find(|edge| edge.stage == stage && edge.from == from && edge.to == to)
        {
            Some(edge) => {
                edge.tokens += tokens;
                edge.cost += cost;
            }
            None => edges.push(Edge {
                stage,
                from,
                to,
                tokens,
                cost,
            }),
        }
    }
    edges
}

/// Each card's size: what flows through it, or the larger side for a model
/// whose in and out don't agree.
pub fn node_values(edges: &[Edge], values: &[f64], lens: [usize; 3]) -> [Vec<f64>; 3] {
    let mut inflow = lens.map(|len| vec![0.; len]);
    let mut outflow = lens.map(|len| vec![0.; len]);
    for (edge, value) in edges.iter().zip(values) {
        let ((fc, fi), (tc, ti)) = edge.ends();
        outflow[fc][fi] += value;
        inflow[tc][ti] += value;
    }
    let mut out = lens.map(|len| vec![0.; len]);
    for col in 0..3 {
        for ix in 0..lens[col] {
            out[col][ix] = f64::max(inflow[col][ix], outflow[col][ix]);
        }
    }
    out
}

/// Where everything sits, in px from the top of the diagram.
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// Top and height of every card, per column.
    pub cards: [Vec<(f32, f32)>; 3],
    /// Per edge: centre where it leaves, centre where it arrives, thickness.
    pub bands: Vec<(f32, f32, f32)>,
    /// The diagram's height: more than asked when a column needs it.
    pub height: f32,
}

/// Lays the cards out so the fullest column fills the height, and stacks
/// each card's bands in the order of the cards they lead to.
pub fn place(
    edges: &[Edge],
    values: &[f64],
    lens: [usize; 3],
    height: f32,
    min_card: [f32; 3],
) -> Placement {
    let sizes = node_values(edges, values, lens);
    let height = (0..3)
        .map(|col| lens[col] as f32 * min_card[col] + GAP * lens[col].saturating_sub(1) as f32)
        .fold(height, f32::max);

    // The largest scale every column fits at.
    let fits = |scale: f64| {
        (0..3).all(|col| {
            let used: f32 = sizes[col]
                .iter()
                .map(|v| ((v * scale) as f32).max(min_card[col]))
                .sum::<f32>()
                + GAP * lens[col].saturating_sub(1) as f32;
            used <= height + 0.01
        })
    };
    let largest = sizes.iter().flatten().copied().fold(0., f64::max).max(1e-9);
    let (mut low, mut high) = (0., height as f64 / largest);
    for _ in 0..40 {
        let mid = (low + high) / 2.;
        if fits(mid) { low = mid } else { high = mid }
    }
    let scale = low;

    let cards = std::array::from_fn(|col| {
        let heights: Vec<f32> = sizes[col]
            .iter()
            .map(|v| ((v * scale) as f32).max(min_card[col]))
            .collect();
        let used: f32 = heights.iter().sum();
        let count = heights.len();
        let gap = if count > 1 {
            (GAP + (height - used - GAP * (count - 1) as f32) / (count - 1) as f32)
                .clamp(GAP, GAP * 3.)
        } else {
            0.
        };
        let total = used + gap * count.saturating_sub(1) as f32;
        let mut top = ((height - total) / 2.).max(0.);
        heights
            .into_iter()
            .map(|h| {
                let at = top;
                top += h + gap;
                (at, h)
            })
            .collect::<Vec<_>>()
    });

    // Stack each card's bands, centred on the card, in the order of the
    // cards at their other end so they don't cross needlessly.
    let thick: Vec<f32> = values.iter().map(|v| (v * scale) as f32).collect();
    let mut leave = vec![0.; edges.len()];
    let mut arrive = vec![0.; edges.len()];
    let stack = |side: usize, out: &mut Vec<f32>| {
        let mut groups: HashMap<(usize, usize), Vec<usize>> = HashMap::new();
        for (ix, edge) in edges.iter().enumerate() {
            let (from, to) = edge.ends();
            groups
                .entry(if side == 0 { from } else { to })
                .or_default()
                .push(ix);
        }
        for ((col, card), mut members) in groups {
            members.sort_by_key(|ix| {
                let (from, to) = edges[*ix].ends();
                if side == 0 { to.1 } else { from.1 }
            });
            let (top, h): (f32, f32) = cards_at(&cards, col, card);
            let sum: f32 = members.iter().map(|ix| thick[*ix]).sum();
            let mut y = top + (h - sum) / 2.;
            for ix in members {
                out[ix] = y + thick[ix] / 2.;
                y += thick[ix];
            }
        }
    };
    stack(0, &mut leave);
    stack(1, &mut arrive);
    let bands = (0..edges.len())
        .map(|ix| (leave[ix], arrive[ix], thick[ix]))
        .collect();
    Placement {
        cards,
        bands,
        height,
    }
}

/// Lays the cards out all the same height, each column centred on the
/// fullest one, with every link a thin line from the middle of one card to
/// the middle of the next. A link that carries nothing gets no line.
pub fn place_even(
    edges: &[Edge],
    values: &[f64],
    lens: [usize; 3],
    height: f32,
    card: f32,
) -> Placement {
    let natural = (0..3)
        .map(|col| lens[col] as f32 * card + GAP * lens[col].saturating_sub(1) as f32)
        .fold(0., f32::max);
    let height = natural.max(height);
    let cards = std::array::from_fn(|col| {
        let count = lens[col];
        let total = count as f32 * card + GAP * count.saturating_sub(1) as f32;
        let top = ((height - total) / 2.).max(0.);
        (0..count)
            .map(|n| (top + n as f32 * (card + GAP), card))
            .collect::<Vec<_>>()
    });
    let bands = edges
        .iter()
        .zip(values)
        .map(|(edge, value)| {
            let (from, to) = edge.ends();
            let (a, ah) = cards_at(&cards, from.0, from.1);
            let (b, bh) = cards_at(&cards, to.0, to.1);
            (
                a + ah / 2.,
                b + bh / 2.,
                if *value > 0. { THIN } else { 0. },
            )
        })
        .collect();
    Placement {
        cards,
        bands,
        height,
    }
}

/// How wide a link is drawn when cards are laid out evenly.
const THIN: f32 = 1.5;

fn cards_at(cards: &[Vec<(f32, f32)>; 3], col: usize, ix: usize) -> (f32, f32) {
    cards[col].get(ix).copied().unwrap_or((0., 0.))
}

/// "940", "9.4K", "182K", "1.2M".
pub fn format_tokens(tokens: f64) -> String {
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

fn trim(text: String) -> String {
    text.strip_suffix(".0").map(str::to_string).unwrap_or(text)
}

/// "$0", "<$0.01", "$0.87", "$124".
pub fn format_cost(cost: f64) -> String {
    let cost = cost.max(0.);
    if cost == 0. {
        "$0".into()
    } else if cost < 0.005 {
        "<$0.01".into()
    } else if cost < 100. {
        format!("${cost:.2}")
    } else {
        format!("${}", cost.round())
    }
}

fn format_value(value: f64, unit: FlowUnit) -> String {
    match unit {
        FlowUnit::Tokens => format_tokens(value),
        FlowUnit::Cost => format_cost(value),
    }
}

/// The head's comparison with the last run: the words, and whether this
/// run used less.
pub fn change(now: f64, previous: Option<f64>) -> Option<(String, bool)> {
    let previous = previous.filter(|p| *p > 0.)?;
    let percent = ((now - previous) / previous * 100.).round();
    if percent == 0. {
        return Some(("Same as last run".into(), true));
    }
    let sign = if percent < 0. { "−" } else { "+" };
    Some((
        format!("{sign}{}% vs last run", percent.abs()),
        percent < 0.,
    ))
}

/// Moves the focus for a key: up and down within a column, left and right
/// to the nearest card in the next filled column, Home and End to the ends.
pub fn step(at: (usize, usize), key: &str, cards: &[Vec<(f32, f32)>; 3]) -> Option<(usize, usize)> {
    let (col, ix) = at;
    let centre = |col: usize, ix: usize| {
        let (top, h) = cards_at(cards, col, ix);
        top + h / 2.
    };
    match key {
        "up" => ix.checked_sub(1).map(|ix| (col, ix)),
        "down" => (ix + 1 < cards[col].len()).then_some((col, ix + 1)),
        "left" | "right" => {
            let y = centre(col, ix);
            let mut next = col;
            loop {
                next = if key == "left" {
                    next.checked_sub(1)?
                } else if next < 2 {
                    next + 1
                } else {
                    return None;
                };
                if !cards[next].is_empty() {
                    break;
                }
            }
            (0..cards[next].len())
                .min_by(|a, b| {
                    (centre(next, *a) - y)
                        .abs()
                        .total_cmp(&(centre(next, *b) - y).abs())
                })
                .map(|ix| (next, ix))
        }
        "home" => (0..3)
            .find(|col| !cards[*col].is_empty())
            .map(|col| (col, 0)),
        "end" => (0..3)
            .rev()
            .find(|col| !cards[*col].is_empty())
            .map(|col| (col, cards[col].len() - 1)),
        _ => None,
    }
}

/// The edges a card brings forward: its own, and for a source or an
/// outcome the model's bands on the far side too.
pub fn lit_edges(edges: &[Edge], node: (usize, usize)) -> Vec<bool> {
    let touches = |edge: &Edge| {
        let (from, to) = edge.ends();
        from == node || to == node
    };
    let mut lit: Vec<bool> = edges.iter().map(touches).collect();
    if node.0 != 1 {
        let models: Vec<usize> = edges
            .iter()
            .filter(|edge| touches(edge))
            .map(|edge| if node.0 == 0 { edge.to } else { edge.from })
            .collect();
        let far = if node.0 == 0 { 1 } else { 0 };
        for (ix, edge) in edges.iter().enumerate() {
            let model = if far == 1 { edge.from } else { edge.to };
            if edge.stage == far && models.contains(&model) {
                lit[ix] = true;
            }
        }
    }
    lit
}

/// A diagram of where a run's tokens and cost went.
#[derive(IntoElement)]
pub struct TokenFlow {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    sources: Vec<TokenSource>,
    models: Vec<TokenModel>,
    outcomes: Vec<TokenOutcome>,
    links: Vec<TokenLink>,
    previous: (Option<f64>, Option<f64>),
    unit: Option<FlowUnit>,
    default_unit: FlowUnit,
    on_unit_change: Option<UnitHandler>,
    streaming: bool,
    height: f32,
}

impl TokenFlow {
    pub fn new(
        id: impl Into<ElementId>,
        sources: impl IntoIterator<Item = TokenSource>,
        models: impl IntoIterator<Item = TokenModel>,
        outcomes: impl IntoIterator<Item = TokenOutcome>,
        links: impl IntoIterator<Item = TokenLink>,
    ) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Token flow".into(),
            sources: sources.into_iter().collect(),
            models: models.into_iter().collect(),
            outcomes: outcomes.into_iter().collect(),
            links: links.into_iter().collect(),
            previous: (None, None),
            unit: None,
            default_unit: FlowUnit::Tokens,
            on_unit_change: None,
            streaming: false,
            height: 0.,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// The last run's totals, for the badge in the head.
    pub fn previous(mut self, tokens: Option<f64>, cost: Option<f64>) -> Self {
        self.previous = (tokens, cost);
        self
    }

    /// Show tokens or dollars, under the caller's control.
    pub fn unit(mut self, unit: FlowUnit) -> Self {
        self.unit = Some(unit);
        self
    }

    /// Where the switch starts when the card keeps it itself.
    pub fn default_unit(mut self, unit: FlowUnit) -> Self {
        self.default_unit = unit;
        self
    }

    pub fn on_unit_change(
        mut self,
        handler: impl Fn(FlowUnit, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_unit_change = Some(Rc::new(handler));
        self
    }

    /// The run is still going: the wave runs faster and the badge waits.
    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    /// The diagram's least height; the columns sit centred in it, and it
    /// grows when a column needs more.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height.max(120.);
        self
    }
}

impl Styled for TokenFlow {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What the card keeps between frames.
struct Ui {
    unit: FlowUnit,
    hovered: Option<(usize, usize)>,
    focused: Option<(usize, usize)>,
    open: bool,
}

/// What a card shows, worked out once per frame.
struct Node {
    label: SharedString,
    color: Hsla,
    icon: Option<CatalogIcon>,
    apps: Vec<SharedString>,
    more: usize,
}

impl RenderOnce for TokenFlow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let edges = Rc::new(clean_links(
            &self.links,
            &self.sources,
            &self.models,
            &self.outcomes,
        ));
        let lens = [self.sources.len(), self.models.len(), self.outcomes.len()];

        let default_unit = self.default_unit;
        let ui = window.use_keyed_state(part("ui".into()), cx, move |_, _| Ui {
            unit: default_unit,
            hovered: None,
            focused: None,
            open: false,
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

        // Each card is its own Tab stop; the arrows move between them.
        let card_focus: Rc<[Vec<FocusHandle>; 3]> = Rc::new(std::array::from_fn(|col| {
            (0..lens[col])
                .map(|ix| {
                    window
                        .use_keyed_state(part(format!("card-focus-{col}-{ix}")), cx, |_, cx| {
                            cx.focus_handle().tab_stop(true)
                        })
                        .read(cx)
                        .clone()
                })
                .collect()
        }));
        let focused_card = (0..3).find_map(|col| {
            card_focus[col]
                .iter()
                .position(|handle| handle.is_focused(window))
                .map(|ix| (col, ix))
        });

        let unit = self.unit.unwrap_or(ui.read(cx).unit);
        let valid = |node: (usize, usize)| node.1 < lens[node.0];
        let focused = focused_card.or(ui.read(cx).focused.filter(|n| valid(*n)));
        let hovered = ui.read(cx).hovered.filter(|n| valid(*n));
        let open = ui.read(cx).open && focused.is_some();
        let lit_node = hovered.or(focused);

        let width = area.get().size.width.to_f64() as f32;
        let compact = width > 0. && width < COMPACT;
        let card_w = if compact { 84. } else { 168. };
        let min_card = lens.map(|len| if len > 7 { CARD_DENSE } else { CARD });

        // Bands ease to new widths; the numbers on the cards roll with them.
        let raw: Vec<f64> = edges.iter().map(|edge| edge.value(unit)).collect();
        let peak = raw.iter().copied().fold(0., f64::max).max(1e-9);
        let ease = Transition::new(Duration::from_millis(420));
        let values: Vec<f64> = edges
            .iter()
            .zip(&raw)
            .map(|(edge, value)| {
                let key = format!("band-{}-{}-{}", edge.stage, edge.from, edge.to);
                transition(part(key), (value / peak) as f32, ease.clone(), window, cx) as f64 * peak
            })
            .collect();
        let card_h = if lens.iter().any(|len| *len > 7) {
            CARD_DENSE
        } else {
            EVEN_CARD
        };
        let placement = place_even(&edges, &values, lens, self.height, card_h);
        let sizes = node_values(&edges, &values, lens);
        let exact = node_values(&edges, &raw, lens);
        let exact_tokens = node_values(
            &edges,
            &edges.iter().map(|e| e.tokens).collect::<Vec<_>>(),
            lens,
        );
        let exact_cost = node_values(
            &edges,
            &edges.iter().map(|e| e.cost).collect::<Vec<_>>(),
            lens,
        );
        let column_total = |sizes: &[Vec<f64>; 3]| {
            let first = sizes[0].iter().sum::<f64>();
            if first > 0. {
                first
            } else {
                sizes[1].iter().sum::<f64>()
            }
        };
        let total = column_total(&exact);
        let total_tokens = column_total(&exact_tokens);
        let total_cost = column_total(&exact_cost);

        let theme = cx.theme();
        let ink = theme.foreground;
        let quiet = theme.muted_foreground;
        let line = ink.opacity(0.1);
        let nodes: [Vec<Node>; 3] = [
            self.sources
                .iter()
                .map(|s| Node {
                    label: s.label.clone(),
                    color: s.color.unwrap_or(s.kind.color(cx)),
                    icon: Some(s.kind.icon()),
                    apps: s.apps.iter().take(3).cloned().collect(),
                    more: s.total.unwrap_or(s.apps.len()).saturating_sub(3),
                })
                .collect(),
            self.models
                .iter()
                .map(|m| Node {
                    label: m.label.clone(),
                    color: m.color.unwrap_or(quiet.opacity(0.55)),
                    icon: None,
                    apps: Vec::new(),
                    more: 0,
                })
                .collect(),
            self.outcomes
                .iter()
                .map(|o| Node {
                    label: o.label.clone(),
                    color: o.color.unwrap_or(o.tone.color(cx)),
                    icon: Some(o.tone.icon()),
                    apps: Vec::new(),
                    more: 0,
                })
                .collect(),
        ];
        let nodes = Rc::new(nodes);
        let lit = lit_node.map(|node| lit_edges(&edges, node));
        let lit_cards: Option<Vec<(usize, usize)>> = lit.as_ref().map(|lit| {
            let mut cards = vec![lit_node.unwrap_or((0, 0))];
            for (edge, on) in edges.iter().zip(lit) {
                if *on {
                    let (from, to) = edge.ends();
                    cards.push(from);
                    cards.push(to);
                }
            }
            cards
        });

        let describe = |node: (usize, usize)| -> String {
            let (col, ix) = node;
            let name = &nodes[col][ix].label;
            let tokens = exact_tokens[col][ix];
            let cost = exact_cost[col][ix];
            let share = if total > 0. {
                (exact[col][ix] / total * 100.).round()
            } else {
                0.
            };
            let mut words = format!(
                "{name}, {} tokens, {}, {share}% of all",
                format_tokens(tokens),
                format_cost(cost)
            );
            if col == 1
                && let Some(price) = self.models[ix].price
            {
                words.push_str(&format!(", {} per 1K", format_cost(price / 1_000.)));
            }
            let mut parts = Vec::new();
            for edge in edges.iter() {
                let (from, to) = edge.ends();
                if from == node {
                    parts.push(format!(
                        "{} {}",
                        nodes[to.0][to.1].label,
                        format_value(edge.value(unit), unit)
                    ));
                }
            }
            if !parts.is_empty() {
                words.push_str(&format!(": to {}", parts.join(", ")));
            } else if col == 2 {
                let from: Vec<String> = edges
                    .iter()
                    .filter(|edge| edge.ends().1 == node)
                    .map(|edge| {
                        format!(
                            "{} {}",
                            nodes[1][edge.from].label,
                            format_value(edge.value(unit), unit)
                        )
                    })
                    .collect();
                if !from.is_empty() {
                    words.push_str(&format!(": from {}", from.join(", ")));
                }
            }
            words
        };

        // The bands, with a soft wave of fill sweeping across them.
        let bands = {
            let edges = edges.clone();
            let nodes = nodes.clone();
            let bands = placement.bands.clone();
            let period = if self.streaming { 1_600 } else { 3_200 };
            div().absolute().inset_0().with_animation(
                part("wave".into()),
                Animation::new(Duration::from_millis(period)).repeat(),
                move |this, t| {
                    let edges = edges.clone();
                    let nodes = nodes.clone();
                    let bands = bands.clone();
                    let lit = lit.clone();
                    this.child(
                        canvas(
                            |_, _, _| {},
                            move |bounds: Bounds<Pixels>, _, window, _| {
                                let w = bounds.size.width.to_f64() as f32;
                                let x = [card_w, (w + card_w) / 2.];
                                let to_x = [(w - card_w) / 2., w - card_w];
                                let wave_at = -0.2 + t * 1.4;
                                for (ix, edge) in edges.iter().enumerate() {
                                    let (leave, arrive, thick) = bands[ix];
                                    if thick < 0.3 {
                                        continue;
                                    }
                                    let thin = thick <= THIN;
                                    let thick = thick.max(1.);
                                    let (from, to) = edge.ends();
                                    let a = nodes[from.0][from.1].color;
                                    let b = if thin { a } else { nodes[to.0][to.1].color };
                                    let strength = match (&lit, thin) {
                                        (Some(lit), true) if lit[ix] => 1.,
                                        (Some(_), true) => 0.15,
                                        (None, true) => 0.7,
                                        (Some(lit), false) if lit[ix] => 0.5,
                                        (Some(_), false) => 0.08,
                                        (None, false) => 0.28,
                                    };
                                    let x0 = x[edge.stage];
                                    let x1 = to_x[edge.stage];
                                    let path = |grow: f32| {
                                        band_path(bounds, x0, x1, leave, arrive, thick + grow)
                                    };
                                    if let Some(path) = path(0.) {
                                        window.paint_path(
                                            path,
                                            linear_gradient(
                                                90.,
                                                linear_color_stop(a.opacity(strength), 0.),
                                                linear_color_stop(b.opacity(strength), 1.),
                                            ),
                                        );
                                    }
                                    let centre = (x0 + x1) / 2. / w.max(1.);
                                    let swell = (-((wave_at - centre) / 0.16).powi(2)).exp();
                                    if swell > 0.02
                                        && lit.as_ref().is_none_or(|lit| lit[ix])
                                        && let Some(path) = path(0.)
                                    {
                                        window.paint_path(path, b.opacity(0.18 * swell));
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

        let (card_hover, card_held) =
            isonomic_ui::component::press_fills(cx.theme().background, cx);
        let card = |node: (usize, usize)| -> AnyElement {
            let (col, ix) = node;
            let info = &nodes[col][ix];
            let (top, h) = placement.cards[col][ix];
            let dense = h < CARD - 1. || min_card[col] < CARD;
            let here = focused == Some(node);
            let dim = lit_cards
                .as_ref()
                .is_some_and(|cards| !cards.contains(&node));
            let shown = sizes[col][ix];
            let number = format_value(shown, unit);
            let fraction = if total > 0. {
                (exact[col][ix] / total) as f32
            } else {
                0.
            };
            let share_words = format!("{}%", (fraction * 100.).round());
            let mark: AnyElement = match info.icon {
                // A bare glyph in the kind's colour.
                Some(icon) => div()
                    .flex()
                    .flex_none()
                    .text_color(info.color)
                    .child(Icon::new(icon).size(px(16.)))
                    .into_any_element(),
                None => div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(22.))
                    .rounded(corner::md(cx))
                    .bg(isonomic_ui::white())
                    .border_1()
                    .border_color(line)
                    .text_badge()
                    .text_color(isonomic_ui::black())
                    .child(
                        info.label
                            .chars()
                            .next()
                            .map(|c| c.to_uppercase().to_string())
                            .unwrap_or_default(),
                    )
                    .into_any_element(),
            };
            let apps = (!info.apps.is_empty() && !compact && !dense && h >= 64.).then(|| {
                h_flex()
                    .flex_none()
                    .children(info.apps.iter().enumerate().map(|(n, app)| {
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(16.))
                            .when(n > 0, |this| this.ml(px(-5.)))
                            .rounded_full_style(cx)
                            .border_1()
                            .border_color(theme.background)
                            .bg(info.color.opacity(0.22))
                            .text_eyebrow()
                            .text_color(ink)
                            .child(app.chars().next().map(String::from).unwrap_or_default())
                    }))
                    .when(info.more > 0, |this| {
                        this.child(
                            div()
                                .ml_1()
                                .text_eyebrow()
                                .text_color(quiet)
                                .child(format!("+{}", info.more)),
                        )
                    })
            });
            let x = match col {
                0 => div().left_0(),
                1 => div().left(isonomic_ui::relative(0.5)).ml(px(-card_w / 2.)),
                _ => div().right_0(),
            };
            let words = describe(node);
            let ui_hover = ui.clone();
            let ui_click = ui.clone();
            let focus = card_focus[col][ix].clone();
            x.id(part(format!("card-{col}-{ix}")))
                .track_focus(&focus)
                .key_stop(cx)
                .absolute()
                .top(px(top))
                .h(px(h))
                .w(px(card_w))
                .flex()
                .items_center()
                .gap_2()
                .px(px(10.))
                .pt(px(4.))
                .pb(px(5.))
                .rounded(node_radius(theme.radius_lg))
                .bg(theme.background)
                .shadow(resting_shadow(cx))
                .when(here, |this| this.border_2().border_color(theme.blue))
                .opacity(if dim { 0.4 } else { 1. })
                .cursor_pointer()
                .hover({
                    let lifted = resting_hover_shadow(cx);
                    move |this| this.shadow(lifted).bg(card_hover)
                })
                .active(move |this| this.bg(card_held))
                .role(Role::Button)
                .aria_label(words)
                .on_hover(move |inside, _, cx| {
                    ui_hover.update(cx, |ui, cx| {
                        if *inside {
                            ui.hovered = Some(node);
                        } else if ui.hovered == Some(node) {
                            ui.hovered = None;
                        }
                        cx.notify();
                    });
                })
                .on_click(move |_, window, cx| {
                    ui_click.update(cx, |ui, cx| {
                        ui.open = !(ui.open && ui.focused == Some(node));
                        ui.focused = Some(node);
                        cx.notify();
                    });
                    focus.focus(window, cx);
                })
                .child(mark)
                .when(!compact, |this| {
                    if dense {
                        this.child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_caption()
                                .text_color(ink)
                                .child(info.label.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_caption()
                                .text_color(quiet)
                                .child(number.clone()),
                        )
                    } else {
                        this.child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .text_body()
                                        .line_height(px(16.))
                                        .text_color(ink)
                                        .child(info.label.clone()),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(11.))
                                        .line_height(px(14.))
                                        .text_color(quiet)
                                        .child(number.clone()),
                                )
                                // Its share of the whole, as a short bar.
                                .when(h >= SHARE_BAR_ROOM, |this| {
                                    this.child(
                                        h_flex()
                                            .mt_1()
                                            .gap_1p5()
                                            .child(share_bar(info.color, fraction, cx))
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(11.))
                                                    .line_height(px(14.))
                                                    .text_color(quiet)
                                                    .child(share_words.clone()),
                                            ),
                                    )
                                })
                                .children(apps.map(|apps| apps.mt_1())),
                        )
                    }
                })
                .when(compact, |this| {
                    this.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_caption()
                            .text_color(ink)
                            .child(if col == 1 {
                                format!("{} {number}", info.label)
                            } else {
                                number.clone()
                            }),
                    )
                })
                .into_any_element()
        };
        let cards: Vec<AnyElement> = (0..3)
            .flat_map(|col| (0..lens[col]).map(move |ix| (col, ix)))
            .map(card)
            .collect();

        // The details of the focused card, opened beside it.
        let details = focused.filter(|_| open).map(|node| {
            let (col, ix) = node;
            let (top, _) = placement.cards[col][ix];
            let info = &nodes[col][ix];
            let flows = |incoming: bool| -> Vec<String> {
                edges
                    .iter()
                    .filter(|edge| {
                        let (from, to) = edge.ends();
                        if incoming { to == node } else { from == node }
                    })
                    .map(|edge| {
                        let (from, to) = edge.ends();
                        let other = if incoming { from } else { to };
                        format!(
                            "{}: {} tokens, {}",
                            nodes[other.0][other.1].label,
                            format_tokens(edge.tokens),
                            format_cost(edge.cost)
                        )
                    })
                    .collect()
            };
            let section = |title: &str, rows: Vec<String>| {
                (!rows.is_empty()).then(|| {
                    v_flex()
                        .gap_0p5()
                        .child(
                            div()
                                .text_eyebrow()
                                .text_color(quiet)
                                .child(title.to_string()),
                        )
                        .children(
                            rows.into_iter()
                                .map(|row| div().text_caption().text_color(ink).child(row)),
                        )
                })
            };
            let ui_out = ui.clone();
            let side = match col {
                2 => div().right(px(card_w + 8.)),
                1 => div()
                    .left(isonomic_ui::relative(0.5))
                    .ml(px(card_w / 2. + 8.)),
                _ => div().left(px(card_w + 8.)),
            };
            side.id(part("details".into()))
                .absolute()
                .top(px(top))
                .w(px(232.))
                .v_flex()
                .gap_2()
                .p_3()
                .rounded(corner::xl(cx))
                .bg(theme.popover)
                .border_1()
                .border_color(line)
                .shadow_lg()
                .role(Role::Dialog)
                .aria_label(format!("{} details", info.label))
                .occlude()
                .on_mouse_down_out(move |_, _, cx| {
                    ui_out.update(cx, |ui, cx| {
                        ui.open = false;
                        cx.notify();
                    });
                })
                .child(div().text_label().text_color(ink).child(info.label.clone()))
                .child(div().text_caption().text_color(quiet).child(format!(
                    "{} tokens · {}",
                    format_tokens(exact_tokens[col][ix]),
                    format_cost(exact_cost[col][ix])
                )))
                .when(col == 1, |this| {
                    this.when_some(self.models[ix].price, |this, price| {
                        this.child(
                            div()
                                .text_caption()
                                .text_color(quiet)
                                .child(format!("{} / 1K tokens", format_cost(price / 1_000.))),
                        )
                    })
                })
                .children(section("In", flows(true)))
                .children(section("Out", flows(false)))
        });

        let diagram = {
            let ui = ui.clone();
            let cards_at = placement.cards.clone();
            let card_keys = card_focus.clone();
            let diagram_focus = focus.clone();
            div()
                .id(part("diagram".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(format!(
                    "{}: {} tokens, {}",
                    self.title,
                    format_tokens(total_tokens),
                    format_cost(total_cost)
                ))
                .when_some(focused.map(describe), |this, words| {
                    this.aria_description(words)
                })
                .relative()
                .w_full()
                .h(px(placement.height))
                .rounded(corner::lg(cx))
                .focus_visible(|this| this.bg(ink.opacity(0.03)))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let on_card = (0..3).find_map(|col| {
                        card_keys[col]
                            .iter()
                            .position(|handle| handle.is_focused(window))
                            .map(|ix| (col, ix))
                    });
                    if on_card.is_none() && !diagram_focus.is_focused(window) {
                        return;
                    }
                    let key = event.keystroke.key.as_str();
                    let moved = ui.update(cx, |ui, cx| {
                        let at = on_card.or(ui.focused.filter(|n| n.1 < cards_at[n.0].len()));
                        let mut moved = None;
                        match (key, at) {
                            ("escape", _) => {
                                // A focused card stays lit, so only an open
                                // detail, a hover or a remembered card that is
                                // drawn without focus counts as a change.
                                let valid = |n: &(usize, usize)| n.1 < cards_at[n.0].len();
                                let remembered = ui.focused.filter(valid);
                                let changes = (ui.open && at.is_some())
                                    || ui.hovered.filter(valid).is_some()
                                    || (on_card.is_none() && remembered.is_some());
                                if !changes {
                                    return None;
                                }
                                ui.open = false;
                                ui.focused = None;
                                ui.hovered = None;
                            }
                            // On a card, its own keyboard click toggles it.
                            ("enter" | "space", Some(at)) if on_card.is_none() => {
                                ui.focused = Some(at);
                                ui.open = !ui.open;
                            }
                            ("up" | "down" | "left" | "right" | "home" | "end", None) => {
                                match step((0, 0), "home", &cards_at) {
                                    Some(first) => moved = Some(first),
                                    None => return None,
                                }
                            }
                            (_, Some(at)) => match step(at, key, &cards_at) {
                                Some(next) => moved = Some(next),
                                None => return None,
                            },
                            _ => return None,
                        }
                        if let Some(next) = moved {
                            ui.focused = Some(next);
                            ui.open = false;
                        }
                        cx.notify();
                        Some(moved)
                    });
                    let Some(moved) = moved else {
                        return;
                    };
                    if let Some((col, ix)) = moved
                        && let Some(handle) = card_keys[col].get(ix)
                    {
                        window.focus(handle, cx);
                    }
                    cx.stop_propagation();
                })
                .child(measure)
                .child(bands)
                .children(cards)
                .children(details)
        };

        let switch = {
            let make = |choice: FlowUnit, label: &'static str, spoken: &'static str| {
                let ui = ui.clone();
                let handler = self.on_unit_change.clone();
                let controlled = self.unit.is_some();
                Button::new(part(format!("unit-{label}")))
                    .ghost()
                    .xsmall()
                    .selected(unit == choice)
                    .label(label)
                    .accessibility_label(spoken)
                    .on_click(move |_, window, cx| {
                        if !controlled {
                            ui.update(cx, |ui, cx| {
                                ui.unit = choice;
                                cx.notify();
                            });
                        }
                        if let Some(handler) = &handler {
                            handler(choice, window, cx);
                        }
                    })
            };
            h_flex()
                .id(part("unit".into()))
                .role(Role::RadioGroup)
                .aria_label("Show tokens or cost")
                .gap_0p5()
                .child(make(FlowUnit::Tokens, "Tokens", "Tokens"))
                .child(make(FlowUnit::Cost, "$", "Cost in dollars"))
                .into_any_element()
        };

        let previous = match unit {
            FlowUnit::Tokens => self.previous.0,
            FlowUnit::Cost => self.previous.1,
        };
        // The change is a tinted pill: green when it went down.
        let badge = (!self.streaming)
            .then(|| change(total, previous))
            .flatten()
            .map(|(words, less)| {
                let tone = if less { theme.green } else { theme.red };
                div()
                    .debug_selector(|| "token-flow-change".into())
                    .flex_none()
                    .px(px(6.))
                    .pt(px(2.))
                    .pb(px(3.))
                    .rounded(corner::sm(cx))
                    .bg(tone.opacity(0.16))
                    .text_caption()
                    .line_height(px(15.))
                    .font_medium()
                    .text_color(tone)
                    .child(words)
            });
        let faint_rule = isonomic_ui::component::look::ink::hairline(cx);
        // The total in large figures, then its unit and the cost.
        let headline = h_flex()
            .items_baseline()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "token-flow-total".into())
                    .text_size(px(22.))
                    .line_height(px(26.))
                    .font_medium()
                    .text_color(ink)
                    .child(format_tokens(total_tokens)),
            )
            .child(
                div()
                    .text_caption()
                    .line_height(px(15.))
                    .text_color(quiet)
                    .child(if self.streaming {
                        "tokens so far"
                    } else {
                        "tokens"
                    }),
            )
            .child(div().w(px(1.)).h(px(12.)).bg(faint_rule))
            .child(
                div()
                    .text_caption()
                    .line_height(px(15.))
                    .text_color(quiet)
                    .child(format_cost(total_cost)),
            )
            .children(badge);

        let title_bar = h_flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .size(px(16.))
                    .rounded(corner::sm(cx))
                    .bg(theme.blue),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_label()
                    .line_height(px(16.))
                    .text_color(ink)
                    .child(self.title.clone()),
            )
            .child(switch);

        // One flat card.
        v_flex()
            .id(self.id.clone())
            .debug_selector(|| "token-flow-card".into())
            .w_full()
            .gap_3()
            .px_4()
            .py(px(14.))
            .rounded(theme.radius_lg)
            .bg(theme.background)
            .shadow(resting_shadow(cx))
            .child(title_bar)
            .child(headline)
            .child(diagram)
            .refine_style(&self.style)
    }
}

/// The least height a node needs to show its share bar.
const SHARE_BAR_ROOM: f32 = 56.;

/// A node card's corners: 2px tighter than the theme's large radius.
fn node_radius(large: Pixels) -> Pixels {
    (large - px(2.)).max(px(0.))
}

/// A node's raised shadow under the pointer.
fn resting_hover_shadow(cx: &App) -> Vec<isonomic_ui::BoxShadow> {
    isonomic_ui::component::look::surface::resting_hover(cx)
}

/// A node's share of the whole: a 63x4 track with the kind's colour filled
/// in to `fraction`.
fn share_bar(color: Hsla, fraction: f32, cx: &App) -> impl IntoElement {
    div()
        .flex_none()
        .w(px(63.))
        .h(px(4.))
        .rounded_full_style(cx)
        .bg(isonomic_ui::component::look::ink::wash_strong(cx))
        .child(
            div()
                .h_full()
                .w(px(63. * fraction.clamp(0., 1.)))
                .rounded(corner::xs(cx))
                .bg(color.opacity(0.75)),
        )
}

/// A band as a filled curve from `x0` to `x1`, `thick` px wide.
fn band_path(
    bounds: Bounds<Pixels>,
    x0: f32,
    x1: f32,
    leave: f32,
    arrive: f32,
    thick: f32,
) -> Option<isonomic_ui::Path<Pixels>> {
    let at = |x: f32, y: f32| point(bounds.left() + px(x), bounds.top() + px(y));
    let half = thick / 2.;
    let mid = (x0 + x1) / 2.;
    let mut path = PathBuilder::fill();
    path.move_to(at(x0, leave - half));
    path.cubic_bezier_to(
        at(x1, arrive - half),
        at(mid, leave - half),
        at(mid, arrive - half),
    );
    path.line_to(at(x1, arrive + half));
    path.cubic_bezier_to(
        at(x0, leave + half),
        at(mid, arrive + half),
        at(mid, leave + half),
    );
    path.close();
    path.build().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> (
        Vec<TokenSource>,
        Vec<TokenModel>,
        Vec<TokenOutcome>,
        Vec<TokenLink>,
    ) {
        (
            vec![
                TokenSource::new("system", "System prompt"),
                TokenSource::new("tools", "Tool results").kind(SourceKind::Tool),
            ],
            vec![
                TokenModel::new("big", "Big model").price(6.),
                TokenModel::new("small", "Small model").price(1.),
            ],
            vec![
                TokenOutcome::new("done", "Answered"),
                TokenOutcome::new("retry", "Retried").tone(OutcomeTone::Retried),
            ],
            vec![
                TokenLink::new("system", "big", 10_000.),
                TokenLink::new("tools", "big", 90_000.),
                TokenLink::new("tools", "small", 50_000.),
                TokenLink::new("big", "done", 80_000.),
                TokenLink::new("big", "retry", 20_000.),
                TokenLink::new("small", "done", 50_000.),
                // Same pair again adds up; a source straight to an outcome is dropped.
                TokenLink::new("big", "retry", 5_000.).cost(1.),
                TokenLink::new("system", "done", 1_000.),
            ],
        )
    }

    #[test]
    fn links_are_cleaned_priced_and_added_up() {
        let (s, m, o, l) = run();
        let edges = clean_links(&l, &s, &m, &o);
        assert_eq!(edges.len(), 6);
        let retry = edges
            .iter()
            .find(|e| e.stage == 1 && e.from == 0 && e.to == 1)
            .unwrap();
        assert_eq!(retry.tokens, 25_000.);
        assert!((retry.cost - (0.12 + 1.)).abs() < 1e-9);
        let tools_small = edges.iter().find(|e| e.stage == 0 && e.to == 1).unwrap();
        assert!((tools_small.cost - 0.05).abs() < 1e-9);
    }

    #[test]
    fn cards_fill_the_height_and_bands_stack_inside_them() {
        let (s, m, o, l) = run();
        let edges = clean_links(&l, &s, &m, &o);
        let values: Vec<f64> = edges.iter().map(|e| e.tokens).collect();
        let lens = [2, 2, 2];
        let sizes = node_values(&edges, &values, lens);
        // The big model takes in 100K and sends out 105K: the larger side.
        assert_eq!(sizes[1][0], 105_000.);
        let placed = place(&edges, &values, lens, 300., [CARD; 3]);
        assert_eq!(placed.height, 300.);
        for col in 0..3 {
            let (top, h) = *placed.cards[col].last().unwrap();
            assert!(top + h <= 300.01, "column {col} overflows");
            assert!(placed.cards[col][0].0 >= 0.);
        }
        for (ix, edge) in edges.iter().enumerate() {
            let (leave, _, thick) = placed.bands[ix];
            let (top, h) = placed.cards[edge.stage][edge.from];
            assert!(leave - thick / 2. >= top - 0.01 && leave + thick / 2. <= top + h + 0.01);
        }
        // Too many cards for the height: the diagram grows instead.
        let crowded = place(&edges, &values, [2, 2, 2], 60., [CARD; 3]);
        assert!(crowded.height >= 2. * CARD + GAP);
    }

    #[test]
    fn numbers_read_well() {
        assert_eq!(format_tokens(940.), "940");
        assert_eq!(format_tokens(9_400.), "9.4K");
        assert_eq!(format_tokens(9_000.), "9K");
        assert_eq!(format_tokens(182_400.), "182K");
        assert_eq!(format_tokens(1_240_000.), "1.2M");
        assert_eq!(format_cost(0.), "$0");
        assert_eq!(format_cost(0.004), "<$0.01");
        assert_eq!(format_cost(0.87), "$0.87");
        assert_eq!(format_cost(124.4), "$124");
        assert_eq!(
            change(88., Some(100.)),
            Some(("−12% vs last run".into(), true))
        );
        assert_eq!(
            change(110., Some(100.)),
            Some(("+10% vs last run".into(), false))
        );
        assert_eq!(change(1., None), None);
    }

    #[test]
    fn keys_walk_columns_and_paths_light_up() {
        let cards = [
            vec![(0., 40.), (100., 40.)],
            vec![(80., 40.)],
            vec![(0., 40.), (60., 40.), (200., 40.)],
        ];
        assert_eq!(step((0, 0), "down", &cards), Some((0, 1)));
        assert_eq!(step((0, 0), "up", &cards), None);
        assert_eq!(step((0, 1), "right", &cards), Some((1, 0)));
        assert_eq!(step((1, 0), "right", &cards), Some((2, 1)));
        assert_eq!(step((2, 2), "right", &cards), None);
        assert_eq!(step((2, 2), "home", &cards), Some((0, 0)));
        assert_eq!(step((0, 0), "end", &cards), Some((2, 2)));

        let (s, m, o, l) = run();
        let edges = clean_links(&l, &s, &m, &o);
        // The system prompt only feeds the big model: its path is its own band
        // and the big model's bands out, not the small model's.
        let lit = lit_edges(&edges, (0, 0));
        let lit_ids: Vec<(usize, usize, usize)> = edges
            .iter()
            .zip(&lit)
            .filter(|(_, on)| **on)
            .map(|(e, _)| (e.stage, e.from, e.to))
            .collect();
        assert_eq!(lit_ids, vec![(0, 0, 0), (1, 0, 0), (1, 0, 1)]);
    }
}
