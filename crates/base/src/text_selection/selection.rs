use super::*;

impl TextSelectionSnapshot {
    /// Sets whether the pointer gesture is still active.
    pub(crate) const fn with_selecting(mut self, is_selecting: bool) -> Self {
        self.is_selecting = is_selecting;
        self
    }

    /// Returns whether the pointer gesture is still active.
    pub const fn is_selecting(&self) -> bool {
        self.is_selecting
    }
}

impl TextSelectionRegistration {
    /// Sets where the participant painted the two ends of its selection: the
    /// caret line box before its first selected character and the one after
    /// its last, in window coordinates. The touch handles are drawn there.
    pub fn with_selection_edges(mut self, start: Bounds<Pixels>, end: Bounds<Pixels>) -> Self {
        self.selection_edges = Some((start, end));
        self
    }

    /// Returns the caret line boxes at the participant's selection ends.
    pub const fn selection_edges(&self) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
        self.selection_edges
    }
}

impl SelectableTextState {
    /// Marks participant-local selection (for example select-all) as active.
    pub(super) fn set_local_selection(&mut self, active: bool) {
        self.local_selection = active;
    }

    /// Whether clearing the participant would change anything: it is part
    /// of the window selection, or selected on its own.
    pub(super) fn has_selection_to_clear(&self) -> bool {
        self.snapshot.is_some() || self.local_selection
    }
}

impl TextSelectionHandle {
    /// The current gesture's anchor cell, shared only by participants in its window.
    pub(crate) fn table_cell_selection(&self, cx: &App) -> Option<Bounds<Pixels>> {
        let state = self.window_selection(cx)?;
        let state = state.read(cx);
        if state.touch_select_all {
            return None;
        }
        let (anchor, bounds) = state.table_cell_anchor.get()?;
        (self.snapshot(cx)?.anchor() == anchor).then_some(bounds)
    }

    /// Retires an anchor projection when its participant replaces its content.
    pub(crate) fn clear_table_cell_selection(&self, cx: &App) {
        if let Some(state) = self.window_selection(cx) {
            let state = state.read(cx);
            if state
                .table_cell_anchor
                .get()
                .is_some_and(|(endpoint, _)| endpoint.entity_id() == Some(self.entity_id()))
            {
                state.table_cell_anchor.set(None);
            }
        }
    }

    pub(super) fn window_selection(&self, cx: &App) -> Option<Entity<WindowSelectionState>> {
        self.0
            .read(cx)
            .window_selection
            .borrow()
            .as_ref()?
            .upgrade()
    }

    /// Marks participant-local selection, such as select-all, as active.
    pub fn set_local_selection(&self, active: bool, cx: &mut App) {
        self.0
            .update(cx, |state, _| state.set_local_selection(active));
    }

    /// Returns whether participant-local selection is active.
    pub fn has_local_selection(&self, cx: &App) -> bool {
        self.0.read(cx).local_selection
    }
}

impl WindowSelectionState {
    #[cfg(test)]
    pub(super) fn selected_text(&self, cx: &mut App) -> String {
        resolve_copy_items(self.copy_items(cx), cx)
    }

    /// Whether the current endpoints take in at least one character of some
    /// participant's painted text, as opposed to two points with nothing
    /// between them.
    pub(super) fn selects_text(&self, cx: &App) -> bool {
        self.snapshot().is_some()
            && self.participants.borrow().values().any(|registration| {
                registration
                    .participant
                    .upgrade()
                    .is_some_and(|participant| {
                        let participant = participant.read(cx);
                        project_ranges(participant.snapshot, &participant.runs.borrow())
                            .ranges()
                            .iter()
                            .any(|range| range.as_ref().is_some_and(|range| !range.is_empty()))
                    })
            })
    }

    /// Returns whether a drag or a participant-local selection is active.
    pub fn has_selection(&self, cx: &App) -> bool {
        self.snapshot().is_some()
            || self.participants.borrow().values().any(|registration| {
                registration
                    .participant
                    .upgrade()
                    .is_some_and(|participant| participant.read(cx).local_selection)
            })
    }

    /// Returns whether a drag is currently in progress.
    #[cfg(test)]
    pub(super) fn is_selecting(&self) -> bool {
        self.is_selecting
    }

