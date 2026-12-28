// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Boundary displacement only: the list keeps its clamped logical position.

use crate::overscroll::Overscroll;
use crate::{OngoingScrollExt as _, ScrollbarHandle};
use gpui::{
    AnyElement, App, Bounds, ContentMask, DispatchPhase, Element, ElementId, Global,
    GlobalElementId, Hitbox, HitboxBehavior, HitboxId, InspectorElementId, IntoElement, LayoutId,
    OngoingScroll, Pixels, ScrollDelta, ScrollEvent, TouchPhase, Window, point, px,
};
#[cfg(not(target_family = "wasm"))]
use std::time::Instant;
use std::{cell::RefCell, rc::Rc, time::Duration};
#[cfg(target_family = "wasm")]
use web_time::Instant;

/// Motion tokens for [`ScrollBounce`]: how far a drag stretches the viewport
/// past an edge, and how quickly a released edge returns.
///
/// Base plays the stretch and the return; the feel belongs to the caller.
/// The default is tuned to feel like a `UIScrollView` bounce on iOS and
/// Android, and like an `NSScrollView` bounce elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollBounceMotion {
    tracking: f32,
    response: Duration,
    max_stretch: Option<f32>,
}

/// Adds vertical touch overscroll to an existing scroll viewport.
///
/// The child owns layout, content, and ordinary scrolling; `handle` must be the
/// child's scroll handle. Only unused vertical deltas stretch the viewport.
/// The stable `id` owns gesture and spring state. Change it when replacing the
/// document. Put fixed chrome (scrollbars, toolbars) outside this wrapper.
///
/// Enabled by default where the platform's own scroll views bounce: iOS,
/// Android and macOS. Reduced motion disables displacement. Keyboard and
/// focus remain owned by the child. No colors, padding, or dimensions are
/// imposed.
///
/// Nested scroll areas follow the platform: the innermost one under the
/// pointer takes the whole gesture, at its ends too, and bounces there
/// rather than handing the rest to the area around it. A disabled
/// `ScrollBounce` still scrolls its child and keeps the gesture from the
/// areas around it; it only stops at the ends instead of stretching.
pub struct ScrollBounce {
    id: ElementId,
    handle: Rc<dyn ScrollbarHandle>,
    child: AnyElement,
    enabled: bool,
    scroll_wheel: bool,
    motion: ScrollBounceMotion,
    on_scroll: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
}

#[derive(Default)]
struct State {
    physics: Physics,
    overscroll: Overscroll,
    sampled_at: Option<Instant>,
    ongoing_scroll: OngoingScroll,
    short_drag_distance: Option<f32>,
    last_wheel_at: Option<Instant>,
    /// Sign of the stream being suppressed, when it is known to be momentum
    /// that cannot reverse. `None` suppresses both directions.
    suppressed_direction: Option<f32>,
}

// GPUI starts a normal touch pan only after its 8 px touch slop, but a touch
// catching a fling starts at zero displacement. A short catch should stop the
// old fling rather than turn a few fast pixels into a new one.
const CATCH_DRAG_SLOP: f32 = 8.;

// Momentum arrives once per frame until it stops, so a longer silence means
// the suppressed stream has ended. Smooth-scrolling mouse drivers on macOS
// send precise deltas with no phase: they never send the `Started` that
// otherwise ends suppression, and would stay locked after one bounce.
const MOMENTUM_GAP: Duration = Duration::from_millis(250);

/// Which scroll area under the pointer takes the current wheel event.
///
/// Capture runs from the outside in, so every area that could scroll writes
/// itself here before its child paints, and the innermost one is the last
/// to write. Each then acts, from the inside out, only if it is still the
/// one written.
#[derive(Default)]
struct ScrollOwner(Option<HitboxId>);

/// Take the current wheel event from the scroll areas around `hitbox`.
/// Call it in the capture phase, from a listener registered before the
/// children paint, whenever the area would scroll for the event.
pub(crate) fn claim_scroll(hitbox: HitboxId, cx: &mut App) {
    cx.default_global::<ScrollOwner>().0 = Some(hitbox);
}

fn owns_scroll(hitbox: HitboxId, cx: &App) -> bool {
    cx.try_global::<ScrollOwner>()
        .is_some_and(|owner| owner.0 == Some(hitbox))
}

/// `ScrollbarHandle` has no `max_offset`; recover it from the definition
/// `content_size = viewport + max_offset`. Both dispatch phases clamp against
/// this bound and must agree on it.
fn max_scroll_extent(handle: &dyn ScrollbarHandle) -> Pixels {
    (handle.content_size().height - handle.viewport_bounds().size.height).max(px(0.))
}

#[doc(hidden)]
pub struct ScrollBouncePrepaintState {
    state: Rc<RefCell<State>>,
    hitbox: Hitbox,
}

/// The largest outward speed, at most `speed`, that lets an edge at
/// `position` go no farther out than `max`.
///
/// The edge then follows `(position + speed * t) * e^(-ωt)`, which peaks at
/// `speed / ω * e^(ω * position / speed - 1)` when the speed is enough to
/// carry it outward at all.
fn limit_throw(position: f32, speed: f32, omega: f32, max: f32) -> f32 {
    let peak = |speed: f32| {
        if speed <= omega * position {
            position
        } else {
            speed / omega * (omega * position / speed - 1.).exp()
        }
    };
    if peak(speed) <= max {
        return speed;
    }
    let (mut low, mut high) = (0., speed);
    for _ in 0..24 {
        let mid = (low + high) / 2.;
        if peak(mid) <= max {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

/// The stretch past an edge and its return, shared with the input's own
/// scrolling.
#[derive(Default)]
pub(crate) struct Physics {
    position: f32,
    velocity: f32,
    dragging: bool,
    suppress_momentum: bool,
    extent: f32,
    motion: ScrollBounceMotion,
}

mod render;
mod state;

#[cfg(test)]
mod tests;
