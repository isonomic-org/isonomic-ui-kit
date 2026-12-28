use super::*;

impl CarouselState {
    /// Hides or restores the focus ring. Focus that arrives through the
    /// pointer keeps the arrow keys working without drawing the ring.
    pub(in super::super) fn suppress_focus_ring(&mut self, suppressed: bool) {
        self.focus_ring_suppressed = suppressed;
    }

    pub(in super::super) fn is_focus_ring_suppressed(&self) -> bool {
        self.focus_ring_suppressed
    }

    /// Returns whether the active pointer gesture has committed to this axis.
    pub(in super::super) fn is_pointer_drag_locked(&self) -> bool {
        self.pointer_gesture
            .is_some_and(|gesture| gesture.axis_locked)
    }

    /// Returns whether a cross-axis move cancelled this pointer sequence.
    ///
    /// The event surface uses this to stop the release during its bubble phase.
    /// Capture-phase handlers still run first, so descendant controls clear
    /// their pending press and ancestor gesture surfaces can finish.
    pub(in super::super) fn should_suppress_pointer_click(&self) -> bool {
        self.suppress_pointer_click
    }

    /// Begins a pointer drag and notifies the owning entity.
    pub(in super::super) fn begin_drag(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        let cancelled_scroll = self.scroll_gesture.is_some();
        let started = self.begin_drag_snapshot(position);
        if started {
            if cancelled_scroll {
                self.schedule_ignored_scroll_recovery(cx);
            }
            cx.notify();
        }
        started
    }

    /// Updates the active pointer drag after locking it to the carousel axis.
    /// Cross-axis drags cancel this gesture so an ancestor can handle them.
    pub(in super::super) fn update_drag(
        &mut self,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(mut gesture) = self.pointer_gesture else {
            return false;
        };

        let delta = position - gesture.start_position;
        let primary_delta = self.primary_delta(delta);
        if !gesture.axis_locked {
            let cross_axis_delta = self.cross_axis_delta(delta);
            if primary_delta.abs().max(cross_axis_delta.abs()) <= POINTER_AXIS_LOCK_THRESHOLD {
                return false;
            }
            if cross_axis_delta.abs() > primary_delta.abs() {
                self.pointer_gesture = None;
                self.suppress_pointer_click = true;
                cx.notify();
                return false;
            }
            gesture.axis_locked = true;
        }

        gesture.total_delta = primary_delta;
        self.pointer_gesture = Some(gesture);
        let mut offset = gesture.start_offset;
        let next = self.clamped_offset(self.primary_offset(offset) + primary_delta);
        self.set_primary_offset(&mut offset, next);
        let previous = self.scroll_handle.offset();
        self.scroll_handle.set_offset(offset);
        self.normalize_loop_coordinate();
        let changed = self.scroll_handle.offset() != previous;
        if changed {
            cx.notify();
        }
        true
    }

    /// Finishes a pointer drag by selecting the nearest item and settling the
    /// handle to its snap point.
    pub(in super::super) fn finish_drag(&mut self, cx: &mut Context<Self>) -> bool {
        let suppressed_click = std::mem::take(&mut self.suppress_pointer_click);
        let Some(gesture) = self.pointer_gesture.take() else {
            if suppressed_click {
                cx.notify();
            }
            return false;
        };
        self.finish_snapshot(
            gesture.start_offset,
            gesture.start_index,
            gesture.total_delta,
            cx,
        )
    }

