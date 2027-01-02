// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Latency range: how fast an agent answers, hour by hour. Every hour is a
//! bar from its median (p50) to its 95th percentile (p95); the part above a
//! target turns coral, warming to orange, and the latest hour stands out in blue.

use std::{rc::Rc, time::Duration};

use isonomic_ui::assets::IconName as CatalogIcon;
use isonomic_ui::base::{TestSupportExt as _, Transition, transition};
use isonomic_ui::component::look::corner;
use isonomic_ui::component::{
    ActiveTheme as _, Colorize as _, Icon, StyledExt as _, TextRole as _, h_flex, v_flex,
};
use isonomic_ui::{
    Animation, AnimationExt as _, App, ElementId, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, div, linear_color_stop,
    linear_gradient, prelude::FluentBuilder as _, px,
};

use crate::common::{figure_beside, raised_icon_tile, shell, shell_header_with_tile};

type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;
type MsFormat = Rc<dyn Fn(f64) -> String>;

/// Height of the plot.
const PLOT: f32 = 96.;
/// Widest a bar is drawn; the hours share what is left as air.
const BAR: f32 = 8.;
/// Labels under the plot, at most.
const MAX_LABELS: usize = 6;

/// One hour of answers.
#[derive(Clone, Debug, PartialEq)]
pub struct LatencyPoint {
    /// Unique per point; plain hours like "14" read as 14:00.
    pub label: SharedString,
    pub p50: f64,
    pub p95: f64,
    pub runs: Option<u32>,
}

impl LatencyPoint {
    pub fn new(label: impl Into<SharedString>, p50: f64, p95: f64) -> Self {
        Self {
            label: label.into(),
            p50,
            p95,
            runs: None,
        }
    }

    pub fn runs(mut self, runs: u32) -> Self {
        self.runs = Some(runs);
        self
    }
}

/// "840ms", "2.4s", "12s".
pub fn format_ms(ms: f64) -> String {
    if ms < 1000. {
        format!("{}ms", ms.round() as u64)
    } else if ms < 10_000. {
        format!("{:.1}s", ms / 1000.)
    } else {
        format!("{}s", (ms / 1000.).round() as u64)
    }
}

/// The span from the middle answer to the slow end, sharing one unit:
/// "0.7 \u{2013} 1.2s".
fn range_words(point: &LatencyPoint, format: &MsFormat) -> String {
    let (low, high) = (format(point.p50), format(point.p95));
    let unit = |words: &str| {
        words
            .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.')
            .to_string()
    };
    if unit(&low) == unit(&high) {
        let bare = low.trim_end_matches(unit(&low).as_str());
        format!("{bare} \u{2013} {high}")
    } else {
        format!("{low} \u{2013} {high}")
    }
}

/// Plain hours read as times of day.
pub fn hour_label(label: &str) -> String {
    match label.parse::<u8>() {
        Ok(hour) if hour < 24 => format!("{hour:02}:00"),
        _ => label.to_string(),
    }
}

/// Points with broken values left out and p95 below p50 turned round.
pub fn clean_points(points: &[LatencyPoint]) -> Vec<LatencyPoint> {
    points
        .iter()
        .filter(|point| {
            point.p50.is_finite() && point.p95.is_finite() && point.p50 >= 0. && point.p95 >= 0.
        })
        .map(|point| LatencyPoint {
            p50: point.p50.min(point.p95),
            p95: point.p50.max(point.p95),
            ..point.clone()
        })
        .collect()
}

/// The top of the scale: room above the usual hours (their 90th percentile
/// of p95) and the target, so one outlier does not flatten the rest.
pub fn scale_top(points: &[LatencyPoint], target: Option<f64>) -> f64 {
    let mut highs: Vec<f64> = points.iter().map(|point| point.p95).collect();
    highs.sort_by(f64::total_cmp);
    let usual = if highs.is_empty() {
        0.
    } else {
        highs[((highs.len() - 1) as f64 * 0.9).round() as usize]
    };
    let top = usual.max(target.unwrap_or(0.)).max(1.) * 1.15;
    // Round up to a tidy step so the target line does not wander.
    let step = 10f64.powf(top.log10().floor()) / 2.;
    (top / step).ceil() * step
}

