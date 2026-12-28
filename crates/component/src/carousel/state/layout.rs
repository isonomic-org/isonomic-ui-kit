use super::*;

impl CarouselState {
    /// Returns the size of the clipped content frame that controls and the
    /// focus ring are positioned around.
    pub(in super::super) fn frame_size(&self) -> Option<gpui::Size<Pixels>> {
        self.geometry.frame.map(|frame| frame.size)
    }

    /// Records the viewport and item bounds used for gesture snapping.
    #[cfg(test)]
    pub(super) fn set_geometry(&mut self, viewport: Bounds<Pixels>, items: Vec<Bounds<Pixels>>) {
        let has_runway = self.loop_layout.is_some();
        self.set_geometry_with_runway(viewport, viewport, items, has_runway);
    }

    /// Records the scroll track (`viewport`), the clipped content `frame`, and
    /// the item bounds after layout.
    pub(in super::super) fn set_geometry_with_runway(
        &mut self,
        viewport: Bounds<Pixels>,
        frame: Bounds<Pixels>,
        items: Vec<Bounds<Pixels>>,
        has_runway: bool,
    ) {
        self.geometry = CarouselGeometry {
            viewport: Some(viewport),
            frame: Some(frame),
            items,
        };
        self.geometry_has_runway = has_runway;
        self.update_loop_layout();
    }

    /// Returns whether content layout is moving into or out of its runway.
    pub(in super::super) fn is_loop_layout_transitioning(&self) -> bool {
        self.loop_layout_removal_pending
            || self.loop_layout.is_some_and(|layout| !layout.runway_ready)
    }

    /// Returns the visual offset applied to one item in the circular track.
    pub(in super::super) fn loop_item_offset(&self, index: usize) -> Point<Pixels> {
        let Some(layout) = self.loop_layout else {
            return Point::default();
        };

        if !layout.runway_ready {
            return self.axis_point(-layout.runway_extent);
        }

        let Some(viewport) = self.geometry.viewport else {
            return Point::default();
        };
        let Some(item) = self.geometry.items.get(index) else {
            return Point::default();
        };
        let viewport_center = self.primary_start(viewport) + viewport.size.along(self.axis) / 2.
            - self.primary_offset(self.scroll_handle.offset());
        let item_center = self.primary_start(*item) + item.size.along(self.axis) / 2.;
        let cycles = ((viewport_center - item_center) / layout.cycle_extent)
            .round()
            .clamp(-1., 1.);
        self.axis_point(layout.cycle_extent * cycles)
    }

