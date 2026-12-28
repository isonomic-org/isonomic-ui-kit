use super::*;

impl TextSelectionContentKey {
    /// Returns the participant-defined value.
    pub const fn value(self) -> u64 {
        self.0
    }
}

impl TextSelectionEndpoint {
    /// Returns the participant which owns this endpoint, when it hit one.
    pub const fn entity_id(&self) -> Option<EntityId> {
        self.entity_id
    }
}

impl TextSelectionWindowPoints {
    /// Returns the stable anchor in window coordinates.
    pub const fn anchor(&self) -> Point<Pixels> {
        self.anchor
    }
}

impl TextSelectionSnapshot {
    /// Returns the stable anchor endpoint.
    pub const fn anchor(&self) -> TextSelectionEndpoint {
        self.anchor
    }

    /// Returns the portion of the receiving participant covered by this selection.
    pub const fn coverage(&self) -> TextSelectionCoverage {
        self.coverage
    }
}

impl TextSelectionRegistration {
    /// Returns the opaque selection scope.
    pub const fn scope(&self) -> TextSelectionScopeId {
        self.scope
    }

    /// Returns the stable logical document order.
    pub const fn document_order(&self) -> u64 {
        self.document_order
    }
}

impl TextSelectionRun {
    /// Returns the run's logical order within its participant.
    pub const fn document_order(&self) -> u64 {
        self.document_order
    }

    /// Returns the exact text used to produce the layout.
    pub fn text(&self) -> &SharedString {
        &self.text
    }
}

impl SelectableTextState {
    /// The current geometry selection snapshot for this participant.
    pub(super) fn snapshot(&self) -> Option<TextSelectionSnapshot> {
        self.snapshot
    }

    /// Projects this participant's current snapshot onto plain-text runs and caches
    /// their selected substrings for the window selection query.
    ///
    /// Call this once per painted run. A snapshot change or
    /// Clearing window selection invalidates the cache immediately, so copy
    /// never returns text from a previous projection while waiting to repaint.
    pub(super) fn update_runs(&self, runs: &[TextSelectionRun]) -> TextSelectionProjection {
        *self.runs.borrow_mut() = runs.to_vec();
        let states = project_ranges(self.snapshot, runs);
        let mut selected_runs = runs
            .iter()
            .zip(states.ranges())
            .enumerate()
            .filter_map(|(index, (run, state))| {
                state.as_ref().map(|range| {
                    debug_assert!(run.text.is_char_boundary(range.start));
                    debug_assert!(run.text.is_char_boundary(range.end));
                    (
                        run.document_order,
                        index,
                        run.text[range.clone()].to_string(),
                    )
                })
            })
            .collect::<Vec<_>>();
        selected_runs.sort_by_key(|(order, index, _)| (*order, *index));
        *self.projected_copy_text.borrow_mut() =
            Some(selected_runs.into_iter().map(|(_, _, text)| text).collect());
        states
    }

    pub(super) fn clear_with(&mut self, callback: impl Fn(&mut App) + 'static) {
        self.clear = Some(Rc::new(callback));
    }

    pub(super) fn clear_state(&mut self, cx: &mut Context<Self>) -> Option<ClearHandler> {
        self.snapshot = None;
        *self.projected_copy_text.get_mut() = None;
        self.local_selection = false;
        cx.emit(TextSelectionEvent::Cleared);
        cx.emit(TextSelectionEvent::SelectionChanged(None));
        self.clear.clone()
    }
}

impl TextSelectionHandle {
    /// Returns this participant's stable identity.
    pub fn entity_id(&self) -> EntityId {
        self.0.entity_id()
    }

    /// Returns the current geometry selection snapshot for this participant.
    pub fn snapshot(&self, cx: &App) -> Option<TextSelectionSnapshot> {
        self.0.read(cx).snapshot()
    }

    /// Records the anchor cell during prepaint, before any participant paints.
    pub(crate) fn record_table_cell(&self, bounds: Bounds<Pixels>, cx: &App) {
        let Some(state) = self.window_selection(cx) else {
            return;
        };
        let state = state.read(cx);
        if state.touch_select_all {
            return;
        }
        let Some(snapshot) = self.snapshot(cx) else {
            return;
        };
        if snapshot.anchor().entity_id() == Some(self.entity_id())
            && snapshot
                .window_points()
                .is_some_and(|points| bounds.contains(&points.anchor()))
        {
            state
                .table_cell_anchor
                .set(Some((snapshot.anchor(), bounds)));
        }
    }