/// Which labels show: about six, counted back from now.
pub fn labelled(len: usize) -> Vec<bool> {
    let every = len.div_ceil(MAX_LABELS).max(1);
    (0..len).map(|ix| (len - 1 - ix) % every == 0).collect()
}

/// Moves the picked hour; `None` lets go.
fn step(current: Option<usize>, key: &str, len: usize) -> Option<Option<usize>> {
    let last = len.checked_sub(1)?;
    Some(match key {
        "right" => Some(current.map_or(last, |at| (at + 1).min(last))),
        "left" => Some(current.map_or(last, |at| at.saturating_sub(1))),
        "home" => Some(0),
        "end" => Some(last),
        "escape" => None,
        _ => return None,
    })
}

fn describe(point: &LatencyPoint, target: Option<f64>, format: &MsFormat) -> String {
    let mut words = format!(
        "{}: p50 {}, p95 {}",
        hour_label(&point.label),
        format(point.p50),
        format(point.p95)
    );
    if let Some(runs) = point.runs {
        words.push_str(&format!(", {runs} runs"));
    }
    if target.is_some_and(|target| point.p95 > target) {
        words.push_str(", above target");
    }
    words
}

/// How fast an agent answers, as a card.
#[derive(IntoElement)]
pub struct LatencyRange {
    id: ElementId,
    style: StyleRefinement,
    title: SharedString,
    points: Vec<LatencyPoint>,
    target: Option<f64>,
    action_label: SharedString,
    on_action: Option<ActionHandler>,
    format: MsFormat,
}

impl LatencyRange {
    pub fn new(id: impl Into<ElementId>, points: impl IntoIterator<Item = LatencyPoint>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            title: "Latency range".into(),
            points: points.into_iter().collect(),
            target: None,
            action_label: "Open".into(),
            on_action: None,
            format: Rc::new(format_ms),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    /// The p95 to stay under, in ms.
    pub fn target(mut self, target: f64) -> Self {
        self.target = (target.is_finite() && target > 0.).then_some(target);
        self
    }

    pub fn on_action(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action_label = label.into();
        self.on_action = Some(Rc::new(handler));
        self
    }

    pub fn format_ms(mut self, format: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Rc::new(format);
        self
    }
}

impl Styled for LatencyRange {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for LatencyRange {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let part = |name: String| ElementId::NamedChild(self.id.clone().into(), name.into());
        let points = clean_points(&self.points);
        let len = points.len();
        let target = self.target;
        let format = self.format.clone();

