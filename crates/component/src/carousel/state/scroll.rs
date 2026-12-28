use super::*;

impl CarouselState {
    /// Returns the shared scroll handle used by the content viewport.
    pub(in super::super) fn scroll_handle(&self) -> &ScrollHandle {
        &self.scroll_handle
    }

    /// Returns whether a trackpad gesture is being tracked.
    pub(in super::super) fn has_scroll_gesture(&self) -> bool {
        self.scroll_gesture.is_some()
    }

    /// Returns a monotonic key for motion that must be rebased immediately.
    ///
    /// Ordinary adjacent selection and a loop wrap leave this value unchanged.
    /// It advances only when the scroll coordinate is silently rebased to an
    /// equivalent cycle, letting the content start a fresh spring at the same
    /// visual position.
    pub(in super::super) fn motion_revision(&self) -> usize {
        self.motion_revision
    }

    /// Returns the target used by content motion. During a boundary wrap this
    /// is the equivalent snap in the adjacent runway cycle.
    pub(in super::super) fn motion_target_for(&self, index: usize) -> Option<Point<Pixels>> {
        self.loop_motion_target
            .filter(|_| self.selected_index == Some(index))
            .or_else(|| self.snap_target_for(index))
    }

    /// Silently returns a settled virtual target to the middle cycle.
    pub(in super::super) fn settle_loop_motion(
        &mut self,
        rendered: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<Point<Pixels>> {
        let target = self.loop_motion_target?;
        if (self.primary_offset(rendered) - self.primary_offset(target)).abs() > px(0.01) {
            return None;
        }

        let selected = self.selected_index?;
        self.loop_motion_target = None;
        let real_target = self.snap_target_for(selected)?;
        self.scroll_handle.set_offset(real_target);
        self.motion_revision = self.motion_revision.wrapping_add(1);
        cx.notify();
        Some(real_target)
    }

    /// Finishes a precise trackpad gesture.  Cancelled gestures restore the
    /// original offset and never emit a selection event.
    pub(in super::super) fn finish_scroll(
        &mut self,
        cancelled: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        self.invalidate_scroll_settle();
        if self.ignore_scroll_until_quiet {
            self.ignore_scroll_until_quiet = false;
            return false;
        }
        let Some(gesture) = self.scroll_gesture.take() else {
            return false;
        };
        if cancelled {
            self.scroll_handle.set_offset(gesture.start_offset);
            cx.notify();
            return false;
        }

        self.finish_snapshot(
            gesture.start_offset,
            gesture.start_index,
            gesture.total_delta,
            cx,
        )
    }

    /// Hands a trackpad gesture that began at an edge to an ancestor scroller
    /// until it ends or goes quiet.
    pub(in super::super) fn defer_scroll_to_ancestor(&mut self, cx: &mut Context<Self>) {
        self.scroll_gesture = None;
        self.invalidate_scroll_settle();
        self.ignore_scroll_until_quiet = true;
        self.schedule_ignored_scroll_recovery(cx);
    }

    pub(super) fn shift_scroll_coordinate(&mut self, delta: Pixels) {
        let mut offset = self.scroll_handle.offset();
        let primary = self.primary_offset(offset) + delta;
        self.set_primary_offset(&mut offset, primary);
        self.scroll_handle.set_offset(offset);
        if let Some(gesture) = self.pointer_gesture.as_mut() {
            Self::shift_point_for_axis(&mut gesture.start_offset, self.axis, delta);
        }
        if let Some(gesture) = self.scroll_gesture.as_mut() {
            Self::shift_point_for_axis(&mut gesture.start_offset, self.axis, delta);
        }
        if let Some(target) = self.loop_motion_target.as_mut() {
            Self::shift_point_for_axis(target, self.axis, delta);
        }
    }

    pub(super) fn rebase_pending_loop_motion(&mut self) -> bool {
        let Some(virtual_target) = self.loop_motion_target else {
            return false;
        };
        let Some(real_target) = self
            .selected_index
            .and_then(|index| self.snap_target_for(index))
        else {
            self.loop_motion_target = None;
            return false;
        };
        let delta = self.primary_offset(real_target) - self.primary_offset(virtual_target);
        self.shift_scroll_coordinate(delta);
        self.loop_motion_target = None;
        self.motion_revision = self.motion_revision.wrapping_add(1);
        true
    }

    pub(super) fn schedule_scroll_settle(&mut self, cx: &mut Context<Self>) {
        self.scroll_settle_epoch = self.scroll_settle_epoch.wrapping_add(1);
        let epoch = self.scroll_settle_epoch;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(SCROLL_EVENT_SEPARATION)
                .await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |state, cx| {
                    if state.scroll_settle_epoch == epoch && state.scroll_gesture.is_some() {
                        state.finish_scroll(false, cx);
                    }
                });
            }
        })
        .detach();
    }

    pub(super) fn schedule_ignored_scroll_recovery(&mut self, cx: &mut Context<Self>) {
        self.scroll_settle_epoch = self.scroll_settle_epoch.wrapping_add(1);
        let epoch = self.scroll_settle_epoch;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(SCROLL_EVENT_SEPARATION)
                .await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |state, _| {
                    if state.scroll_settle_epoch == epoch {
                        state.ignore_scroll_until_quiet = false;
                    }
                });
            }
        })
        .detach();
    }

    pub(super) fn invalidate_scroll_settle(&mut self) {
        self.scroll_settle_epoch = self.scroll_settle_epoch.wrapping_add(1);
    }
}
