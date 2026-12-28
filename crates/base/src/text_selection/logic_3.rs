use super::*;

impl TextSelectionEndpoint {
    /// Returns the participant-relative content point.
    pub const fn content_point(&self) -> Point<Pixels> {
        self.point
    }
}

impl TextSelectionWindowPoints {
    /// Returns the moving cursor in window coordinates.
    pub const fn cursor(&self) -> Point<Pixels> {
        self.cursor
    }
}

impl TextSelectionSnapshot {
    /// Sets the current window-coordinate rendering projection.
    pub(crate) const fn with_window_points(
        mut self,
        window_points: Option<TextSelectionWindowPoints>,
    ) -> Self {
        self.window_points = window_points;
        self
    }

    /// Returns the moving cursor endpoint.
    pub const fn cursor(&self) -> TextSelectionEndpoint {
        self.cursor
    }

    /// Returns the window-coordinate endpoints for participants that need them.
    pub const fn window_points(&self) -> Option<TextSelectionWindowPoints> {
        self.window_points
    }
}

impl TextSelectionRegistration {
    /// Sets the glyph-bearing bounds used to reject blank-only gestures.
    pub fn with_text_bounds(mut self, text_bounds: Vec<Bounds<Pixels>>) -> Self {
        self.text_bounds = text_bounds;
        self
    }

    /// Returns the participant hitbox.
    pub fn hitbox(&self) -> &Hitbox {
        &self.hitbox
    }

    /// Returns the participant's window-coordinate bounds.
    pub const fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }

    /// Returns the glyph-bearing bounds used to reject blank-only gestures.
    pub fn text_bounds(&self) -> &[Bounds<Pixels>] {
        &self.text_bounds
    }
}

impl TextSelectionRun {
    /// Reads carets and hits on the rows where they are drawn.
    pub(crate) fn with_rows(mut self, rows: Arc<AlignedRows>) -> Self {
        self.rows = (!rows.is_identity()).then_some(rows);
        self
    }

    /// The top of a caret at byte `index`, on the row where it is drawn.
    pub(crate) fn position_for_index(&self, index: usize) -> Option<Point<Pixels>> {
        match &self.rows {
            Some(rows) => rows.position_for_index(&self.layout, index),
            None => self.layout.position_for_index(index),
        }
    }

    /// The byte under a window position over the drawn rows.
    pub(crate) fn index_for_position(&self, position: Point<Pixels>) -> Result<usize, usize> {
        match &self.rows {
            Some(rows) => rows.index_for_position(&self.layout, position),
            None => self.layout.index_for_position(position),
        }
    }

    /// Returns the laid-out glyph geometry.
    pub fn layout(&self) -> &TextLayout {
        &self.layout
    }

    /// Returns the run's window-coordinate paint bounds.
    pub const fn bounds(&self) -> Bounds<Pixels> {
        self.bounds
    }
}

impl TextSelectionProjection {
    /// Returns selected UTF-8 byte ranges paired with the input runs.
    pub fn ranges(&self) -> &[Option<Range<usize>>] {
        &self.ranges
    }
}

impl TextSelectionHandle {
    // Rich text renders its own selection; retain geometry only for word hit testing.
    pub(crate) fn set_hit_test_runs(&self, runs: &[TextSelectionRun], cx: &mut App) {
        *self.0.read(cx).runs.borrow_mut() = runs.to_vec();
    }
}

impl WindowSelectionState {
    pub(super) fn endpoint_departed(
        &self,
        stale: &[(EntityId, WeakEntity<SelectableTextState>)],
    ) -> bool {
        stale.iter().any(|(id, _)| {
            [
                self.anchor.as_ref(),
                self.cursor.as_ref(),
                self.pending_extension_anchor.as_ref(),
            ]
            .into_iter()
            .flatten()
            .chain(self.unit.iter().flat_map(|unit| [&unit.start, &unit.end]))
            .any(|endpoint| endpoint.entity_id() == Some(*id))
        })
    }

    pub(super) fn update_impl(
        &mut self,
        position: Point<Pixels>,
        window: Option<&Window>,
        cx: &mut App,
    ) {
        if !self.is_selecting {
            return;
        }
        let endpoint = self.endpoint(position, window, cx);
        match self.unit.clone() {
            Some(unit) => self.extend_unit(&unit, position, endpoint, cx),
            None => {
                self.did_hit_text |= endpoint.inside_text
                    || self
                        .press_position
                        .is_some_and(|from| self.spans_whole_text(from, position));
                self.cursor = Some(endpoint);
            }
        }
        if window.is_none() {
            self.update_participant_auto_scroll(position, cx);
        }
        self.publish_snapshots(cx);
    }