        let picked_state = window.use_keyed_state(part("picked".into()), cx, |_, _| None::<usize>);
        let focus = window
            .use_keyed_state(part("focus".into()), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let picked = picked_state.read(cx).filter(|at| *at < len);
        let top = transition(
            part("top".into()),
            scale_top(&points, target) as f32,
            Transition::new(Duration::from_millis(240)),
            window,
            cx,
        ) as f64;
        let strengths: Vec<f32> = (0..len)
            .map(|ix| {
                transition(
                    part(format!("dim-{ix}")),
                    if picked.is_some_and(|at| at != ix) {
                        0.35
                    } else {
                        1.
                    },
                    Transition::new(Duration::from_millis(140)),
                    window,
                    cx,
                )
            })
            .collect();

        let theme = cx.theme();
        let (cyan, blue) = (theme.cyan, theme.blue);
        let pink = theme.magenta.mix_oklab(theme.red, 0.45);
        // Time over the target runs coral, warming to orange at the tip.
        let coral = theme.red.mix_oklab(theme.magenta, 0.7);
        let coral_top = theme.red.mix_oklab(theme.yellow, 0.7);
        let quiet = theme.muted_foreground;
        let grid = theme.foreground.opacity(0.06);
        let cut = theme.background;

        let y = move |ms: f64| (ms.min(top) / top) as f32 * PLOT;
        let shown = labelled(len);
        let bars: Vec<(f32, f32, f32, bool, bool, f32)> = points
            .iter()
            .enumerate()
            .map(|(ix, point)| {
                let low = y(point.p50);
                let high = y(point.p95);
                let over = target.map_or(high, |target| y(target).clamp(low, high));
                let clipped = point.p95 > top;
                let now = ix + 1 == len;
                // The oldest hours fade out at the left edge.
                let edge: f32 = [0.35, 0.6, 0.85].get(ix).copied().unwrap_or(1.);
                (low, over, high, clipped, now, edge.min(1.) * strengths[ix])
            })
            .collect();

        let pointed = picked_state.clone();
        let plot = div()
            .id(part("plot".into()))
            .relative()
            .h(px(PLOT))
            .w_full()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(1.))
                    .bg(grid),
            )
            .when_some(target, |this, target| {
                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(px(y(target)))
                        .h(px(1.))
                        .bg(pink.opacity(0.7)),
                )
            })
            .with_animation(
                part("grow".into()),
                Animation::new(Duration::from_millis(600)).with_easing(|t| 1. - (1. - t).powi(3)),
                move |this, grown| {
                    this.child(
                        h_flex()
                            .absolute()
                            .inset_0()
                            .items_end()
                            .gap(px(3.))
                            .children(bars.iter().enumerate().map(
                                |(ix, &(low, over, high, clipped, now, strength))| {
                                    // Bars grow out from their middle.
                                    let mid = (low + high) / 2.;
                                    let grow = |at: f32| mid + (at - mid) * grown;
                                    let (low, over, high) = (grow(low), grow(over), grow(high));
                                    let calm = if now { blue } else { cyan.opacity(0.42) };
                                    let pointed = pointed.clone();
                                    let bar = div()
                                        .relative()
                                        .h_full()
                                        .w_full()
                                        .max_w(px(BAR))
                                        .opacity(strength)
                                        .child(
                                            div()
                                                .absolute()
                                                .left_0()
                                                .right_0()
                                                .bottom(px(low))
                                                .h(px((over - low).max(2.)))
                                                .rounded(px(BAR / 2.))
                                                .bg(calm),
                                        )
                                        .when(high > over + 0.5, |this| {
                                            this.child(
                                                div()
                                                    .absolute()
                                                    .left_0()
                                                    .right_0()
                                                    .bottom(px(over))
                                                    .h(px(high - over))
                                                    .rounded(px(BAR / 2.))
                                                    .bg(linear_gradient(
                                                        0.,
                                                        linear_color_stop(coral_top, 1.),
                                                        linear_color_stop(coral, 0.),
                                                    )),
                                            )
                                        })
                                        .when(clipped, |this| {
                                            // A small break where the bar is cut.
                                            this.child(
                                                div()
                                                    .absolute()
                                                    .left_0()
                                                    .right_0()
                                                    .top(px(6.))
                                                    .h(px(2.))
                                                    .bg(cut),
                                            )
                                        });
                                    // The whole column answers the pointer, not
                                    // only the slim bar in it.
                                    div()
                                        .id(("hour", ix))
                                        .flex()
                                        .flex_1()
                                        .h_full()
                                        .justify_center()
                                        .on_hover(move |over, _, cx| {
                                            pointed.update(cx, |picked, cx| {
                                                if *over {
                                                    *picked = Some(ix);
                                                } else if *picked == Some(ix) {
                                                    *picked = None;
                                                }
                                                cx.notify();
                                            })
                                        })
                                        .child(bar)
                                },
                            )),
                    )
                },
            );

