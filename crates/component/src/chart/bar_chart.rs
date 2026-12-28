// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{hash::Hash, ops::RangeInclusive, rc::Rc};

use gpui::{
    AnyElement, App, Background, Bounds, Corners, ElementId, Hsla, IntoElement, LinearColorStop,
    Pixels, Point, SharedString, Size, TextAlign, Window, linear_gradient, point, px,
};

use crate::{
    ActiveTheme,
    plot::{
        AxisLabelPlacement, AxisLabelSide, AxisText, Grid, Plot, PlotAppear, PlotAxis, PlotLabel,
        label::{TEXT_GAP, TEXT_HEIGHT, TEXT_SIZE, Text, measure_text_width},
        scale::{PlotValue, Scale, ScaleBand, ScaleLinear},
        shape::{Bar, BarAlignment},
        tooltip::{CrossLine, PlotHover, Tooltip, TooltipState},
    },
};

use super::{
    AXIS_GAP, ChartAppear, MAX_BAND_WIDTH, TickFormat, TooltipContent, VALUE_AXIS_GAP,
    accessible_chart, build_band_labels, caller_id, format_tick, labeled_items, value_axis_gap,
};

/// How much the bars away from the hovered one fade, as a share of their opacity.
const HOVER_DIM: f32 = 0.45;

/// The hover a bar chart paints, sampled once per frame in [`Plot::hover`].
#[derive(Clone, Copy)]
struct BarHover {
    /// Cross-axis center of the highlight band, gliding between bars.
    center: f32,
    /// How far the hover has faded in.
    focus: f32,
}

pub struct BarChart<T, B, V>
where
    T: 'static,
    B: Eq + Hash + Into<SharedString> + 'static,
    V: PlotValue,
{
    accessibility_label: Option<SharedString>,
    accessibility_description: Option<SharedString>,
    data: Vec<T>,
    band: Option<Rc<dyn Fn(&T) -> B>>,
    value: Option<Rc<dyn Fn(&T) -> V>>,
    fill: Option<Rc<dyn Fn(&T, Bounds<f32>, Bounds<f32>, BarAlignment) -> Background>>,
    #[allow(clippy::type_complexity)]
    fill_gradient:
        Option<Rc<dyn Fn(&T, RangeInclusive<f32>, &dyn Fn(f32) -> f32) -> [LinearColorStop; 2]>>,
    tick_margin: usize,
    label: Option<Rc<dyn Fn(&T) -> SharedString>>,
    label_color: Option<Rc<dyn Fn(&T) -> Hsla>>,
    label_axis: bool,
    value_axis: bool,
    value_axis_label_placement: AxisLabelPlacement,
    value_tick_count: usize,
    value_tick_format: Option<TickFormat>,
    band_count: Option<usize>,
    band_tick_count: Option<usize>,
    grid: bool,
    grid_dashed: bool,
    alignment: BarAlignment,
    corner_radii: Corners<Pixels>,
    padding_inner: f32,
    padding_outer: f32,
    max_band_width: Pixels,
    min_length: f32,
    id: ElementId,
    interactive: bool,
    appear: ChartAppear,
    name: Option<SharedString>,
    tooltip_content: TooltipContent<T>,
    /// The label gaps of horizontal bars, measured in `prepaint` for the frame,
    /// so `tooltip_state` (which has no window) can keep the hover off the labels.
    horizontal_gaps: (f32, f32),
    /// The value-axis gutter of vertical bars, measured in `prepaint`; see
    /// [`value_axis_gap`].
    value_label_gap: f32,
    hover: Option<BarHover>,
}

/// The end a bar showing `value` reaches along the value axis, at least
/// `min_length` pixels from `zero`.
fn bar_end<V>(
    scale: &ScaleLinear<V>,
    value: V,
    zero: f32,
    alignment: BarAlignment,
    min_length: f32,
) -> Option<f32>
where
    V: PlotValue,
{
    let tick = scale.tick(&value)?;
    Some(extend_to_min_length(
        tick,
        zero,
        value < V::zero(),
        alignment,
        min_length,
    ))
}

