use super::*;

impl CarouselState {
    /// Creates state for `item_count` items, initially selecting the first
    /// item when at least one item exists.
    pub fn new(item_count: usize) -> Self {
        Self {
            item_count,
            selected_index: (item_count > 0).then_some(0),
            axis: Axis::Horizontal,
            looping: false,
            scroll_handle: ScrollHandle::new(),
            geometry: CarouselGeometry::default(),
            pointer_gesture: None,
            scroll_gesture: None,
            ignore_scroll_until_quiet: false,
            scroll_settle_epoch: 0,
            suppress_pointer_click: false,
            motion_revision: 0,
            loop_layout: None,
            geometry_has_runway: false,
            loop_layout_removal_pending: false,
            loop_motion_target: None,
            wheel_burst_active: false,
            wheel_burst_epoch: 0,
            focus_handle: OnceCell::new(),
            focus_ring_suppressed: false,
        }
    }

    /// Sets the initially selected item.
    pub fn with_selected_index(mut self, index: usize) -> Self {
        self.selected_index = self.clamp_index(index);
        self
    }

    /// Sets the carousel orientation.
    pub fn with_axis(mut self, axis: Axis) -> Self {
        self.axis = axis;
        self
    }

    /// Enables or disables wrapping at the first and last items.
    pub fn with_looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    /// Returns the number of logical items.
    pub fn item_count(&self) -> usize {
        self.item_count
    }

    /// Returns the selected logical item, or `None` when the carousel is
    /// empty.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    /// Returns the configured orientation.
    pub fn axis(&self) -> Axis {
        self.axis
    }

    /// Returns whether navigation wraps at the carousel edges.
    pub fn is_looping(&self) -> bool {
        self.looping
    }

    /// Returns whether a previous item can be selected.
    pub fn has_previous(&self) -> bool {
        self.selected_index
            .and_then(|index| self.navigation_index(index, false))
            .is_some()
    }

    /// Returns whether a next item can be selected.
    pub fn has_next(&self) -> bool {
        self.selected_index
            .and_then(|index| self.navigation_index(index, true))
            .is_some()
    }

    /// Silently changes the selected item for controlled/programmatic use.
    ///
    /// The value is clamped to the available item range.  This method does
    /// not emit [`CarouselEvent::Change`].
    pub fn set_selected_index(&mut self, index: usize, cx: &mut Context<Self>) {
        let rebased_loop_motion = self.rebase_pending_loop_motion();
        let next_index = self.clamp_index(index);
        let changed =
            self.selected_index != next_index || self.is_interacting() || rebased_loop_motion;
        let current = self.selected_index;
        let wrapped = current
            .zip(next_index)
            .is_some_and(|(current, next)| self.is_loop_wrap(current, next));
        let loop_target = current
            .filter(|_| wrapped)
            .zip(next_index)
            .and_then(|(current, next)| self.adjacent_loop_target(current, next));
        let seamless_wrap = loop_target.is_some();
        self.loop_motion_target = loop_target.filter(|target| {
            next_index
                .and_then(|index| self.snap_target_for(index))
                .is_some_and(|real| self.primary_offset(real) != self.primary_offset(*target))
        });
        if wrapped && !seamless_wrap {
            self.motion_revision = self.motion_revision.wrapping_add(1);
        }
        self.selected_index = next_index;
        self.cancel_interactions(cx);
        if changed {
            cx.notify();
        }
    }

    /// Silently changes the number of logical items and clamps the selection.
    pub fn set_item_count(&mut self, item_count: usize, cx: &mut Context<Self>) {
        if self.item_count == item_count {
            return;
        }
        self.item_count = item_count;
        self.selected_index = self
            .selected_index
            .and_then(|index| (item_count > 0).then_some(index.min(item_count.saturating_sub(1))));
        if self.selected_index.is_none() && item_count > 0 {
            self.selected_index = Some(0);
        }
        if self.loop_layout.is_some() {
            self.scroll_handle.set_offset(Point::default());
            self.motion_revision = self.motion_revision.wrapping_add(1);
        }
        self.geometry.items.clear();
        self.loop_layout = None;
        self.loop_layout_removal_pending = self.geometry_has_runway;
        self.loop_motion_target = None;
        self.cancel_interactions(cx);
        cx.notify();
    }

    /// Silently changes the carousel orientation.
    pub fn set_axis(&mut self, axis: Axis, cx: &mut Context<Self>) {
        if self.axis != axis {
            self.axis = axis;
            self.scroll_handle.set_offset(Point::default());
            self.loop_layout = None;
            self.loop_layout_removal_pending = self.geometry_has_runway;
            self.loop_motion_target = None;
            self.cancel_interactions(cx);
            self.motion_revision = self.motion_revision.wrapping_add(1);
            cx.notify();
        }
    }