        let labels = h_flex()
            .gap(px(3.))
            .children(points.iter().enumerate().map(|(ix, point)| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .justify_center()
                    .when(ix == 0, |this| this.justify_start())
                    .when(ix + 1 == len, |this| this.justify_end())
                    .text_caption()
                    .text_color(quiet)
                    .whitespace_nowrap()
                    .when(shown[ix], |this| this.child(hour_label(&point.label)))
            }));

        // The figure beside the chart is the hour picked, else the latest.
        let shown_point = picked.and_then(|at| points.get(at)).or(points.last());
        let over_target =
            shown_point.is_some_and(|point| target.is_some_and(|target| point.p95 > target));
        let tag: SharedString = match picked.and_then(|at| points.get(at)) {
            Some(point) => hour_label(&point.label).into(),
            None => "NOW".into(),
        };
        let tag_value = shown_point.map(|point| {
            (
                SharedString::from(format(point.p95)),
                crate::common::readable(
                    if over_target { theme.danger } else { pink },
                    theme.background,
                    cx,
                ),
            )
        });
        let value = shown_point.map_or("\u{2013}".to_string(), |point| range_words(point, &format));
        let note = match (shown_point, target) {
            (None, _) => "No answers yet".to_string(),
            (Some(_), Some(target)) if over_target => format!("Over {} target", format(target)),
            (Some(_), Some(target)) => format!("Under {} target", format(target)),
            (Some(_), None) => "Half to 95% of answers".to_string(),
        };
        let summary = format!(
            "{} hours of answer times. {}",
            len,
            points
                .last()
                .map(|now| describe(now, target, &format))
                .unwrap_or_default()
        );
        let description = picked
            .and_then(|at| points.get(at))
            .map(|point| describe(point, target, &format));

        let chart = {
            v_flex()
                .id(part("chart".into()))
                .test_support()
                .track_focus(&focus)
                .role(Role::Group)
                .aria_label(summary)
                .when_some(description, |this, words| this.aria_description(words))
                .gap_2()
                .rounded(corner::lg(cx))
                .focus_visible(|this| this.bg(grid))
                .on_key_down(move |event: &KeyDownEvent, _, cx| {
                    let key = event.keystroke.key.as_str();
                    let current = *picked_state.read(cx);
                    if let Some(next) = step(current, key, len) {
                        picked_state.update(cx, |picked, cx| {
                            *picked = next;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                })
                .child(plot)
                .child(labels)
        };

        let action = self.on_action.clone().map(|handler| {
            crate::common::shell_action(
                part("action".into()),
                self.action_label.clone(),
                move |window, cx| handler(window, cx),
            )
            .into_any_element()
        });

        shell(cx)
            .id(self.id.clone())
            .max_w(px(520.))
            .child(shell_header_with_tile(
                Some(raised_icon_tile(
                    Icon::new(CatalogIcon::Activity).text_color(pink),
                    cx,
                )),
                crate::common::shell_action_title(self.title.clone()),
                None,
                action,
                cx,
            ))
            .child(figure_beside(tag, tag_value, value, note, chart, cx))
            .refine_style(&self.style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_in_ms_then_seconds() {
        assert_eq!(format_ms(840.), "840ms");
        assert_eq!(format_ms(2_400.), "2.4s");
        assert_eq!(format_ms(12_400.), "12s");
        assert_eq!(hour_label("14"), "14:00");
        assert_eq!(hour_label("Mon"), "Mon");
    }

    #[test]
    fn broken_points_are_dropped_and_reversed_ones_turned_round() {
        let points = clean_points(&[
            LatencyPoint::new("1", 900., 400.),
            LatencyPoint::new("2", f64::NAN, 400.),
            LatencyPoint::new("3", -1., 400.),
        ]);
        assert_eq!(points.len(), 1);
        assert_eq!((points[0].p50, points[0].p95), (400., 900.));
    }

    #[test]
    fn one_outlier_does_not_set_the_scale() {
        let mut points: Vec<LatencyPoint> = (0..20)
            .map(|hour| LatencyPoint::new(hour.to_string(), 300., 1000.))
            .collect();
        points.push(LatencyPoint::new("20", 300., 30_000.));
        let top = scale_top(&points, Some(1_500.));
        assert!(top >= 1_500. && top < 3_000., "{top}");
    }

    #[test]
    fn labels_count_back_from_now() {
        let shown = labelled(24);
        assert!(shown[23]);
        assert_eq!(shown.iter().filter(|shown| **shown).count(), 6);
        assert_eq!(step(None, "left", 24), Some(Some(23)));
        assert_eq!(step(Some(0), "left", 24), Some(Some(0)));
        assert_eq!(step(Some(4), "escape", 24), Some(None));
    }
}