    /// Returns the nearest item index for a scroll offset.
    pub(in super::super) fn nearest_index(&self, offset: Point<Pixels>) -> Option<usize> {
        let viewport = self.geometry.viewport?;
        self.geometry
            .items
            .iter()
            .enumerate()
            .min_by(|(_, left), (_, right)| {
                let left_distance = self.looping_distance(offset, viewport, **left);
                let right_distance = self.looping_distance(offset, viewport, **right);
                left_distance
                    .partial_cmp(&right_distance)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|(index, _)| index)
    }

    pub(super) fn clamp_index(&self, index: usize) -> Option<usize> {
        (self.item_count > 0).then_some(index.min(self.item_count - 1))
    }

    pub(super) fn is_loop_wrap(&self, current: usize, next: usize) -> bool {
        self.runtime_looping()
            && self.item_count > 1
            && ((current == 0 && next + 1 == self.item_count)
                || (current + 1 == self.item_count && next == 0))
    }

    /// Returns the next logical item that has a distinct physical snap point.
    ///
    /// When layout has not populated the geometry yet, navigation falls back
    /// to logical item indices.  Once geometry is available, adjacent items
    /// that clamp to the same physical endpoint are treated as one snap
    /// point.  Keeping the first item in a duplicate group as the canonical
    /// index preserves the existing nearest-index tie break at the end of the
    /// track, while allowing navigation from a controlled duplicate index to
    /// skip back over that group.
    pub(super) fn navigation_index(&self, current: usize, next: bool) -> Option<usize> {
        if self.runtime_looping() || !self.geometry_is_ready() {
            return self.logical_navigation_index(current, next);
        }

        let current_target = self.snap_target_for(current)?;
        let current_target = self.primary_offset(current_target);
        if next {
            (current.saturating_add(1)..self.item_count).find(|index| {
                self.snap_target_for(*index)
                    .map(|target| self.primary_offset(target) != current_target)
                    .unwrap_or(false)
            })
        } else {
            (0..current).rev().find(|index| {
                self.snap_target_for(*index)
                    .map(|target| self.primary_offset(target) != current_target)
                    .unwrap_or(false)
            })
        }
    }

    pub(super) fn logical_navigation_index(&self, current: usize, next: bool) -> Option<usize> {
        if next {
            if current + 1 < self.item_count {
                Some(current + 1)
            } else if self.runtime_looping() && self.item_count > 1 {
                Some(0)
            } else {
                None
            }
        } else if current > 0 {
            Some(current - 1)
        } else if self.runtime_looping() && self.item_count > 1 {
            Some(self.item_count - 1)
        } else {
            None
        }
    }

    pub(super) fn geometry_is_ready(&self) -> bool {
        self.geometry.viewport.is_some() && self.geometry.items.len() == self.item_count
    }

    pub(super) fn runtime_looping(&self) -> bool {
        self.looping && (!self.geometry_is_ready() || self.loop_layout.is_some())
    }

    pub(super) fn update_loop_layout(&mut self) {
        let previous = self.loop_layout;
        let next_metrics = self.measured_cycle_metrics().filter(|(extent, _)| {
            self.looping
                && self.item_count > 1
                && *extent > px(0.)
                && self
                    .geometry
                    .viewport
                    .is_some_and(|viewport| *extent >= viewport.size.along(self.axis))
        });

        let Some((next_extent, next_gap)) = next_metrics else {
            if let Some(previous) = previous.filter(|layout| layout.runway_ready) {
                self.shift_scroll_coordinate(previous.runway_extent);
                self.motion_revision = self.motion_revision.wrapping_add(1);
            }
            if previous.is_some() {
                self.loop_layout_removal_pending = self.geometry_has_runway;
            } else if self.loop_layout_removal_pending && !self.geometry_has_runway {
                self.loop_layout_removal_pending = false;
            }
            self.loop_layout = None;
            self.loop_motion_target = None;
            return;
        };

        let same_extent = previous.is_some_and(|layout| {
            (layout.cycle_extent - next_extent).abs() <= px(0.5)
                && (layout.track_gap - next_gap).abs() <= px(0.5)
        });
        if !same_extent {
            if let Some(previous) = previous.filter(|layout| layout.runway_ready) {
                self.shift_scroll_coordinate(previous.runway_extent);
                self.pointer_gesture = None;
                self.scroll_gesture = None;
                self.loop_motion_target = None;
                self.motion_revision = self.motion_revision.wrapping_add(1);
            }
            self.loop_layout_removal_pending = false;
            self.loop_layout = Some(LoopLayout {
                cycle_extent: next_extent,
                track_gap: next_gap,
                runway_extent: next_extent + next_gap,
                runway_ready: false,
            });
            return;
        }

        let Some(mut layout) = previous else {
            return;
        };
        if !layout.runway_ready && self.geometry_has_runway {
            self.shift_scroll_coordinate(-layout.runway_extent);
            layout.runway_ready = true;
            self.loop_layout = Some(layout);
            self.motion_revision = self.motion_revision.wrapping_add(1);
        }
    }

    pub(super) fn measured_cycle_metrics(&self) -> Option<(Pixels, Pixels)> {
        let first = *self.geometry.items.first()?;
        let last = *self.geometry.items.last()?;
        let gap = self
            .geometry
            .items
            .get(1)
            .map(|second| (self.primary_start(*second) - self.primary_end(first)).max(px(0.)))
            .unwrap_or(px(0.));
        Some((
            (self.primary_end(last) - self.primary_start(first) + gap).max(px(0.)),
            gap,
        ))
    }

    pub(super) fn shift_point_for_axis(point: &mut Point<Pixels>, axis: Axis, delta: Pixels) {
        match axis {
            Axis::Horizontal => point.x += delta,
            Axis::Vertical => point.y += delta,
        }
    }

    pub(super) fn loop_boundary_index(
        &self,
        start_index: Option<usize>,
        total_delta: Pixels,
    ) -> Option<usize> {
        let start_index = start_index?;
        let threshold = self.snap_extent() * 0.25;
        if total_delta.abs() < threshold.max(px(1.)) {
            return None;
        }
        if start_index == 0 && total_delta > px(0.) {
            self.item_count.checked_sub(1)
        } else if start_index + 1 == self.item_count && total_delta < px(0.) {
            Some(0)
        } else {
            None
        }
    }

    pub(super) fn snap_offset(
        &self,
        viewport: Bounds<Pixels>,
        item: Bounds<Pixels>,
    ) -> Point<Pixels> {
        let mut offset = self.scroll_handle.offset();
        let target = match self.axis {
            Axis::Horizontal => viewport.left() - item.left(),
            Axis::Vertical => viewport.top() - item.top(),
        };
        let target = if let Some(layout) = self.loop_layout.filter(|layout| layout.runway_ready) {
            let content_inset = self
                .geometry
                .items
                .first()
                .map(|first| {
                    self.primary_start(*first) - self.primary_start(viewport) - layout.runway_extent
                })
                .unwrap_or(px(0.));
            target + content_inset
        } else {
            target.clamp(-self.max_snap_offset(), px(0.))
        };
        self.set_primary_offset(&mut offset, target);
        offset
    }

    pub(super) fn max_snap_offset(&self) -> Pixels {
        let handle_max = self
            .primary_offset(self.scroll_handle.max_offset())
            .max(px(0.));
        let Some(viewport) = self.geometry.viewport else {
            return handle_max;
        };
        let Some(first) = self.geometry.items.first() else {
            return handle_max;
        };

        let (mut content_start, mut content_end) = match self.axis {
            Axis::Horizontal => (first.left(), first.right()),
            Axis::Vertical => (first.top(), first.bottom()),
        };
        for item in &self.geometry.items[1..] {
            let (start, end) = match self.axis {
                Axis::Horizontal => (item.left(), item.right()),
                Axis::Vertical => (item.top(), item.bottom()),
            };
            content_start = content_start.min(start);
            content_end = content_end.max(end);
        }
        let geometry_max =
            (content_end - content_start - viewport.size.along(self.axis)).max(px(0.));
        handle_max.max(geometry_max)
    }

    pub(super) fn primary_offset(&self, offset: Point<Pixels>) -> Pixels {
        match self.axis {
            Axis::Horizontal => offset.x,
            Axis::Vertical => offset.y,
        }
    }

    pub(super) fn axis_point(&self, value: Pixels) -> Point<Pixels> {
        match self.axis {
            Axis::Horizontal => Point::new(value, px(0.)),
            Axis::Vertical => Point::new(px(0.), value),
        }
    }

    pub(super) fn set_primary_offset(&self, offset: &mut Point<Pixels>, value: Pixels) {
        match self.axis {
            Axis::Horizontal => offset.x = value,
            Axis::Vertical => offset.y = value,
        }
    }

    pub(super) fn clamped_offset(&self, value: Pixels) -> Pixels {
        let max_offset = self.scroll_handle.max_offset();
        let bound = self.primary_offset(max_offset).max(px(0.));
        value.clamp(-bound, px(0.))
    }
}