    /// Silently changes whether edge navigation wraps.
    pub fn set_looping(&mut self, looping: bool, cx: &mut Context<Self>) {
        if self.looping != looping {
            self.looping = looping;
            self.update_loop_layout();
            self.loop_motion_target = None;
            self.cancel_interactions(cx);
            cx.notify();
        }
    }

    /// Selects an item through a user-facing path and emits one change event
    /// when the index is valid and differs from the current selection.
    pub fn select_index(&mut self, index: usize, cx: &mut Context<Self>) -> bool {
        if index >= self.item_count {
            self.cancel_user_interaction(cx);
            return false;
        }
        let wrapped = self
            .selected_index
            .zip(Some(index))
            .is_some_and(|(current, next)| self.is_loop_wrap(current, next));
        self.select_index_with_wrap(index, wrapped, cx)
    }

    /// Selects the previous item, wrapping when looping is enabled.
    pub fn select_previous(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(current) = self.selected_index else {
            return false;
        };

        let Some(index) = self.navigation_index(current, false) else {
            self.cancel_user_interaction(cx);
            return false;
        };
        let wrapped = self.is_loop_wrap(current, index);
        self.select_index_with_wrap(index, wrapped, cx)
    }

    /// Selects the next item, wrapping when looping is enabled.
    pub fn select_next(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(current) = self.selected_index else {
            return false;
        };

        let Some(index) = self.navigation_index(current, true) else {
            self.cancel_user_interaction(cx);
            return false;
        };
        let wrapped = self.is_loop_wrap(current, index);
        self.select_index_with_wrap(index, wrapped, cx)
    }

    /// Selects the first item through the user-facing path.
    pub fn select_first(&mut self, cx: &mut Context<Self>) -> bool {
        self.select_index(0, cx)
    }

    /// Selects the last item through the user-facing path.
    pub fn select_last(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(index) = self.item_count.checked_sub(1) else {
            self.cancel_user_interaction(cx);
            return false;
        };
        self.select_index(index, cx)
    }

    /// Returns whether pointer or trackpad input is currently active.
    pub(in super::super) fn is_interacting(&self) -> bool {
        self.pointer_gesture.is_some() || self.scroll_gesture.is_some()
    }

    /// Returns the runway reserved on both sides of the real item cycle.
    pub(in super::super) fn loop_runway(&self) -> Option<Pixels> {
        self.loop_layout.map(|layout| layout.cycle_extent)
    }

    /// Returns the geometry-derived snap offset for `index`.
    pub(in super::super) fn snap_target_for(&self, index: usize) -> Option<Point<Pixels>> {
        let viewport = self.geometry.viewport?;
        let item = self.geometry.items.get(index)?;
        Some(self.snap_offset(viewport, *item))
    }

    pub(super) fn select_index_with_wrap(
        &mut self,
        index: usize,
        wrapped: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(index) = self.clamp_index(index) else {
            return false;
        };
        let rebased_loop_motion = self.rebase_pending_loop_motion();
        let was_interacting = self.is_interacting();
        self.cancel_interactions(cx);
        if self.selected_index == Some(index) {
            if was_interacting || rebased_loop_motion {
                cx.notify();
            }
            return false;
        }

        let current = self.selected_index;
        let loop_target = current
            .filter(|_| wrapped)
            .and_then(|current| self.adjacent_loop_target(current, index));
        let seamless_wrap = loop_target.is_some();
        self.loop_motion_target = loop_target.filter(|target| {
            self.snap_target_for(index)
                .is_some_and(|real| self.primary_offset(real) != self.primary_offset(*target))
        });
        self.selected_index = Some(index);
        if wrapped && !seamless_wrap {
            self.motion_revision = self.motion_revision.wrapping_add(1);
        }
        cx.emit(CarouselEvent::Change(index));
        cx.notify();
        true
    }

    pub(super) fn adjacent_loop_target(
        &self,
        current: usize,
        next: usize,
    ) -> Option<Point<Pixels>> {
        let layout = self.loop_layout.filter(|layout| layout.runway_ready)?;
        let mut target = self.snap_target_for(next)?;
        let cycle = if current + 1 == self.item_count && next == 0 {
            -layout.cycle_extent
        } else if current == 0 && next + 1 == self.item_count {
            layout.cycle_extent
        } else {
            return None;
        };
        let primary = self.primary_offset(target) + cycle;
        self.set_primary_offset(&mut target, primary);
        Some(target)
    }