/// Push a bar's value end away from `zero` until the bar is `min` pixels long,
/// in the direction its value grows for `alignment`.
fn extend_to_min_length(
    tick: f32,
    zero: f32,
    negative: bool,
    alignment: BarAlignment,
    min: f32,
) -> f32 {
    if (tick - zero).abs() >= min {
        return tick;
    }
    let grows_toward_origin = matches!(alignment, BarAlignment::Bottom | BarAlignment::Right);
    if grows_toward_origin != negative {
        zero - min
    } else {
        zero + min
    }
}

/// The two stops `fill` gives datum `d` with bar value `value`, mapped from the
/// chart's `range` onto the bar and clipped to it.
fn bar_gradient<T>(
    fill: &dyn Fn(&T, RangeInclusive<f32>, &dyn Fn(f32) -> f32) -> [LinearColorStop; 2],
    d: &T,
    value: f32,
    range: RangeInclusive<f32>,
) -> [LinearColorStop; 2] {
    let bar_lo = value.min(0.);
    let bar_span = (value.max(0.) - bar_lo).max(f32::EPSILON);
    let chart_to_bar = |chart_value: f32| (chart_value - bar_lo) / bar_span;
    clip_stops_to_bar(fill(d, range, &chart_to_bar))
}

/// Clip a two-stop gradient to bar-local `[0, 1]`, interpolating colors at the
/// clip points so the on-bar gradient matches the (possibly broader) gradient
/// the caller defined.
///
/// When a stop position falls outside `[0, 1]` (e.g. because `chart_to_bar`
/// returned a value past the bar's edge for a chart-relative gradient),
/// gpui's renderer would clamp the position and lose the gradient effect.
/// This function instead replaces such a stop with the color sampled along
/// the line through both stops at position `0.0` or `1.0`, preserving the
/// visual slice.
fn clip_stops_to_bar(stops: [LinearColorStop; 2]) -> [LinearColorStop; 2] {
    let [a, b] = stops;
    let p0 = a.percentage;
    let p1 = b.percentage;
    let lerp = |t: f32| -> Hsla {
        Hsla {
            h: a.color.h + (b.color.h - a.color.h) * t,
            s: a.color.s + (b.color.s - a.color.s) * t,
            l: a.color.l + (b.color.l - a.color.l) * t,
            a: a.color.a + (b.color.a - a.color.a) * t,
        }
    };
    let span = p1 - p0;
    let sample = |target: f32| -> Hsla {
        if span.abs() < f32::EPSILON {
            a.color
        } else {
            lerp((target - p0) / span)
        }
    };
    let new_a = if (0. ..=1.).contains(&p0) {
        a
    } else {
        LinearColorStop {
            color: sample(p0.clamp(0., 1.)),
            percentage: p0.clamp(0., 1.),
        }
    };
    let new_b = if (0. ..=1.).contains(&p1) {
        b
    } else {
        LinearColorStop {
            color: sample(p1.clamp(0., 1.)),
            percentage: p1.clamp(0., 1.),
        }
    };
    [new_a, new_b]
}

/// Whether a vertical bar's category label belongs below the zero line.
///
/// A bar grows away from the zero line, so its label goes on the side the bar
/// leaves empty. Which side that is flips with both the sign of the value and the
/// alignment. A zero-length bar counts as positive, which puts its label in the
/// axis gap rather than inside the plot.
fn label_below_zero_line(value: f32, alignment: BarAlignment) -> bool {
    (value < 0.) == (alignment == BarAlignment::Top)
}

/// `count` evenly spaced tick positions along the value axis.
///
/// Runs from `far` (the value domain's maximum) through `baseline` (its minimum)
/// inclusive, so the last position is the baseline. `count` is at least 2.
fn value_tick_positions(far: f32, baseline: f32, count: usize) -> Vec<f32> {
    let steps = (count - 1) as f32;
    (0..count)
        .map(|i| far + (baseline - far) * i as f32 / steps)
        .collect()
}

mod animation;
mod logic;
mod traits;

#[cfg(test)]
mod tests;