    /// Whether some participant's text lies wholly between the heights of
    /// two window points, so that a drag between them crosses it even when
    /// both ends are on blank space beside it.
    pub(super) fn spans_whole_text(&self, from: Point<Pixels>, to: Point<Pixels>) -> bool {
        let (top, bottom) = if from.y <= to.y {
            (from.y, to.y)
        } else {
            (to.y, from.y)
        };
        self.participants.borrow().values().any(|participant| {
            participant.registration.scope == self.active_scope
                && participant.registration.text_bounds.iter().any(|bounds| {
                    bounds.size.height > px(0.) && bounds.top() >= top && bounds.bottom() <= bottom
                })
        })
    }

    pub(super) fn endpoint(
        &mut self,
        position: Point<Pixels>,
        window: Option<&Window>,
        cx: &App,
    ) -> SelectionEndpoint {
        self.prune_dead_participants();
        let mut hit: Option<(ParticipantRegistration, f32)> = None;
        let mut predecessor: Option<ParticipantRegistration> = None;
        let mut first: Option<ParticipantRegistration> = None;

        for registration in self.participants.borrow().values() {
            if registration.registration.scope != self.active_scope
                || registration.participant.upgrade().is_none()
            {
                continue;
            }
            let participant_geometry = &registration.registration;
            let hovered = window.map_or_else(
                || participant_geometry.bounds.contains(&position),
                |window| participant_geometry.hitbox.is_hovered(window),
            );
            if hovered {
                let area = f32::from(participant_geometry.bounds.size.width)
                    * f32::from(participant_geometry.bounds.size.height);
                if hit.as_ref().is_none_or(|(best, best_area)| {
                    area < *best_area
                        || (area == *best_area && registration.document_order < best.document_order)
                }) {
                    hit = Some((registration.clone(), area));
                }
            }
            if participant_geometry.bounds.top() <= position.y
                && predecessor.as_ref().is_none_or(|best| {
                    participant_geometry.bounds.top() > best.registration.bounds.top()
                        || (participant_geometry.bounds.top() == best.registration.bounds.top()
                            && registration.document_order < best.document_order)
                })
            {
                predecessor = Some(registration.clone());
            }
            if first.as_ref().is_none_or(|best| {
                participant_geometry.bounds.top() < best.registration.bounds.top()
                    || (participant_geometry.bounds.top() == best.registration.bounds.top()
                        && registration.document_order < best.document_order)
            }) {
                first = Some(registration.clone());
            }
        }

        let selection = hit.map(|(participant, _)| (participant, true)).or_else(|| {
            predecessor
                .or(first)
                .map(|participant| (participant, false))
        });
        match selection {
            Some((participant, inside)) => {
                let registration = participant.registration;
                let participant = participant.participant;
                let point = position - registration.bounds.origin - registration.scroll_offset;
                let content_key_resolver = participant.upgrade().and_then(|participant| {
                    participant
                        .read(cx)
                        .content_key_resolver
                        .clone()
                        .map(|callback| (callback, point))
                });
                SelectionEndpoint {
                    point,
                    participant: Some(participant),
                    inside,
                    inside_text: inside
                        && registration
                            .text_bounds
                            .iter()
                            .any(|bounds| bounds.contains(&position)),
                    content_key: None,
                    content_key_resolver,
                }
            }
            None => SelectionEndpoint {
                participant: None,
                point: position,
                inside: false,
                inside_text: false,
                content_key: None,
                content_key_resolver: None,
            },
        }
    }

    pub(super) fn publish_snapshots(&mut self, cx: &mut App) {
        self.prune_dead_participants();
        for (participant, snapshot) in self.changed_snapshots(cx) {
            self.draw_changed.get_mut().remove(&participant.entity_id());
            participant.update(cx, |state, cx| state.set_snapshot(snapshot, cx));
        }
    }

    pub(super) fn participant_snapshot(&self, id: EntityId) -> Option<TextSelectionSnapshot> {
        #[cfg(test)]
        self.snapshot_visits.set(self.snapshot_visits.get() + 1);

        let participants = self.participants.borrow();
        let registration = participants.get(&id)?;
        (registration.registration.scope == self.active_scope
            && self.participates(id, registration)
            && self.single_participant().is_none_or(|single| single == id))
        .then(|| self.snapshot())
        .flatten()
        .map(|mut snapshot| {
            snapshot.coverage = self.coverage_for(id);
            snapshot
        })
    }

    pub(super) fn changed_snapshots(
        &self,
        cx: &App,
    ) -> Vec<(Entity<SelectableTextState>, Option<TextSelectionSnapshot>)> {
        self.participants
            .borrow()
            .iter()
            .filter_map(|(id, registration)| {
                let participant = registration.participant.upgrade()?;
                let snapshot = self.participant_snapshot(*id);
                (participant.read(cx).snapshot != snapshot).then_some((participant, snapshot))
            })
            .collect()
    }

