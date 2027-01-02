// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fallback route view: one request finding a target that answers.
//!
//! A request can go to several targets in a fixed order: models, providers,
//! regions. This view sets them in a column of cards between the request on
//! the left and the response on the right, each with what happened to it, so it is plain which one answered
//! and why the ones before it did not. Every state is written out, not only
//! coloured.

use std::{rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::PressableExt as _;
use isonomic_ui::component::PressTintExt as _;
use isonomic_ui::component::TextRole as _;
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, button::Button, h_flex, look,
    v_flex,
};
use isonomic_ui::{
    App, Bounds, BoxShadow, ElementId, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, canvas, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::common::{EscapeLetsGoExt as _, dashed_wire, pixel_mark, resting_shadow};

/// What happened to one target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptStatus {
    /// Not tried yet.
    Waiting,
    /// Being tried now.
    Trying,
    /// Tried, and it did not answer.
    Failed,
    /// Tried, and it answered.
    Answered,
    /// Never tried, because an earlier target answered.
    Skipped,
}

/// One target of the route, in the order it is tried.
#[derive(Debug, Clone)]
pub struct RouteAttempt {
    name: SharedString,
    provider: Option<SharedString>,
    status: AttemptStatus,
    note: Option<SharedString>,
    elapsed: Option<Duration>,
    cost: Option<SharedString>,
    tries: Option<usize>,
}

impl RouteAttempt {
    /// Create a target that waits for its turn.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            provider: None,
            status: AttemptStatus::Waiting,
            note: None,
            elapsed: None,
            cost: None,
            tries: None,
        }
    }

    /// Say where the target runs.
    pub fn provider(mut self, provider: impl Into<SharedString>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    /// Set what happened to the target.
    pub fn status(mut self, status: AttemptStatus) -> Self {
        self.status = status;
        self
    }

    /// Say why, in place of the plain status words: the error of a failed
    /// attempt, for example.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Set how long the attempt took, or has taken so far.
    pub fn elapsed(mut self, elapsed: Duration) -> Self {
        self.elapsed = Some(elapsed);
        self
    }

    /// Set what the attempt cost, already formatted.
    pub fn cost(mut self, cost: impl Into<SharedString>) -> Self {
        self.cost = Some(cost.into());
        self
    }

    /// Set how many times the target was tried, drawn as a strip of small
    /// blocks. Without it a target that was tried shows one block.
    pub fn tries(mut self, tries: usize) -> Self {
        self.tries = Some(tries);
        self
    }
}

/// Where the whole route stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// Nothing has been tried.
    Idle,
    /// The target at this position is being tried.
    Trying(usize),
    /// The target at this position answered.
    Answered(usize),
    /// Every target was tried and none answered.
    AllFailed,
    /// Some failed and the rest have not been tried yet.
    Between(usize),
}

/// Where the route stands, from the targets' statuses.
fn outcome(statuses: &[AttemptStatus]) -> Outcome {
    if let Some(ix) = statuses
        .iter()
        .position(|status| *status == AttemptStatus::Answered)
    {
        return Outcome::Answered(ix);
    }
    if let Some(ix) = statuses
        .iter()
        .position(|status| *status == AttemptStatus::Trying)
    {
        return Outcome::Trying(ix);
    }
    let failed = statuses
        .iter()
        .filter(|status| **status == AttemptStatus::Failed)
        .count();
    if failed == 0 {
        Outcome::Idle
    } else if failed == statuses.len() {
        Outcome::AllFailed
    } else {
        Outcome::Between(failed)
    }
}

/// A duration in a few characters: "660 ms", "1.6 s", "1 m 05 s".
fn elapsed_words(elapsed: Duration) -> String {
    let millis = elapsed.as_millis();
    if millis < 1000 {
        format!("{millis} ms")
    } else if millis < 60_000 {
        format!("{:.1} s", elapsed.as_secs_f32())
    } else {
        let seconds = elapsed.as_secs();
        format!("{} m {:02} s", seconds / 60, seconds % 60)
    }
}

type RetryHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A request, the targets it tries in order, and the response.
#[derive(IntoElement)]
pub struct FallbackRouteView {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    route: Option<SharedString>,
    attempts: Vec<RouteAttempt>,
    total_cost: Option<SharedString>,
    on_retry: Option<RetryHandler>,
}

