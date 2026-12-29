// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Token flow: where an agent run's tokens and money went, as a flow diagram
//! of cards. What filled the prompt sits on the left, the models in the
//! middle and what came of each call on the right. The cards are all the
//! same size, each with its share of the whole as a bar, and thin lines in
//! the colour of where they start join each card to the next.

use std::{cell::Cell, collections::HashMap, rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{TestSupportExt as _, Transition, transition};
use isonomic_ui::component::ThemeStyled as _;
use isonomic_ui::component::look::corner;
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

use crate::common::{KeyStopExt as _, dot_grid_mark, resting_shadow};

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

/// One card of the middle column.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenModel {
    id: SharedString,
    label: SharedString,
    price: Option<f64>,
    color: Option<Hsla>,
}

/// How a call ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutcomeTone {
    #[default]
    Delivered,
    Retried,
    Wasted,
}

/// One card of the right column.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenOutcome {
    id: SharedString,
    label: SharedString,
    tone: OutcomeTone,
    color: Option<Hsla>,
}

/// A band: from a source to a model, or from a model to an outcome.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenLink {
    from: SharedString,
    to: SharedString,
    tokens: f64,
    cost: Option<f64>,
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

mod render;
mod state;

#[cfg(test)]
mod tests;