    /// Keeps an active pointer or trackpad gesture inside the middle runway.
    /// Moving by one full cycle is visually identical because every item is
    /// painted in the closest cycle, so the gesture snapshots move with the
    /// handle and continuous input never reaches the finite runway edge.
    pub(super) fn normalize_loop_coordinate(&mut self) -> bool {
        let Some(layout) = self
            .loop_layout
            .filter(|layout| layout.runway_ready && layout.cycle_extent > px(0.))
        else {
            return false;
        };
        let Some(first) = self.snap_target_for(0) else {
            return false;
        };
        let Some(last_ix) = self.item_count.checked_sub(1) else {
            return false;
        };
        let Some(last) = self.snap_target_for(last_ix) else {
            return false;
        };

        let first = self.primary_offset(first);
        let last = self.primary_offset(last);
        let mut current = self.primary_offset(self.scroll_handle.offset());
        let mut delta = px(0.);
        while current <= first - layout.cycle_extent {
            current += layout.cycle_extent;
            delta += layout.cycle_extent;
        }
        while current >= last + layout.cycle_extent {
            current -= layout.cycle_extent;
            delta -= layout.cycle_extent;
        }
        if delta == px(0.) {
            return false;
        }
        self.shift_scroll_coordinate(delta);
        true
    }

    pub(super) fn schedule_wheel_burst_end(&mut self, cx: &mut Context<Self>) {
        self.wheel_burst_epoch = self.wheel_burst_epoch.wrapping_add(1);
        let epoch = self.wheel_burst_epoch;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(SCROLL_EVENT_SEPARATION)
                .await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |state, _| {
                    if state.wheel_burst_epoch == epoch {
                        state.wheel_burst_active = false;
                    }
                });
            }
        })
        .detach();
    }

    pub(super) fn finish_snapshot(
        &mut self,
        start_offset: Point<Pixels>,
        start_index: Option<usize>,
        total_delta: Pixels,
        cx: &mut Context<Self>,
    ) -> bool {
        let current_offset = self.scroll_handle.offset();
        let selected = if self.runtime_looping() {
            self.loop_boundary_index(start_index, total_delta)
                .or_else(|| self.nearest_index(current_offset))
        } else {
            self.nearest_index(current_offset)
        };

        let changed = selected.is_some_and(|index| {
            if self.selected_index == Some(index) {
                false
            } else {
                let wrapped = self
                    .selected_index
                    .zip(selected)
                    .is_some_and(|(current, next)| self.is_loop_wrap(current, next));
                self.select_index_with_wrap(index, wrapped, cx)
            }
        });

        if selected.is_none() {
            self.scroll_handle.set_offset(start_offset);
        }
        if !changed {
            cx.notify();
        }
        changed
    }

    pub(super) fn snap_extent(&self) -> Pixels {
        self.geometry
            .viewport
            .map(|bounds| bounds.size.along(self.axis))
            .or_else(|| {
                self.geometry
                    .items
                    .first()
                    .map(|bounds| bounds.size.along(self.axis))
            })
            .unwrap_or(px(1.))
    }

    pub(super) fn primary_distance(
        &self,
        offset: Point<Pixels>,
        viewport: Bounds<Pixels>,
        item: Bounds<Pixels>,
    ) -> Pixels {
        let target = self.snap_offset(viewport, item);
        (self.primary_offset(offset) - self.primary_offset(target)).abs()
    }

    pub(super) fn looping_distance(
        &self,
        offset: Point<Pixels>,
        viewport: Bounds<Pixels>,
        item: Bounds<Pixels>,
    ) -> Pixels {
        let distance = self.primary_distance(offset, viewport, item);
        let Some(layout) = self.loop_layout.filter(|layout| layout.runway_ready) else {
            return distance;
        };
        let target = self.primary_offset(self.snap_offset(viewport, item));
        let offset = self.primary_offset(offset);
        distance
            .min((offset - (target - layout.cycle_extent)).abs())
            .min((offset - (target + layout.cycle_extent)).abs())
    }

    pub(super) fn primary_start(&self, bounds: Bounds<Pixels>) -> Pixels {
        match self.axis {
            Axis::Horizontal => bounds.left(),
            Axis::Vertical => bounds.top(),
        }
    }

    pub(super) fn primary_end(&self, bounds: Bounds<Pixels>) -> Pixels {
        match self.axis {
            Axis::Horizontal => bounds.right(),
            Axis::Vertical => bounds.bottom(),
        }
    }

    pub(super) fn primary_delta(&self, delta: Point<Pixels>) -> Pixels {
        match self.axis {
            Axis::Horizontal => delta.x,
            Axis::Vertical => delta.y,
        }
    }

    pub(super) fn cross_axis_delta(&self, delta: Point<Pixels>) -> Pixels {
        match self.axis {
            Axis::Horizontal => delta.y,
            Axis::Vertical => delta.x,
        }
    }
}