impl FallbackRouteView {
    /// Create a view with a heading: what was asked.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: title.into(),
            route: None,
            attempts: Vec::new(),
            total_cost: None,
            on_retry: None,
        }
    }

    /// Name the route the request takes, shown on the request row.
    pub fn route(mut self, route: impl Into<SharedString>) -> Self {
        self.route = Some(route.into());
        self
    }

    /// Add a target after the ones already added.
    pub fn attempt(mut self, attempt: RouteAttempt) -> Self {
        self.attempts.push(attempt);
        self
    }

    /// Set what the whole request has cost, already formatted.
    pub fn total_cost(mut self, cost: impl Into<SharedString>) -> Self {
        self.total_cost = Some(cost.into());
        self
    }

    /// Offer to try again once every target has failed.
    pub fn on_retry(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(handler));
        self
    }
}

impl Styled for FallbackRouteView {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Width of the request and response nodes.
const END_W: f32 = 156.;
/// Height of the request and response nodes.
const END_H: f32 = 52.;
/// Width of the space the links curve across.
const LINK_W: f32 = 48.;
/// Size of one target card.
const CARD_W: f32 = 332.;
const CARD_H: f32 = 70.;
/// Segments in the meter along a target card's foot.
const METER: usize = 36;
/// Space between the dots of the tray's grid.
const DOT_STEP: f32 = 12.;
/// Space between target cards.
const CARD_GAP: f32 = 10.;

/// How many tries a target shows in its strip: one once it has been tried.
fn tries(attempt: &RouteAttempt) -> usize {
    attempt.tries.unwrap_or(match attempt.status {
        AttemptStatus::Waiting | AttemptStatus::Skipped => 0,
        _ => 1,
    })
}

/// How many of the meter's segments are lit for a target: a few per try
/// while it is trying, all of them once it has answered or failed.
fn meter_lit(status: AttemptStatus, tries: usize) -> usize {
    match status {
        AttemptStatus::Trying => (5 * tries.max(1)).min(METER),
        AttemptStatus::Answered | AttemptStatus::Failed => METER,
        AttemptStatus::Waiting | AttemptStatus::Skipped => 0,
    }
}

/// Paint the tray's dot grid: a quiet backdrop for the flow.
fn paint_dots(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let step = px(DOT_STEP);
    let size = px(1.5);
    let mut y = bounds.top() + step / 2.;
    while y < bounds.bottom() {
        let mut x = bounds.left() + step / 2.;
        while x < bounds.right() {
            window.paint_quad(isonomic_ui::fill(
                Bounds::new(point(x, y), isonomic_ui::size(size, size)),
                color,
            ));
            x += step;
        }
        y += step;
    }
}

/// Paint an S-shaped link from one point to another, level at both ends;
/// dashed when the link has not been tried.
fn paint_link(
    from: isonomic_ui::Point<Pixels>,
    to: isonomic_ui::Point<Pixels>,
    color: Hsla,
    dashed: bool,
    window: &mut Window,
) {
    let mid = point((from.x + to.x) / 2., (from.y + to.y) / 2.);
    if dashed {
        let f = |p: isonomic_ui::Point<Pixels>| (f32::from(p.x), f32::from(p.y));
        let (a, m, b) = (f(from), f(mid), f(to));
        let quad = |p0: (f32, f32), c: (f32, f32), p1: (f32, f32), t: f32| {
            let u = 1. - t;
            (
                u * u * p0.0 + 2. * u * t * c.0 + t * t * p1.0,
                u * u * p0.1 + 2. * u * t * c.1 + t * t * p1.1,
            )
        };
        let steps = 16;
        let mut points: Vec<(f32, f32)> = (0..=steps)
            .map(|i| quad(a, (m.0, a.1), m, i as f32 / steps as f32))
            .collect();
        points.extend((1..=steps).map(|i| quad(m, (m.0, b.1), b, i as f32 / steps as f32)));
        dashed_wire(&points, 1.25, (3., 3.), color, window);
        return;
    }
    let mut path = PathBuilder::stroke(px(1.25));
    path.move_to(from);
    path.curve_to(mid, point(mid.x, from.y));
    path.curve_to(to, point(mid.x, to.y));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

impl RenderOnce for FallbackRouteView {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let corner_md = corner::md(cx);
        let corner_hair = corner::hair(cx);
        let corner_full = corner::full(cx);
        let theme = cx.theme();
        let ink = theme.foreground;
        let card_bg = theme.background;
        let accent = theme.info;
        let success = theme.success;
        let danger = theme.danger;
        let radius_lg = theme.radius_lg;
        let mono = theme.mono_font_family.clone();
        let strong = look::ink::strong(cx);
        let subtle = ink.opacity(0.45);
        let secondary = crate::common::readable(subtle, look::ink::wash_strong(cx), cx);
        let (_, held) = isonomic_ui::component::press_fills(card_bg, cx);
        let card_detail = crate::common::readable(look::ink::faint(cx), held, cx);
        let idle_link = ink.opacity(0.14);
        let tray = look::ink::tray(cx);
        let resting = resting_shadow(cx);
        let dots = ink.opacity(0.07);
        let wash = look::ink::wash(cx);

        let statuses: Vec<AttemptStatus> =
            self.attempts.iter().map(|attempt| attempt.status).collect();
        let count = statuses.len();
        let outcome = outcome(&statuses);
        let total: Duration = self
            .attempts
            .iter()
            .filter_map(|attempt| attempt.elapsed)
            .sum();
        // The first target still waiting is the one that goes next.
        let next = statuses
            .iter()
            .position(|status| *status == AttemptStatus::Waiting)
            .filter(|_| !matches!(outcome, Outcome::Answered(_)));

        let summary = match outcome {
            Outcome::Idle => "Not started".to_string(),
            Outcome::Trying(ix) => format!("Attempt {} of {count}", ix + 1),
            Outcome::Between(failed) => format!("{failed} of {count} failed so far"),
            Outcome::Answered(ix) => format!("Answered on try {} of {count}", ix + 1),
            Outcome::AllFailed => format!("All {count} failed"),
        };

        // Colours of the links into and out of each card.
        let link_in: Vec<(Hsla, bool)> = statuses
            .iter()
            .map(|status| match status {
                AttemptStatus::Failed => (danger.opacity(0.38), false),
                AttemptStatus::Trying => (accent.opacity(0.30), false),
                AttemptStatus::Answered => (success.opacity(0.38), false),
                _ => (idle_link, true),
            })
            .collect();
        // Only an answer reaches the response; every other way out is dashed.
        let link_out: Vec<(Hsla, bool)> = statuses
            .iter()
            .map(|status| match status {
                AttemptStatus::Answered => (success.opacity(0.38), false),
                _ => (idle_link, true),
            })
            .collect();
        // Where each card's middle sits, from the middle of the column.
        let card_mid = move |bounds: Bounds<Pixels>, ix: usize| {
            let column = count as f32 * CARD_H + count.saturating_sub(1) as f32 * CARD_GAP;
            bounds.center().y - px(column / 2.) + px(ix as f32 * (CARD_H + CARD_GAP) + CARD_H / 2.)
        };
        let links_in = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let from = point(bounds.left(), bounds.center().y);
                for (ix, (color, dashed)) in link_in.iter().enumerate() {
                    let to = point(bounds.right(), card_mid(bounds, ix));
                    paint_link(from, to, *color, *dashed, window);
                }
            },
        )
        .flex_none()
        .w(px(LINK_W))
        .h_full();
        let links_out = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                let to = point(bounds.right(), bounds.center().y);
                for (ix, (color, dashed)) in link_out.iter().enumerate() {
                    let from = point(bounds.left(), card_mid(bounds, ix));
                    paint_link(from, to, *color, *dashed, window);
                }
            },
        )
        .flex_none()
        .w(px(LINK_W))
        .h_full();

        // The request and the response sit on small cards at either end, each
        // with its mark in a tile.
        let end_node = |selector: &'static str,
                        name: &'static str,
                        detail: SharedString,
                        mono_detail: bool,
                        icon: CatalogIcon,
                        icon_color: Hsla| {
            h_flex()
                .debug_selector(move || selector.into())
                .flex_none()
                .w(px(END_W))
                .min_h(px(END_H))
                .px_2p5()
                .gap_2()
                .rounded(radius_lg)
                .bg(card_bg)
                .shadow(resting.clone())
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(24.))
                        .rounded(corner_md)
                        .bg(wash)
                        .text_color(icon_color)
                        .child(Icon::new(icon).size(px(14.))),
                )
                .child(
                    v_flex()
                        .min_w_0()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_label()
                                .line_height(px(16.))
                                .text_color(strong)
                                .child(name),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_color(secondary)
                                .map(|this| {
                                    if mono_detail {
                                        this.font_family(mono.clone())
                                            .text_size(px(10.))
                                            .line_height(px(11.))
                                    } else {
                                        this.text_size(px(11.)).line_height(px(14.))
                                    }
                                })
                                .child(detail),
                        ),
                )
        };

        // A pressed card opens a line under the flow with all it knows,
        // which the card itself truncates; pressing it again or Escape closes
        // it.
        let picked_state = window.use_keyed_state((self.id.clone(), "picked"), cx, |_, _| {
            Option::<usize>::None
        });
        let picked = picked_state.read(cx).filter(|ix| *ix < self.attempts.len());
        let mut picked_line = None;
        let attempts: Vec<_> = self
            .attempts
            .iter()
            .enumerate()
            .map(|(ix, attempt)| {
                let (color, words) = match attempt.status {
                    AttemptStatus::Waiting if next == Some(ix) => (card_detail, "Next in line"),
                    AttemptStatus::Waiting => (card_detail, "Waiting"),
                    AttemptStatus::Trying => (accent, "Trying now"),
                    AttemptStatus::Failed => (danger, "Failed"),
                    AttemptStatus::Answered => (success, "Answered"),
                    AttemptStatus::Skipped => (card_detail, "Not reached"),
                };
                let words = attempt.note.clone().unwrap_or_else(|| words.into());
                let is_picked = picked == Some(ix);
                if is_picked {
                    picked_line = Some(
                        [
                            Some(format!("{}. {}", ix + 1, attempt.name)),
                            attempt.provider.as_ref().map(|p| p.to_string()),
                            Some(words.to_string()),
                            attempt.elapsed.map(elapsed_words),
                            attempt.cost.as_ref().map(|c| format!("cost {c}")),
                        ]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" \u{b7} "),
                    );
                }
                let rests = matches!(
                    attempt.status,
                    AttemptStatus::Waiting | AttemptStatus::Skipped
                );
                let focus = window
                    .use_keyed_state(
                        ElementId::NamedChild(self.id.clone().into(), format!("card-{ix}").into()),
                        cx,
                        |_, cx| cx.focus_handle().tab_stop(true),
                    )
                    .read(cx)
                    .clone();
                // The numbered badge says where the target sits in the order.
                let (badge_bg, badge_ink) = match attempt.status {
                    AttemptStatus::Failed => (danger, card_bg),
                    AttemptStatus::Trying => (accent, card_bg),
                    AttemptStatus::Answered => (success, card_bg),
                    _ => (card_bg, subtle),
                };
                let tile = div()
                    .relative()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(26.))
                    .rounded(corner_md)
                    .bg(card_bg)
                    .shadow(resting.clone())
                    .child(pixel_mark(
                        ElementId::NamedChild(self.id.clone().into(), format!("mark-{ix}").into()),
                        &attempt.name,
                        ink.opacity(0.7).opacity(if rests { 0.6 } else { 1. }),
                        attempt.status == AttemptStatus::Trying,
                        false,
                        3.,
                    ))
                    .child(
                        div()
                            .debug_selector(move || format!("fallback-badge-{ix}"))
                            .absolute()
                            .bottom(px(-4.))
                            .right(px(-4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(13.))
                            .rounded(corner_full)
                            .bg(badge_bg)
                            .when(badge_bg == card_bg, |this| this.shadow(resting.clone()))
                            .text_size(px(8.5))
                            .line_height(px(13.))
                            .font_medium()
                            .text_color(crate::common::readable(badge_ink, badge_bg, cx))
                            .child((ix + 1).to_string()),
                    );
                // A meter along the card's foot: lit as far as the target got.
                let lit = meter_lit(attempt.status, tries(attempt));
                let lit_color = match attempt.status {
                    AttemptStatus::Failed => danger.opacity(0.55),
                    AttemptStatus::Trying => accent,
                    AttemptStatus::Answered => success.opacity(0.7),
                    _ => idle_link,
                };
                let meter = h_flex().gap(px(2.)).h(px(4.)).children((0..METER).map(|n| {
                    div().flex_1().h_full().rounded(corner_hair).bg(if n < lit {
                        lit_color
                    } else {
                        idle_link.opacity(0.5)
                    })
                }));
                let label = format!(
                    "{} {}, {}",
                    attempt.name,
                    attempt.provider.clone().unwrap_or_default(),
                    words
                );
                div()
                    .id(ElementId::NamedChild(
                        self.id.clone().into(),
                        format!("target-{ix}").into(),
                    ))
                    .debug_selector(move || format!("fallback-card-{ix}"))
                    .track_focus(&focus)
                    .role(Role::Button)
                    .aria_label(label)
                    .aria_expanded(is_picked)
                    .pressable(true)
                    .press_tint_on(card_bg, cx)
                    .on_click({
                        let picked_state = picked_state.clone();
                        move |_, _, cx| {
                            picked_state.update(cx, |picked, cx| {
                                *picked = if *picked == Some(ix) { None } else { Some(ix) };
                                cx.notify();
                            })
                        }
                    })
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .w_full()
                    .h(px(CARD_H))
                    .px_3()
                    .pt(px(12.))
                    .rounded(radius_lg)
                    .bg(card_bg)
                    .shadow(resting.clone())
                    .when(attempt.status == AttemptStatus::Trying, |this| {
                        this.border_1().border_color(accent.opacity(0.30))
                    })
                    .focus_visible(|this| {
                        this.shadow(vec![
                            BoxShadow {
                                color: accent.opacity(0.7),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(0.),
                                spread_radius: px(6.),
                                inset: false,
                            },
                            BoxShadow {
                                color: tray_ground(card_bg, tray),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(0.),
                                spread_radius: px(4.),
                                inset: false,
                            },
                        ])
                    })
                    .child(tile)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_baseline()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(12.5))
                                            .line_height(px(15.))
                                            .font_medium()
                                            .text_color(if rests {
                                                look::ink::muted(cx)
                                            } else {
                                                strong
                                            })
                                            .child(attempt.name.clone()),
                                    )
                                    .children(attempt.provider.clone().map(|provider| {
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(11.))
                                            .line_height(px(14.))
                                            .text_color(card_detail)
                                            .child(provider)
                                    })),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .line_height(px(14.))
                                    .text_color(crate::common::readable(color, held, cx))
                                    .child(words),
                            )
                            .child(div().mt(px(6.)).child(meter)),
                    )
                    .child(
                        v_flex()
                            .flex_none()
                            .items_end()
                            .gap(px(3.))
                            .text_size(px(11.5))
                            .line_height(px(14.))
                            // The time sits over the cost, each on its own line.
                            .child(
                                div().text_color(strong).child(
                                    attempt.elapsed.map_or("\u{2013}".into(), elapsed_words),
                                ),
                            )
                            .children(
                                attempt
                                    .cost
                                    .clone()
                                    .map(|cost| div().text_color(card_detail).child(cost)),
                            ),
                    )
                    .into_any_element()
            })
            .collect();

        let answer: SharedString = match outcome {
            Outcome::Answered(ix) => format!("from {}", self.attempts[ix].name).into(),
            Outcome::AllFailed => "No answer".into(),
            _ => "Waiting".into(),
        };
        let retry = self
            .on_retry
            .clone()
            .filter(|_| outcome == Outcome::AllFailed && count > 0)
            .map(|handler| {
                Button::new((self.id.clone(), "retry"))
                    .outline()
                    .small()
                    .icon(IconName::RotateCw)
                    .label("Try again")
                    .on_click(move |_, window, cx| handler(window, cx))
            });

        let summary_dot = match outcome {
            Outcome::Trying(_) => accent,
            Outcome::Answered(_) => success,
            Outcome::Between(_) | Outcome::AllFailed => danger,
            Outcome::Idle => subtle,
        };
        let hairline = look::ink::hairline(cx);
        let rule = move || div().flex_none().w(px(1.)).h(px(12.)).bg(hairline);
        // The title and the totals sit above the card.
        let title_bar = h_flex()
            .debug_selector(|| "fallback-title".into())
            .min_h(px(28.))
            .gap_2()
            .child(
                div()
                    .flex_none()
                    .text_label()
                    .line_height(px(16.))
                    .text_color(strong)
                    .child(self.title.clone()),
            )
            .child(div().flex_1())
            // The attempt count leads the totals, marked with a dot in the
            // route's state colour; thin rules part the figures.
            .child(
                h_flex()
                    .min_w_0()
                    .gap_1p5()
                    .text_caption()
                    .line_height(px(15.))
                    .text_color(secondary)
                    .child(
                        div()
                            .flex_none()
                            .size(px(6.))
                            .rounded(corner_full)
                            .bg(summary_dot),
                    )
                    .child(div().min_w_0().truncate().child(summary)),
            )
            .when(!total.is_zero(), |this| {
                this.child(rule()).child(
                    h_flex()
                        .flex_none()
                        .gap_1()
                        .text_caption()
                        .line_height(px(15.))
                        .text_color(secondary)
                        .child(Icon::new(IconName::Time).size(px(12.)).text_color(subtle))
                        .child(elapsed_words(total)),
                )
            })
            .children(self.total_cost.clone().map(|cost| {
                h_flex().flex_none().gap_2().child(rule()).child(
                    div()
                        .text_caption()
                        .line_height(px(15.))
                        .text_color(secondary)
                        .child(cost),
                )
            }))
            .children(retry);

        let close_pick = picked_state;
        v_flex()
            .id(self.id.clone())
            .role(Role::Group)
            .aria_label(self.title.clone())
            .on_key_down(move |event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape"
                    && !event.keystroke.modifiers.modified()
                    && picked.is_some()
                {
                    close_pick.update(cx, |picked, cx| {
                        *picked = None;
                        cx.notify();
                    });
                    cx.stop_propagation();
                }
            })
            .escape_lets_go()
            .w_full()
            .max_w(px(2. * (END_W + LINK_W) + CARD_W + 32.))
            .gap(px(10.))
            .text_color(ink)
            .text_body()
            .child(title_bar)
            .child(
                h_flex()
                    .debug_selector(|| "fallback-flow".into())
                    .relative()
                    .items_center()
                    .p_4()
                    .rounded(radius_lg + px(2.))
                    .bg(tray_ground(card_bg, tray))
                    .border(px(0.5))
                    .border_color(look::ink::hairline(cx))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| paint_dots(bounds, dots, window),
                        )
                        .absolute()
                        .inset_0(),
                    )
                    .child(end_node(
                        "fallback-request",
                        "Request",
                        self.route.clone().unwrap_or_default(),
                        true,
                        CatalogIcon::Route,
                        accent,
                    ))
                    .child(links_in)
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .max_w(px(CARD_W))
                            .gap(px(CARD_GAP))
                            .children(attempts),
                    )
                    .child(links_out)
                    .child(end_node(
                        "fallback-response",
                        "Response",
                        answer,
                        false,
                        CatalogIcon::Chat,
                        subtle,
                    )),
            )
            .children(picked_line.map(|line| {
                div()
                    .px_1()
                    .text_caption()
                    .text_color(secondary)
                    .child(line)
            }))
            .refine_style(&self.style)
    }
}

