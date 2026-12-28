// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::TestSupportExt as _;
use std::ops::Range;

use gpui::{
    AccessibleAction, Along, AnyElement, App, AppContext as _, Axis, Bounds, Context, Div,
    DragMoveEvent, Empty, Entity, EntityId, EventEmitter, FocusHandle, HitboxBehavior,
    InteractiveElement, IntoElement, KeyDownEvent, Keystroke, MouseButton, MouseDownEvent,
    Orientation, ParentElement, Pixels, Point, Render, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, TouchDragEvent, TouchPhase, Window,
    accesskit::ActionData, div, prelude::FluentBuilder as _, px,
};

use crate::{
    LayoutDirection, a11y_disabled::A11yDisabledExt as _, element_ext::ElementExt,
    geometry::AxisExt, pressable::PressableExt as _,
};

/// Events emitted by the [`SliderState`].
pub enum SliderEvent {
    /// Emitted continuously while the slider value is being changed by the user.
    Change(SliderValue),
    /// Emitted once when the user releases the slider after a drag or click, and after
    /// each step from the keyboard or an assistive technology.
    Release(SliderValue),
}

/// The value of the slider, can be a single value or a range of values.
///
/// - Can from a f32 value, which will be treated as a single value.
/// - Or from a (f32, f32) tuple, which will be treated as a range of values.
///
/// The default value is `SliderValue::Single(0.0)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SliderValue {
    Single(f32),
    Range(f32, f32),
}

/// The scale mode of the slider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SliderScale {
    /// Linear scale where values change uniformly across the slider range.
    /// This is the default mode.
    #[default]
    Linear,
    /// Logarithmic scale where the distance between values increases exponentially.
    ///
    /// This is useful for parameters that have a large range of values where smaller
    /// changes are more significant at lower values. Common examples include:
    ///
    /// - Volume controls (human hearing perception is logarithmic)
    /// - Frequency controls (musical notes follow a logarithmic scale)
    /// - Zoom levels
    /// - Any parameter where you want finer control at lower values
    ///
    /// # For example
    ///
    /// ```
    /// use isonomic_ui_base::slider::{SliderScale, SliderState};
    ///
    /// let slider = SliderState::new()
    ///     .min(1.0)    // Must be > 0 for logarithmic scale
    ///     .max(1000.0)
    ///     .scale(SliderScale::Logarithmic);
    /// ```
    ///
    /// - Moving the slider 1/3 of the way will yield ~10
    /// - Moving it 2/3 of the way will yield ~100
    /// - The full range covers 3 orders of magnitude evenly
    Logarithmic,
}

/// State of the [`Slider`].
pub struct SliderState {
    min: f32,
    max: f32,
    step: f32,
    value: SliderValue,
    /// When is single value mode, only `end` is used, the start is always 0.0.
    percentage: Range<f32>,
    /// The bounds of the slider after rendered.
    bounds: Bounds<Pixels>,
    scale: SliderScale,
    /// Tracks whether the user is currently interacting with the slider so we
    /// only emit [`SliderEvent::Release`] after a real press/drag.
    dragging: bool,
    /// The touch drag this slider claimed, while one is live.
    touch_drag: Option<TouchDrag>,
}

/// A touch drag claimed by a slider.
#[derive(Clone, Copy)]
struct TouchDrag {
    /// Identifies the gesture: every event of one drag carries the same start.
    start_position: Point<Pixels>,
    /// Whether it moves the range start thumb.
    is_start: bool,
}

/// Steps Page Up and Page Down move the thumb.
const PAGE_STEPS: f32 = 10.;

/// How far a key moves the thumb: an arrow `step`, Page Up and Page Down ten of them, Home
/// and End the whole `range`. `None` for any other key and for a key held with a modifier.
fn key_delta(keystroke: &Keystroke, axis: Axis, rtl: bool, step: f32, range: f32) -> Option<f32> {
    if keystroke.modifiers.modified() {
        return None;
    }
    // A horizontal slider grows to the left in a right-to-left layout.
    let toward_end = if axis.is_horizontal() && rtl {
        -step
    } else {
        step
    };
    match keystroke.key.as_str() {
        "right" => Some(toward_end),
        "left" => Some(-toward_end),
        "up" => Some(step),
        "down" => Some(-step),
        "pageup" => Some(step * PAGE_STEPS),
        "pagedown" => Some(-step * PAGE_STEPS),
        "home" => Some(-range),
        "end" => Some(range),
        _ => None,
    }
}

/// Whether `step` divides the range into steps: a positive finite number.
fn is_step(step: f32) -> bool {
    step > 0. && step.is_finite()
}

/// `value` on the nearest step counted from `min`, kept inside the range. A step that is
/// not a positive finite number leaves the value continuous.
fn snap_to_step(value: f32, min: f32, max: f32, step: f32) -> f32 {
    if !is_step(step) {
        return value;
    }
    (min + ((value - min) / step).round() * step)
        .min(max)
        .max(min)
}

/// Whether `value` can be stepped inside `min..=max`: not for a NaN value or bound, a
/// `min` above `max`, or a range whose start is past its end.
fn steppable(value: SliderValue, min: f32, max: f32) -> bool {
    let (start, end) = (value.start(), value.end());
    min <= max && !start.is_nan() && !end.is_nan() && (!value.is_range() || start <= end)
}

/// `value` with its end, or with `start` a range's start, moved by `delta` and snapped to
/// `step` counted from `min`, inside `min..=max` and without passing the other thumb. A
/// value that is not [`steppable`] comes back unchanged.
fn step_thumb(
    value: SliderValue,
    start: bool,
    delta: f32,
    min: f32,
    max: f32,
    step: f32,
) -> SliderValue {
    if !steppable(value, min, max) {
        return value;
    }
    let current = if start && value.is_range() {
        value.start()
    } else {
        value.end()
    };
    thumb_value_at(value, start, current + delta, min, max, step)
}

fn thumb_value_at(
    mut value: SliderValue,
    start: bool,
    target: f32,
    min: f32,
    max: f32,
    step: f32,
) -> SliderValue {
    let next = snap_to_step(target, min, max, step).min(max).max(min);
    if start && value.is_range() {
        value.set_start(next);
    } else {
        value.set_end(next);
    }
    value
}

#[derive(Clone)]
struct DragThumb((EntityId, bool));

#[derive(Clone)]
struct DragSlider(EntityId);

/// An unstyled slider behavior root.
///
/// Applications provide the track, range, and thumb presentation as children.
#[derive(IntoElement)]
pub struct Slider {
    state: Entity<SliderState>,
    axis: Axis,
    disabled: bool,
    accessibility_label: Option<SharedString>,
    accessibility_value: Option<SharedString>,
    focus: Option<FocusHandle>,
    base: Div,
    children: Vec<AnyElement>,
}

/// An unstyled track that records the geometry used to map pointer positions.
#[derive(IntoElement)]
pub struct SliderTrack {
    state: Entity<SliderState>,
    axis: Axis,
    disabled: bool,
    base: Div,
    children: Vec<AnyElement>,
}

/// An unstyled slider indicator that records the value-mapping bounds.
#[derive(IntoElement)]
pub struct SliderIndicator {
    state: Entity<SliderState>,
    base: Div,
    children: Vec<AnyElement>,
}

/// An unstyled draggable slider thumb.
#[derive(IntoElement)]
pub struct SliderThumb {
    state: Entity<SliderState>,
    axis: Axis,
    start: bool,
    disabled: bool,
    base: Div,
    children: Vec<AnyElement>,
}

mod events;
mod render;
mod state;

#[cfg(test)]
mod tests;
