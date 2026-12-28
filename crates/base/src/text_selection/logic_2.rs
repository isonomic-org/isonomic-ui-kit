use super::*;

impl WindowSelectionState {
    /// Records one participant in constant time, even during a selection.
    /// Full publication belongs to input handling or the end of the frame,
    /// never to each participant's draw callback.
    pub(super) fn register_quietly(
        &self,
        selection: &TextSelectionHandle,
        registration: TextSelectionRegistration,
    ) {
        let mut participants = self.participants.borrow_mut();
        let previous = participants.get(&selection.entity_id());
        if self.is_selecting
            && registration.self_scroll
            && self.anchor.as_ref().and_then(SelectionEndpoint::entity_id)
                == Some(selection.entity_id())
            && previous.is_some_and(|previous| {
                previous.registration.scroll_offset != registration.scroll_offset
                    || previous.registration.bounds != registration.bounds
            })
        {
            self.refresh_held_cursor.set(true);
        }
        // The handles sit on the painted ends; when those moved — a scroll, a
        // reflow, a select-all — whoever draws the handles needs to know.
        if self.touch.active
            && previous.is_none_or(|previous| {
                previous.registration.selection_edges != registration.selection_edges
            })
        {
            self.touch_edges_moved.set(true);
        }
        let generation = self.frame_generation.get();
        let document_order = if registration.paint_order {
            let mut order = self.paint_order.borrow_mut();
            let previous = previous.filter(|previous| previous.registration.paint_order);
            let number = previous.map_or_else(
                || {
                    order.next += 1;
                    order.dirty = true;
                    order.next
                },
                |previous| previous.document_order,
            );
            // Reparenting an element changes its keyed marker and may move it
            // among retained siblings. Geometry alone is not a topology change:
            // scrolling an ancestor moves its text without changing its order.
            if previous.is_some_and(|previous| {
                previous
                    .registration
                    .rendered
                    .as_ref()
                    .map(|marker| marker.entity_id())
                    != registration
                        .rendered
                        .as_ref()
                        .map(|marker| marker.entity_id())
            }) {
                order.dirty = true;
            }
            let inverted = order.last.is_some_and(|last| last > number);
            order.dirty |= inverted;
            order.last = Some(number);
            // As with geometry, a handle painted twice takes its last position.
            order.painted.push(selection.entity_id());
            number
        } else {
            registration.document_order
        };
        participants.insert(
            selection.entity_id(),
            ParticipantRegistration {
                participant: selection.downgrade(),
                registration: Rc::new(registration),
                document_order,
                generation,
            },
        );
    }

    #[cfg(test)]
    pub(super) fn register_participant(
        &mut self,
        selection: TextSelectionHandle,
        registration: TextSelectionRegistration,
        cx: &mut App,
    ) {
        self.register_quietly(&selection, registration);
        self.publish_snapshots(cx);
    }

    /// Starts a selection gesture using bounds hit testing (useful to adapters/tests).
    #[cfg(test)]
    pub(super) fn begin(&mut self, position: Point<Pixels>, extend: bool, cx: &mut App) {
        self.begin_impl(position, extend, false, None, cx);
    }

    /// Updates the current gesture using bounds hit testing.
    #[cfg(test)]
    pub(super) fn update(&mut self, position: Point<Pixels>, cx: &mut App) {
        self.update_impl(position, None, cx);
    }

    /// Ends the current gesture and keeps its selection visible.
    pub fn end(&mut self, cx: &mut App) {
        self.pending_extension_anchor = None;
        if !self.is_selecting {
            return;
        }
        self.is_selecting = false;
        self.press_position = None;
        if !self.did_hit_text {
            self.anchor = None;
            self.cursor = None;
        }
        self.stop_anchor_auto_scroll(cx);
        self.publish_snapshots(cx);
    }

    /// Clears both window selection and every participant's local selection.
    pub fn clear(&mut self, cx: &mut App) {
        let handlers = self.clear_state(cx);
        dispatch_clear_handlers(handlers, cx);
    }

    pub(super) fn clear_state(&mut self, cx: &mut App) -> Vec<ClearHandler> {
        self.draw_changed.get_mut().clear();
        self.table_cell_anchor.set(None);
        self.touch_select_all = false;
        self.stop_anchor_auto_scroll(cx);
        self.anchor = None;
        self.cursor = None;
        self.pending_extension_anchor = None;
        self.unit = None;
        self.is_selecting = false;
        self.press_position = None;
        self.did_hit_text = false;
        if self.touch.reset() {
            self.touch_changed(cx);
        }
        self.prune_dead_participants();
        self.participants
            .borrow()
            .values()
            .filter_map(|registration| registration.participant.upgrade())
            .filter_map(|participant| participant.update(cx, |state, cx| state.clear_state(cx)))
            .collect()
    }