/// The flat ground the cards sit on: the card colour with the tray's wash
/// laid over it, so a focus ring can cut a clean gap into it.
fn tray_ground(card: Hsla, tray: Hsla) -> Hsla {
    look::mix(card, tray.opacity(1.), tray.a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use AttemptStatus::{Answered, Failed, Skipped, Trying, Waiting};

    #[test]
    fn the_route_stands_where_its_targets_stand() {
        assert_eq!(outcome(&[Waiting, Waiting]), Outcome::Idle);
        assert_eq!(outcome(&[Failed, Trying, Waiting]), Outcome::Trying(1));
        assert_eq!(outcome(&[Failed, Waiting, Waiting]), Outcome::Between(1));
        assert_eq!(outcome(&[Failed, Answered, Skipped]), Outcome::Answered(1));
        assert_eq!(outcome(&[Failed, Failed]), Outcome::AllFailed);
        assert_eq!(outcome(&[]), Outcome::Idle);
    }

    #[test]
    fn an_answer_counts_even_while_another_target_is_marked_trying() {
        assert_eq!(outcome(&[Trying, Answered]), Outcome::Answered(1));
    }

    #[test]
    fn durations_read_in_the_right_unit() {
        assert_eq!(elapsed_words(Duration::from_millis(660)), "660 ms");
        assert_eq!(elapsed_words(Duration::from_millis(1600)), "1.6 s");
        assert_eq!(elapsed_words(Duration::from_secs(65)), "1 m 05 s");
    }
}