    /// The touch selection laid out for its handles and edit menu.
    ///
    /// The ends come from the participants: the first selected character of
    /// the earliest participant in document order and the last of the latest.
    /// A participant whose selection is entirely scrolled away paints no ends,
    /// so the handles disappear with the text they mark.
    pub(super) fn touch_selection(&self) -> Option<TouchSelectionSnapshot> {
        if !self.touch.active {
            return None;
        }
        // Each end with its owner's viewport: an end scrolled out of its
        // participant gets no handle.
        let mut start: Option<(u64, Bounds<Pixels>, bool)> = None;
        let mut end: Option<(u64, Bounds<Pixels>, bool)> = None;
        for registration in self.participants.borrow().values() {
            let geometry = &registration.registration;
            if geometry.scope != self.active_scope || registration.participant.upgrade().is_none() {
                continue;
            }
            let Some((edge_start, edge_end)) = geometry.selection_edges else {
                continue;
            };
            let order = registration.document_order;
            let viewport = geometry.hitbox.bounds;
            if start.is_none_or(|(best, ..)| order < best) {
                start = Some((order, edge_start, caret_in_view(edge_start, viewport)));
            }
            if end.is_none_or(|(best, ..)| order >= best) {
                end = Some((order, edge_end, caret_in_view(edge_end, viewport)));
            }
        }
        let edges = match (start, end) {
            (Some((_, start, start_visible)), Some((_, end, end_visible))) => {
                let edges = (start, end, start_visible, end_visible);
                self.touch.last_edges.set(Some(edges));
                edges
            }
            _ if self.touch.drag.is_some() => self.touch.last_edges.get()?,
            _ => return None,
        };
        let (start, end, start_visible, end_visible) = edges;
        Some(
            TouchSelectionSnapshot::new(start, end)
                .with_edge_visible(SelectionEdge::Start, start_visible)
                .with_edge_visible(SelectionEdge::End, end_visible)
                .with_menu_open(self.touch.menu_open)
                .with_dragging(self.touch.drag.map(|drag| drag.edge())),
        )
    }

    /// Keeps the selection a long press made, and opens the edit menu over it.
    pub(super) fn keep_touch_selection(&mut self, cx: &mut App) {
        self.touch.active = self.snapshot().is_some();
        self.touch.menu_open = self.touch.active;
        self.touch.drag = None;
        self.touch_changed(cx);
    }

    /// Whether a press at `position` acts on the selection instead of
    /// replacing it: one on a touch handle, the edit menu or an element
    /// marked with [`crate::ElementExt::keep_text_selection`].
    pub(super) fn keeps_selection_at(&self, position: Point<Pixels>, window: &Window) -> bool {
        // the bounds first: each hit test walks the frame's hitboxes
        self.touch.covers(position)
            || self.keep_regions.values().any(|hitbox| {
                hitbox.bounds.contains(&position) && hitbox.is_hovered_at(position, window)
            })
    }