    /// Tells whoever draws the handles and the menu that they changed.
    ///
    /// Deferred, because the change may come from a participant painting its
    /// selection ends: a notification raised inside a draw marks the view
    /// dirty but starts no frame, and the handles would sit where they were
    /// until something else redrew the window.
    ///
    /// The participants in the selection hear it too: they paint the
    /// handles, and lay the handles' hitboxes out from the ends they painted
    /// last frame, so they render once more. A participant under a cached
    /// view would otherwise not, and the next frame would replay this one,
    /// with no hitbox where a handle is.
    pub(super) fn touch_changed(&self, cx: &mut App) {
        let participants = self
            .participants
            .borrow()
            .values()
            .filter_map(|registration| registration.participant.upgrade())
            .filter(|participant| participant.read(cx).snapshot.is_some())
            .collect::<Vec<_>>();
        let entity_id = self.entity_id;
        cx.defer(move |cx| {
            for participant in participants {
                participant.update(cx, |_, cx| {
                    cx.emit(TextSelectionEvent::TouchSelectionChanged)
                });
            }
            if let Some(entity_id) = entity_id {
                cx.notify(entity_id);
            }
        });
    }

    /// Returns the current resolved selection endpoints.
    pub fn snapshot(&self) -> Option<TextSelectionSnapshot> {
        if !self.did_hit_text {
            return None;
        }
        let anchor_endpoint = self.anchor.as_ref()?;
        let cursor_endpoint = self.cursor.as_ref()?;
        let anchor = anchor_endpoint.resolve(&self.participants.borrow())?;
        let cursor = cursor_endpoint.resolve(&self.participants.borrow())?;
        (anchor != cursor).then(|| {
            TextSelectionSnapshot::new(anchor_endpoint.snapshot(), cursor_endpoint.snapshot())
                .with_selecting(self.is_selecting)
                .with_window_points(Some(TextSelectionWindowPoints { anchor, cursor }))
        })
    }

    /// The handles `participant` paints: the start when no participant
    /// earlier in document order has a selection end, the end when none
    /// later has. Participants paint in document order, so a later one that
    /// takes the end over has registered its ends by the time it asks.
    pub(super) fn touch_handles_of(
        &self,
        participant: EntityId,
    ) -> Vec<(SelectionEdge, Bounds<Pixels>)> {
        if !self.touch.active {
            return Vec::new();
        }
        let Some(own) = self.participants.borrow().get(&participant).cloned() else {
            return Vec::new();
        };
        let Some((start, end)) = own.registration.selection_edges else {
            return Vec::new();
        };
        if start == end {
            return Vec::new();
        }
        let order = own.document_order;
        let participants = self.participants.borrow();
        let others = participants.iter().filter(|(id, registration)| {
            **id != participant
                && registration.registration.scope == self.active_scope
                && registration.registration.selection_edges.is_some()
                && registration.participant.upgrade().is_some()
        });
        let (mut earlier, mut later) = (false, false);
        for (_, registration) in others {
            let other = registration.document_order;
            earlier |= other < order;
            later |= other > order;
        }
        let viewport = own.registration.hitbox.bounds;
        let mut handles = Vec::with_capacity(2);
        if !earlier && caret_in_view(start, viewport) {
            handles.push((SelectionEdge::Start, start));
        }
        if !later && caret_in_view(end, viewport) {
            handles.push((SelectionEdge::End, end));
        }
        handles
    }

    /// Records where the menu is painted this frame.
    pub(super) fn register_touch_ui(&mut self, bounds: Bounds<Pixels>) {
        self.touch.ui_bounds.push(bounds);
    }

    /// Records where `participant` painted its handles, which replace those
    /// it painted before.
    pub(super) fn register_handles(&mut self, participant: EntityId, bounds: Vec<Bounds<Pixels>>) {
        self.touch.handle_bounds.insert(participant, bounds);
    }

    pub(super) fn begin_in_window(
        &mut self,
        position: Point<Pixels>,
        extend: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.begin_impl(position, extend, true, Some(window), cx);
    }

    pub(super) fn update_in_window(
        &mut self,
        position: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if !cx.has_active_drag() {
            self.update_impl(position, Some(window), cx);
            self.update_auto_scroll(position, window, cx);
        }
    }

    /// The word or line of `participant` from the caret `start` to the caret
    /// `end`, both in window coordinates, that `click_count` clicks selected.
    pub(super) fn unit_of(
        &self,
        participant: &Entity<SelectableTextState>,
        start: Bounds<Pixels>,
        end: Bounds<Pixels>,
        click_count: usize,
        cx: &App,
    ) -> Option<SelectionUnit> {
        let registration = self
            .participants
            .borrow()
            .get(&participant.entity_id())?
            .registration
            .clone();
        let content_key_resolver = participant.read(cx).content_key_resolver.clone();
        let to_endpoint = |point: Point<Pixels>| {
            let content_point = point - registration.bounds.origin - registration.scroll_offset;
            SelectionEndpoint {
                participant: Some(participant.downgrade()),
                point: content_point,
                inside: true,
                inside_text: true,
                content_key: None,
                content_key_resolver: content_key_resolver
                    .clone()
                    .map(|resolver| (resolver, content_point)),
            }
        };
        Some(SelectionUnit {
            click_count,
            start: to_endpoint(start.origin),
            end: to_endpoint(end.origin),
            row_heights: (start.size.height, end.size.height),
        })
    }