    /// Registers this participant and its geometry for the current frame.
    pub fn register(
        &self,
        mut registration: TextSelectionRegistration,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(scope) = current_text_selection_scope(window.window_handle().window_id(), cx) {
            registration.scope = scope;
        }
        let Some(state) = WindowSelectionState::existing(window, cx) else {
            return;
        };
        *self.0.read(cx).window_selection.borrow_mut() = Some(state.downgrade());
        state.read(cx).register_quietly(self, registration);
        let snapshot = state.read(cx).participant_snapshot(self.entity_id());
        if self.snapshot(cx) != snapshot {
            // Plain text projects its runs immediately after registering.
            // Rich text may already have painted, so notify after the frame
            // as well, when another draw can actually be scheduled.
            self.0.update(cx, |participant, _| {
                participant.set_snapshot_quietly(snapshot);
            });
            state
                .read(cx)
                .draw_changed
                .borrow_mut()
                .insert(self.entity_id(), self.downgrade());
        }
        schedule_selection_frame(&state, window, cx);
    }

    /// Projects the current snapshot onto plain-text runs and caches their copy text.
    pub fn update_runs(&self, runs: &[TextSelectionRun], cx: &mut App) -> TextSelectionProjection {
        self.0.read(cx).update_runs(runs)
    }

    /// Subscribes `window` to refresh whenever this participant's selection changes.
    #[must_use = "retain the subscription or explicitly detach it"]
    pub fn refresh_window_on_change(&self, window: &Window, cx: &mut App) -> Subscription {
        let window = window.window_handle();
        self.subscribe(
            move |event, cx| {
                if matches!(event, TextSelectionEvent::SelectionChanged(_)) {
                    _ = window.update(cx, |_, window, _| window.refresh());
                }
            },
            cx,
        )
    }

    /// Sets the synchronous participant cleanup command used by window clear.
    pub fn clear_with(&self, callback: impl Fn(&mut App) + 'static, cx: &mut App) {
        self.0.update(cx, |state, _| state.clear_with(callback));
    }

    pub(super) fn downgrade(&self) -> WeakEntity<SelectableTextState> {
        self.0.downgrade()
    }
}

impl SelectionEndpoint {
    pub(super) fn snapshot(&self) -> TextSelectionEndpoint {
        let snapshot = TextSelectionEndpoint::new(self.entity_id(), self.point);
        if let Some(content_key) = self.content_key {
            snapshot.with_content_key(content_key)
        } else {
            snapshot
        }
    }

    pub(super) fn resolve(
        &self,
        participants: &HashMap<EntityId, ParticipantRegistration>,
    ) -> Option<Point<Pixels>> {
        let participant = self.participant.as_ref()?;
        let registration = participants.get(&participant.entity_id())?;
        participant.upgrade()?;
        Some(
            self.point
                + registration.registration.scroll_offset
                + registration.registration.bounds.origin,
        )
    }

    pub(super) fn entity_id(&self) -> Option<EntityId> {
        self.participant
            .as_ref()
            .map(|participant| participant.entity_id())
    }

    /// This endpoint moved by `delta` within its participant, its content
    /// key to be resolved again.
    pub(super) fn moved(&self, delta: Point<Pixels>) -> Self {
        let point = self.point + delta;
        Self {
            point,
            content_key: None,
            content_key_resolver: self
                .content_key_resolver
                .clone()
                .map(|(resolver, _)| (resolver, point)),
            ..self.clone()
        }
    }
}

impl TouchSelection {
    pub(super) fn covers(&self, position: Point<Pixels>) -> bool {
        self.active
            && self
                .ui_bounds
                .iter()
                .chain(&self.previous_ui_bounds)
                .chain(self.handle_bounds.values().flatten())
                .any(|bounds| bounds.contains(&position))
    }

    /// Drops the handles and the menu; returns whether there were any.
    pub(super) fn reset(&mut self) -> bool {
        let had = self.active;
        self.handle_bounds.clear();
        self.active = false;
        self.menu_open = false;
        self.drag = None;
        self.last_edges.set(None);
        had
    }
}