    /// Selects all of the participant the touch selection started in.
    ///
    /// This stays a point selection — anchored on the participant's first
    /// line of text, ending on its last — rather than switching the
    /// participant to a local select-all: one selection, painted, reported
    /// and copied the one way, with handles that drag on from its ends.
    pub(super) fn select_all_touched(&mut self, cx: &mut App) {
        if !self.touch.active {
            return;
        }
        let Some((participant, registration)) = self.anchor_registration() else {
            return;
        };
        // From the participant's text runs, not its painted line bounds:
        // those are clipped to the viewport, and a message taller than the
        // screen would only select what is on it.
        let (anchor, cursor) = {
            let runs = &participant.read(cx).runs.borrow();
            let (Some(first), Some(last)) = (
                runs.iter().min_by_key(|run| run.document_order),
                runs.iter().max_by_key(|run| run.document_order),
            ) else {
                return;
            };
            let (Some(start), Some(end)) = (
                first.position_for_index(0),
                last.position_for_index(last.text.len()),
            ) else {
                return;
            };
            // Just inside the first and the last glyph, mid-line, so both
            // land on text.
            let inset = px(1.);
            (
                point(start.x + inset, start.y + first.layout.line_height() / 2.),
                point(end.x - inset, end.y + last.layout.line_height() / 2.),
            )
        };
        let content_key_resolver = participant.read(cx).content_key_resolver.clone();
        let to_endpoint = |window_point: Point<Pixels>| {
            let content_point =
                window_point - registration.bounds.origin - registration.scroll_offset;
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
        self.table_cell_anchor.set(None);
        self.touch_select_all = true;
        self.anchor = Some(to_endpoint(anchor));
        self.cursor = Some(to_endpoint(cursor));
        self.did_hit_text = true;
        self.is_selecting = false;
        self.press_position = None;
        self.touch.menu_open = true;
        self.publish_snapshots(cx);
        self.touch_changed(cx);
    }

    /// Selects the word or line under `position`, and returns it.
    pub(super) fn select_at(
        &mut self,
        position: Point<Pixels>,
        click_count: usize,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<SelectionUnit> {
        GlobalState::init(cx);
        if GlobalState::is_text_selection_suppressed(cx) {
            return None;
        }
        let hit = self.endpoint(position, Some(window), cx);
        if !hit.inside_text {
            return None;
        }
        let participant = hit.participant?.upgrade()?;
        let (start, end) =
            carets_for_multi_click(&participant.read(cx).runs.borrow(), position, click_count)?;
        let unit = self.unit_of(&participant, start, end, click_count, cx)?;
        self.anchor = Some(unit.start.clone());
        self.cursor = Some(unit.end.clone());
        self.did_hit_text = true;
        self.is_selecting = false;
        self.press_position = None;
        participant.update(cx, |state, cx| state.focus(window, cx));
        self.publish_snapshots(cx);
        Some(unit)
    }
}

impl TextSelection {
    /// Returns whether `position` hits selectable text in the active scope.
    ///
    /// Uses the current frame's registered text geometry and hitboxes without
    /// starting or changing a selection. Blank space and text outside the active
    /// selection scope do not match. A containing control can yield a long press
    /// to the window's text selection before claiming the gesture itself.
    /// Call during pointer dispatch with the event's position, so the hitboxes
    /// reflect the point being queried. Touch-selection controls and the
    /// elements marked with [`crate::ElementExt::keep_text_selection`] do not
    /// match.
    pub fn is_selectable_at(position: Point<Pixels>, window: &Window, cx: &mut App) -> bool {
        live_text_selection_state(window, cx).is_some_and(|state| {
            state.update(cx, |state, cx| {
                !state.keeps_selection_at(position, window)
                    && state.endpoint(position, Some(window), cx).inside_text
            })
        })
    }

    /// Returns the currently selected text in logical document order.
    pub fn selected_text(window: &mut Window, cx: &mut App) -> String {
        let Some(state) = live_text_selection_state(window, cx) else {
            return String::new();
        };
        let items = state.read(cx).copy_items(cx);
        resolve_copy_items(items, cx)
    }

    /// Returns whether the window has a geometry selection or any participant
    /// has an active participant-local selection such as select-all.
    pub fn has_selection(window: &mut Window, cx: &mut App) -> bool {
        live_text_selection_state(window, cx).is_some_and(|state| state.read(cx).has_selection(cx))
    }

    /// Calls `callback` whenever the touch selection changes: it appears, its
    /// handles move, its menu opens or closes, or it goes away. Whoever draws
    /// the handles and the menu re-renders from here.
    pub fn observe_touch_selection(
        window: &Window,
        cx: &mut App,
        callback: impl Fn(&mut App) + 'static,
    ) -> Subscription {
        let state = WindowSelectionState::acquire(window.window_handle().window_id(), cx);
        cx.observe(&state, move |_, cx| callback(cx))
    }

    /// Returns the selection a long press made, laid out for its handles and
    /// edit menu, or `None` when the selection was made with a pointer.
    pub fn touch_selection(window: &Window, cx: &App) -> Option<TouchSelectionSnapshot> {
        WindowSelectionState::existing(window, cx)?
            .read(cx)
            .touch_selection()
    }

    /// Selects all of the text the touch selection started in, keeping the
    /// handles and the edit menu over the result.
    pub fn select_all(window: &mut Window, cx: &mut App) {
        if let Some(state) = live_text_selection_state(window, cx) {
            state.update(cx, |state, cx| state.select_all_touched(cx));
        }
    }
}
