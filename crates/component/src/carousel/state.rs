// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{cell::OnceCell, time::Duration};

use gpui::{
    Along, App, Axis, Bounds, Context, EventEmitter, FocusHandle, Focusable, Pixels, Point,
    ScrollHandle, TouchPhase, px,
};

const POINTER_AXIS_LOCK_THRESHOLD: Pixels = px(2.);
// Keep this aligned with GPUI's OngoingScroll timeout. Some platforms only
// emit `Moved`, so a quiet period is the only signal that a new gesture began.
pub(super) const SCROLL_EVENT_SEPARATION: Duration = Duration::from_millis(28);

/// An event emitted when user interaction selects another carousel item.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CarouselEvent {
    /// The newly selected item index.
    Change(usize),
}

/// Bounds collected by [`super::CarouselContent`] after layout.
///
/// The bounds are kept in the content's unscrolled coordinate space.  Keeping
/// this geometry in the behavior state lets pointer, wheel, and keyboard
/// input all resolve to the same snap points without making the content own a
/// second copy of the selection state.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct CarouselGeometry {
    viewport: Option<Bounds<Pixels>>,
    frame: Option<Bounds<Pixels>>,
    items: Vec<Bounds<Pixels>>,
}

#[derive(Clone, Copy, Debug)]
struct PointerGesture {
    start_position: Point<Pixels>,
    start_offset: Point<Pixels>,
    start_index: Option<usize>,
    total_delta: Pixels,
    axis_locked: bool,
}

#[derive(Clone, Copy, Debug)]
struct ScrollGesture {
    start_offset: Point<Pixels>,
    start_index: Option<usize>,
    total_delta: Pixels,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LoopLayout {
    cycle_extent: Pixels,
    track_gap: Pixels,
    runway_extent: Pixels,
    runway_ready: bool,
}

/// Shared behavior state for every part of a [`super::Carousel`].
///
/// `CarouselState` intentionally owns behavior only.  The content and its
/// items provide presentation and layout, while this state owns selection,
/// orientation, looping, the shared scroll handle, and the input snapshots
/// used to settle gestures.  Programmatic setters are silent; user-facing
/// selection methods emit one [`CarouselEvent::Change`] for a successful
/// selection.
pub struct CarouselState {
    item_count: usize,
    selected_index: Option<usize>,
    axis: Axis,
    looping: bool,
    scroll_handle: ScrollHandle,
    geometry: CarouselGeometry,
    pointer_gesture: Option<PointerGesture>,
    scroll_gesture: Option<ScrollGesture>,
    ignore_scroll_until_quiet: bool,
    scroll_settle_epoch: usize,
    suppress_pointer_click: bool,
    motion_revision: usize,
    loop_layout: Option<LoopLayout>,
    geometry_has_runway: bool,
    loop_layout_removal_pending: bool,
    loop_motion_target: Option<Point<Pixels>>,
    wheel_burst_active: bool,
    wheel_burst_epoch: usize,
    focus_handle: OnceCell<FocusHandle>,
    focus_ring_suppressed: bool,
}

mod events;
mod layout;
mod logic;
mod scroll;

#[cfg(test)]
mod tests;