    /// Keeps the gesture of the click that selected `unit` going: a drag
    /// from it, until the button is released, and a shift-click after it
    /// extend the selection by the same unit.
    pub(super) fn hold_unit(&mut self, unit: SelectionUnit, cx: &mut App) {
        self.unit = Some(unit);
        self.is_selecting = true;
        self.publish_snapshots(cx);
    }

    /// Moves the cursor to the edge of the unit at `position`, which
    /// `endpoint` hit, and the anchor to the far edge of `unit`. A pointer
    /// over no text moves the cursor to itself, as a plain drag does.
    pub(super) fn extend_unit(
        &mut self,
        unit: &SelectionUnit,
        position: Point<Pixels>,
        endpoint: SelectionEndpoint,
        cx: &App,
    ) {
        let (start, end) = {
            let participants = self.participants.borrow();
            (
                unit.start.resolve(&participants),
                unit.end.resolve(&participants),
            )
        };
        let (Some(start), Some(end)) = (start, end) else {
            self.did_hit_text |= endpoint.inside_text;
            self.cursor = Some(endpoint);
            return;
        };
        let (start_height, end_height) = unit.row_heights;
        let before =
            position.y < start.y || (position.y < start.y + start_height && position.x < start.x);
        let after = position.y >= end.y + end_height || (position.y >= end.y && position.x > end.x);
        if !before && !after {
            // A participant's own multi-click selection stands until the
            // pointer leaves it.
            if self.anchor.is_some() {
                self.anchor = Some(unit.start.clone());
                self.cursor = Some(unit.end.clone());
                self.did_hit_text = true;
            }
            return;
        }
        let (edge, anchor) = if before {
            (SelectionEdge::Start, &unit.end)
        } else {
            (SelectionEdge::End, &unit.start)
        };
        let cursor = Self::unit_edge_at(&endpoint, position, unit.click_count, edge, cx);
        self.anchor = Some(anchor.clone());
        self.cursor = Some(cursor.unwrap_or(endpoint));
        self.did_hit_text = true;
    }

    /// `endpoint`, hit at `position`, moved to the `edge` of the word or line
    /// under the pointer.
    pub(super) fn unit_edge_at(
        endpoint: &SelectionEndpoint,
        position: Point<Pixels>,
        click_count: usize,
        edge: SelectionEdge,
        cx: &App,
    ) -> Option<SelectionEndpoint> {
        if !endpoint.inside {
            return None;
        }
        let participant = endpoint.participant.as_ref()?.upgrade()?;
        let runs = participant.read(cx).runs.borrow();
        let run = runs.iter().find(|run| run.bounds.contains(&position))?;
        if run.text.len() != run.layout.len() {
            return None;
        }
        // Past the end of a row, the pointer takes the character closest to it.
        let offset = run
            .index_for_position(position)
            .unwrap_or_else(|closest| closest);
        let (start, end) = unit_carets(run, offset, click_count)?;
        let caret = match edge {
            SelectionEdge::Start => start,
            SelectionEdge::End => end,
        };
        Some(endpoint.moved(caret.origin - position))
    }

    pub(super) fn begin_impl(
        &mut self,
        position: Point<Pixels>,
        extend: bool,
        already_prepared: bool,
        window: Option<&mut Window>,
        cx: &mut App,
    ) {
        GlobalState::init(cx);
        if GlobalState::is_text_selection_suppressed(cx) {
            self.pending_extension_anchor = None;
            return;
        }
        let previous_anchor = extend
            .then(|| {
                self.pending_extension_anchor
                    .take()
                    .or_else(|| self.anchor.clone())
            })
            .flatten()
            .filter(|anchor| anchor.resolve(&self.participants.borrow()).is_some());
        if !extend && !already_prepared {
            self.clear(cx);
        }
        let endpoint = self.endpoint(position, window.as_deref(), cx);
        let focus_participant = endpoint
            .inside
            .then(|| endpoint.participant.clone())
            .flatten();
        self.press_position = previous_anchor.is_none().then_some(position);
        let anchor = previous_anchor.unwrap_or_else(|| endpoint.clone());
        self.anchor = Some(anchor.clone());
        self.cursor = Some(endpoint.clone());
        self.did_hit_text = anchor.inside_text || endpoint.inside_text;
        self.is_selecting = true;
        // A shift-click after a double or triple click extends by its unit.
        if let Some(unit) = extend.then(|| self.unit.clone()).flatten() {
            self.extend_unit(&unit, position, endpoint, cx);
        }
        if let Some(participant) = focus_participant.and_then(|participant| participant.upgrade()) {
            if let Some(window) = window {
                participant.update(cx, |state, cx| state.focus(window, cx));
            }
        }
        self.publish_snapshots(cx);
    }
}