    /// Applies a precise trackpad delta and remembers the gesture's start.
    /// Returns whether the delta moved the handle or can be consumed by a
    /// looping carousel.
    pub(in super::super) fn handle_scroll_delta(
        &mut self,
        axis: Axis,
        delta: Pixels,
        phase: TouchPhase,
        cx: &mut Context<Self>,
    ) -> bool {
        if axis != self.axis || self.item_count < 2 {
            return false;
        }

        self.rebase_pending_loop_motion();

        if self.ignore_scroll_until_quiet {
            match phase {
                TouchPhase::Started => {
                    self.ignore_scroll_until_quiet = false;
                    self.invalidate_scroll_settle();
                }
                TouchPhase::Ended | TouchPhase::Cancelled => {
                    self.ignore_scroll_until_quiet = false;
                    self.invalidate_scroll_settle();
                    return false;
                }
                TouchPhase::Moved => {
                    self.schedule_ignored_scroll_recovery(cx);
                    return false;
                }
            }
        }

        if matches!(phase, TouchPhase::Started) && self.scroll_gesture.is_some() {
            self.finish_scroll(false, cx);
        }

        if self.scroll_gesture.is_none() {
            self.pointer_gesture = None;
            self.scroll_gesture = Some(ScrollGesture {
                start_offset: self.scroll_handle.offset(),
                start_index: self.selected_index,
                total_delta: px(0.),
            });
        }

        if let Some(gesture) = self.scroll_gesture.as_mut() {
            gesture.total_delta += delta;
        } else {
            return false;
        }

        let mut offset = self.scroll_handle.offset();
        let previous = offset;
        let next = self.clamped_offset(self.primary_offset(offset) + delta);
        self.set_primary_offset(&mut offset, next);
        self.scroll_handle.set_offset(offset);
        self.normalize_loop_coordinate();
        let moved = self.scroll_handle.offset() != previous;
        if moved {
            cx.notify();
        }
        if matches!(phase, TouchPhase::Started | TouchPhase::Moved) {
            self.schedule_scroll_settle(cx);
        }
        moved || self.runtime_looping()
    }

    /// Applies one mouse-wheel notch.  Line deltas carry no touch phases, so
    /// the events within one quiet period form a burst that the first event
    /// assigns: a step keeps the whole burst here, while a burst that cannot
    /// step belongs to an ancestor scroller.
    pub(in super::super) fn handle_wheel_step(
        &mut self,
        axis: Axis,
        delta: Pixels,
        cx: &mut Context<Self>,
    ) -> bool {
        if axis != self.axis || delta == px(0.) {
            return false;
        }
        if self.ignore_scroll_until_quiet {
            self.schedule_ignored_scroll_recovery(cx);
            return false;
        }
        if self.wheel_burst_active {
            self.schedule_wheel_burst_end(cx);
            return true;
        }

        let stepped = if delta > px(0.) {
            self.select_previous(cx)
        } else {
            self.select_next(cx)
        };
        if stepped {
            self.wheel_burst_active = true;
            self.schedule_wheel_burst_end(cx);
        } else {
            self.ignore_scroll_until_quiet = true;
            self.schedule_ignored_scroll_recovery(cx);
        }
        stepped
    }

    pub(super) fn cancel_interactions(&mut self, cx: &mut Context<Self>) {
        let cancelled_scroll = self.scroll_gesture.is_some();
        self.pointer_gesture = None;
        self.scroll_gesture = None;
        self.invalidate_scroll_settle();
        if cancelled_scroll {
            self.ignore_scroll_until_quiet = true;
            self.schedule_ignored_scroll_recovery(cx);
        }
    }

    pub(super) fn cancel_user_interaction(&mut self, cx: &mut Context<Self>) {
        let was_interacting = self.is_interacting();
        self.cancel_interactions(cx);
        if was_interacting {
            cx.notify();
        }
    }

    pub(super) fn begin_drag_snapshot(&mut self, position: Point<Pixels>) -> bool {
        self.suppress_pointer_click = false;
        if self.item_count < 2 {
            return false;
        }
        self.rebase_pending_loop_motion();
        self.pointer_gesture = Some(PointerGesture {
            start_position: position,
            start_offset: self.scroll_handle.offset(),
            start_index: self.selected_index,
            total_delta: px(0.),
            axis_locked: false,
        });
        if self.scroll_gesture.is_some() {
            self.ignore_scroll_until_quiet = true;
        }
        self.scroll_gesture = None;
        self.invalidate_scroll_settle();
        true
    }
}

impl EventEmitter<CarouselEvent> for CarouselState {}

impl Focusable for CarouselState {
    /// The keyboard focus shared by every part: the root tracks it, and a
    /// clicked control moves focus here so the arrow keys keep working.
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.focus_handle.get_or_init(|| cx.focus_handle()).clone()
    }
}