    pub(super) fn coverage_for(&self, id: EntityId) -> TextSelectionCoverage {
        let Some(anchor) = self.anchor.as_ref().and_then(SelectionEndpoint::entity_id) else {
            return TextSelectionCoverage::Bounded;
        };
        let Some(cursor) = self.cursor.as_ref().and_then(SelectionEndpoint::entity_id) else {
            return TextSelectionCoverage::Bounded;
        };
        if anchor == cursor {
            return TextSelectionCoverage::Bounded;
        }
        let anchor_order = self.participants.borrow()[&anchor].document_order;
        let cursor_order = self.participants.borrow()[&cursor].document_order;
        if id != anchor && id != cursor {
            TextSelectionCoverage::Full
        } else if (id == anchor) == (anchor_order < cursor_order) {
            TextSelectionCoverage::ToEnd
        } else {
            TextSelectionCoverage::FromStart
        }
    }

    pub(super) fn single_participant(&self) -> Option<EntityId> {
        let anchor = self.anchor.as_ref()?.entity_id()?;
        let cursor = self.cursor.as_ref()?.entity_id()?;
        (anchor == cursor).then_some(anchor)
    }

    pub(super) fn participates(
        &self,
        id: EntityId,
        registration: &ParticipantRegistration,
    ) -> bool {
        let Some(anchor) = self.anchor.as_ref().and_then(SelectionEndpoint::entity_id) else {
            return false;
        };
        let Some(cursor) = self.cursor.as_ref().and_then(SelectionEndpoint::entity_id) else {
            return false;
        };
        let Some(anchor_registration) = self.participants.borrow().get(&anchor).cloned() else {
            return false;
        };
        let Some(cursor_registration) = self.participants.borrow().get(&cursor).cloned() else {
            return false;
        };
        let start = anchor_registration
            .document_order
            .min(cursor_registration.document_order);
        let end = anchor_registration
            .document_order
            .max(cursor_registration.document_order);
        (start..=end).contains(&registration.document_order) || id == anchor || id == cursor
    }

    /// The live participant owning the anchor of the current gesture.
    pub(super) fn anchor_participant(&self) -> Option<Entity<SelectableTextState>> {
        self.anchor
            .as_ref()
            .filter(|anchor| anchor.inside)?
            .participant
            .as_ref()?
            .upgrade()
    }

    /// The anchor participant together with its current frame registration.
    pub(super) fn anchor_registration(
        &self,
    ) -> Option<(Entity<SelectableTextState>, Rc<TextSelectionRegistration>)> {
        let participant = self.anchor_participant()?;
        let registration = self
            .participants
            .borrow()
            .get(&participant.entity_id())?
            .clone();
        Some((participant, registration.registration))
    }

    pub(super) fn prune_dead_participants(&mut self) {
        self.participants
            .get_mut()
            .retain(|_, registration| registration.participant.upgrade().is_some());
    }
}

impl TextSelection {
    /// Clears window selection and every participant's local selection.
    pub fn clear(window: &mut Window, cx: &mut App) {
        if let Some(state) = live_text_selection_state(window, cx) {
            let handlers = state.update(cx, |state, cx| state.clear_state(cx));
            dispatch_clear_handlers(handlers, cx);
        }
    }

    /// Clears selection for a known window identifier.
    ///
    /// Prefer [`Self::clear`] when a window reference is available. This
    /// narrow entry point supports hosts retiring deprecated window wrappers.
    pub fn clear_for_window(window_id: gpui::WindowId, cx: &mut App) {
        clear_window_text_selection(window_id, cx);
    }

    /// Ends the current drag while leaving its selection visible.
    pub fn end(window: &mut Window, cx: &mut App) {
        if let Some(state) = live_text_selection_state(window, cx) {
            state.update(cx, |state, cx| state.end(cx));
        }
    }

    /// Records where a touch handle or the edit menu is painted this frame, so
    /// that pressing it does not clear the selection it belongs to. Call from
    /// paint, every frame the surface is shown.
    pub fn register_touch_ui(bounds: Bounds<Pixels>, window: &Window, cx: &mut App) {
        if let Some(state) = WindowSelectionState::existing(window, cx) {
            state.update(cx, |state, _| state.register_touch_ui(bounds));
        }
    }

    /// Activates the opaque selection scope for this window.
    pub fn activate_scope(scope: TextSelectionScopeId, window: &mut Window, cx: &mut App) {
        let Some(state) = WindowSelectionState::existing(window, cx) else {
            if !cx.has_global::<PendingTextSelectionScopes>() {
                cx.set_global(PendingTextSelectionScopes::default());
            }
            cx.global_mut::<PendingTextSelectionScopes>()
                .0
                .insert(window.window_handle().window_id(), scope);
            return;
        };
        if state.read(cx).active_scope == scope {
            return;
        }
        let handlers = state.update(cx, |state, cx| state.set_active_scope_state(scope, cx));
        dispatch_clear_handlers(handlers, cx);
    }
}