impl WindowSelectionState {
    pub(super) fn acquire(window_id: gpui::WindowId, cx: &mut App) -> Entity<Self> {
        if !cx.has_global::<SelectionStateRegistry>() {
            cx.set_global(SelectionStateRegistry::default());
        }
        if let Some(state) = cx
            .global::<SelectionStateRegistry>()
            .0
            .get(&window_id)
            .and_then(WeakEntity::upgrade)
        {
            return state;
        }

        let active_scope = if cx.has_global::<PendingTextSelectionScopes>() {
            cx.global_mut::<PendingTextSelectionScopes>()
                .0
                .remove(&window_id)
                .unwrap_or_default()
        } else {
            TextSelectionScopeId::default()
        };

        let state = cx.new(move |cx| {
            let entity_id = cx.entity_id();
            cx.on_release(move |state: &mut WindowSelectionState, cx| {
                let handlers = state.clear_state(cx);
                if cx.has_global::<SelectionStateRegistry>() {
                    let registry = &mut cx.global_mut::<SelectionStateRegistry>().0;
                    if registry
                        .get(&window_id)
                        .is_some_and(|state| state.entity_id() == entity_id)
                    {
                        registry.remove(&window_id);
                    }
                }
                if !handlers.is_empty() {
                    cx.defer(move |cx| dispatch_clear_handlers(handlers, cx));
                }
            })
            .detach();
            Self {
                active_scope,
                entity_id: Some(entity_id),
                ..Self::default()
            }
        });
        cx.global_mut::<SelectionStateRegistry>()
            .0
            .insert(window_id, state.downgrade());
        state
    }

    #[cfg(test)]
    pub(super) fn ensure(window: &Window, cx: &mut App) -> Entity<Self> {
        Self::acquire(window.window_handle().window_id(), cx)
    }

    pub(super) fn existing(window: &Window, cx: &App) -> Option<Entity<Self>> {
        if !cx.has_global::<SelectionStateRegistry>() {
            return None;
        }
        cx.global::<SelectionStateRegistry>()
            .0
            .get(&window.window_handle().window_id())
            .and_then(WeakEntity::upgrade)
    }

    pub(super) fn stale_participants(
        &self,
        full_frame: bool,
    ) -> Vec<(EntityId, WeakEntity<SelectableTextState>)> {
        let generation = self.frame_generation.get();
        self.participants
            .borrow()
            .iter()
            .filter_map(|(id, participant)| {
                let registration = &participant.registration;
                let missed_frame = participant.generation != generation
                    && !registration.is_rendered()
                    && (full_frame || registration.rendered.is_some());
                (missed_frame || participant.participant.upgrade().is_none())
                    .then(|| (*id, participant.participant.clone()))
            })
            .collect()
    }

    pub(super) fn remove_stale_participants(
        &self,
        stale: Vec<(EntityId, WeakEntity<SelectableTextState>)>,
    ) -> Vec<Entity<SelectableTextState>> {
        let mut participants = self.participants.borrow_mut();
        stale
            .into_iter()
            .filter_map(|(id, participant)| {
                participants.remove(&id);
                participant.upgrade()
            })
            .collect()
    }

    /// Finishes bookkeeping through a read of the window entity. Updating it
    /// would invalidate every retained view that registered a participant.
    /// Returns whether one complete frame is needed to recover paint order.
    pub(super) fn finish_registrations(&self) -> bool {
        let generation = self.frame_generation.get();
        let mut participants = self.participants.borrow_mut();
        let mut order = self.paint_order.borrow_mut();
        let complete = participants.values().all(|participant| {
            !participant.registration.paint_order || participant.generation == generation
        });
        let refresh = if complete {
            let mut next = 0;
            for id in order.painted.drain(..) {
                if let Some(participant) = participants.get_mut(&id)
                    && participant.registration.paint_order
                {
                    next += 1;
                    participant.document_order = next;
                }
            }
            order.next = next;
            order.dirty = false;
            order.refresh_requested = false;
            false
        } else {
            let refresh = order.dirty && !order.refresh_requested;
            order.refresh_requested |= refresh;
            order.painted.clear();
            refresh
        };
        order.last = None;
        self.finish_frame_scheduled.set(false);
        self.layer_painted.set(false);
        self.frame_generation.set(generation.wrapping_add(1));
        refresh
    }
}
