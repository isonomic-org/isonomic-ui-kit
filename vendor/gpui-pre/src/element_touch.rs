//! Delivery of raw touches to elements.
//!
//! Every [`TouchEvent`] reaches the element listeners registered with
//! [`InteractiveElement::on_touch`](crate::InteractiveElement::on_touch)
//! before GPUI's gesture recognizer sees it. Each finger keeps its own
//! [`TouchId`], so an element sees every finger, not only the first.
//!
//! A touch is hit-tested where it started, occlusion-aware: every later event
//! of the same touch goes to the elements under that starting position, even
//! after the finger has moved off them. An element with an id that took the
//! started event keeps the touch to its end even if the layout under the
//! start changes; one without an id gets what lies under the start.
//!
//! An element claims a touch by calling
//! [`Window::prevent_default`](crate::Window::prevent_default) on its
//! [`TouchPhase::Started`] event. The recognizer then never sees that touch:
//! it yields no scroll, tap, long press or touch drag for it, and a fling in
//! progress stops as it would under a finger. A touch nobody claims goes on
//! to the recognizer exactly as before.

use crate::{GlobalElementId, Pixels, Point, TouchEvent, TouchId, TouchPhase};
use collections::FxHashMap;

/// The touches currently down, with where each started and whether an
/// element claimed it.
#[derive(Default)]
pub(crate) struct ElementTouches {
    touches: FxHashMap<TouchId, TrackedTouch>,
}

struct TrackedTouch {
    start_position: Point<Pixels>,
    claimed: bool,
    /// Elements with an id that took the started event: they keep the
    /// touch even if the layout under its start changes.
    receivers: Vec<GlobalElementId>,
}

impl ElementTouches {
    /// Records the event and returns the position to hit-test it at: where
    /// its touch started. A touch first seen after it started (the platform
    /// lost its start) is tracked from this event on.
    pub(crate) fn hit_position(&mut self, event: &TouchEvent) -> Point<Pixels> {
        if event.phase == TouchPhase::Started {
            self.touches.insert(
                event.id,
                TrackedTouch {
                    start_position: event.position,
                    claimed: false,
                    receivers: Vec::new(),
                },
            );
        }
        self.touches
            .entry(event.id)
            .or_insert_with(|| TrackedTouch {
                start_position: event.position,
                claimed: false,
                receivers: Vec::new(),
            })
            .start_position
    }

    /// Marks a touch as claimed by an element, for the rest of its life.
    pub(crate) fn claim(&mut self, id: TouchId) {
        if let Some(touch) = self.touches.get_mut(&id) {
            touch.claimed = true;
        }
    }

    /// Records that an element with an id took the touch's started event.
    pub(crate) fn add_receiver(&mut self, id: TouchId, element: &GlobalElementId) {
        if let Some(touch) = self.touches.get_mut(&id)
            && !touch.receivers.contains(element)
        {
            touch.receivers.push(element.clone());
        }
    }

    /// Whether an element with an id took the touch's started event.
    pub(crate) fn has_receiver(&self, id: TouchId, element: &GlobalElementId) -> bool {
        self.touches
            .get(&id)
            .is_some_and(|touch| touch.receivers.contains(element))
    }

    pub(crate) fn is_claimed(&self, id: TouchId) -> bool {
        self.touches.get(&id).is_some_and(|touch| touch.claimed)
    }

    /// Forgets a touch once it has ended or was cancelled.
    pub(crate) fn finish(&mut self, event: &TouchEvent) {
        if matches!(event.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
            self.touches.remove(&event.id);
        }
    }
}
