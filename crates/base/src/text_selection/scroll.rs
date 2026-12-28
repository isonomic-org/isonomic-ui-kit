use super::*;

impl TextSelectionRegistration {
    /// Marks a participant that scrolls its own content in response to
    /// [`TextSelectionEvent::AutoScroll`]. Drag auto-scroll then drives it
    /// directly, measured against its own bounds, instead of synthesizing a
    /// wheel event for the nearest scrollable ancestor.
    pub(crate) fn with_self_scroll(mut self, self_scroll: bool) -> Self {
        self.self_scroll = self_scroll;
        self
    }

    /// Sets the participant's content scroll offset.
    pub fn with_scroll_offset(mut self, scroll_offset: Point<Pixels>) -> Self {
        self.scroll_offset = scroll_offset;
        self
    }

    /// Returns the participant's content scroll offset.
    pub const fn scroll_offset(&self) -> Point<Pixels> {
        self.scroll_offset
    }
}

impl SelectableTextState {
    /// Sets the text copied by this participant when it participates in selection.
    pub(super) fn set_fallback_copy_text(&mut self, text: impl Into<String>) {
        self.fallback_copy_text = text.into();
        *self.projected_copy_text.get_mut() = None;
    }

    /// Installs a participant-specific copy projection.
    pub(super) fn copy_with(&mut self, callback: impl Fn(&mut App) -> String + 'static) {
        self.copy = Some(Rc::new(callback));
    }

    pub(super) fn set_auto_scroll(&self, delta: Option<Pixels>, cx: &mut Context<Self>) {
        cx.emit(TextSelectionEvent::AutoScroll(delta));
    }

    pub(super) fn copy_item(&self, document_order: u64) -> Option<CopyItem> {
        (self.snapshot.is_some() || self.local_selection).then(|| CopyItem {
            document_order,
            callback: self.copy.clone(),
            fallback: self
                .projected_copy_text
                .borrow()
                .clone()
                .unwrap_or_else(|| self.fallback_copy_text.clone()),
        })
    }
}

impl TextSelectionHandle {
    /// Sets the fallback text copied while this participant participates.
    pub fn set_fallback_copy_text(&self, text: impl Into<String>, cx: &mut App) {
        self.0
            .update(cx, |state, _| state.set_fallback_copy_text(text));
    }

    /// The projected text this participant adds to the window's selected
    /// text, or `None` when it adds none or copies through its own callback.
    pub(crate) fn projected_copy_text(&self, cx: &App) -> Option<String> {
        self.0
            .read(cx)
            .copy_item(0)
            .filter(|item| item.callback.is_none())
            .map(|item| item.fallback)
    }

    /// Sets a participant-specific copy projection.
    pub fn copy_with(&self, callback: impl Fn(&mut App) -> String + 'static, cx: &mut App) {
        self.0.update(cx, |state, _| state.copy_with(callback));
    }
}

impl TouchSelection {
    /// A new frame begins: what was painted last frame is kept one frame more.
    pub(super) fn begin_frame(&mut self) {
        self.previous_ui_bounds = std::mem::take(&mut self.ui_bounds);
    }
}

impl WindowSelectionState {
    /// Sweeps participants after a rendered frame has completed.
    ///
    /// Registrations are stamped with the current generation while any sibling
    /// is painting. Sweeping only after paint makes registration independent of
    /// whether a participant or the lifecycle element paints first.
    ///
    /// A missed generation alone does not mean the participant left the window:
    /// a cached view replays its recorded frame, painting the same text at the
    /// same place without running any of its elements. Such a participant keeps
    /// the registration it last reported, which still describes what is on
    /// screen; only one whose element GPUI has dropped is swept.
    ///
    /// Removing an endpoint also retires the window's gesture. Clearing only
    /// the participant snapshot would restore that selection if its retained
    /// entity were registered again.
    #[cfg(test)]
    pub(super) fn finish_frame(&mut self, cx: &mut App) -> Vec<ClearHandler> {
        let stale = self.stale_participants(true);
        let mut handlers = if self.endpoint_departed(&stale) {
            self.clear_state(cx)
        } else {
            Vec::new()
        };
        let departed = self.remove_stale_participants(stale);
        handlers.extend(clear_departed_participants(departed, cx));
        self.finish_registrations();
        self.publish_snapshots(cx);
        handlers
    }

    pub(super) fn schedule_finish_frame(&self) -> bool {
        !self.finish_frame_scheduled.replace(true)
    }

    pub(super) fn copy_items(&self, cx: &App) -> Vec<CopyItem> {
        self.participants
            .borrow()
            .values()
            .filter_map(|registration| {
                let participant = registration.participant.upgrade()?;
                participant.read(cx).copy_item(registration.document_order)
            })
            .collect()
    }

    pub(super) fn close_edit_menu(&mut self, cx: &mut App) {
        if !self.touch.menu_open {
            return;
        }
        self.touch.menu_open = false;
        self.touch_changed(cx);
    }

    /// The handles follow the text, but the menu would sit over whatever
    /// scrolls underneath it: it steps aside while a finger scrolls and comes
    /// back over the handles once the finger lifts.
    pub(super) fn edit_menu_on_scroll(&mut self, phase: TouchPhase, cx: &mut App) {
        if !self.touch.active || self.touch.drag.is_some() {
            return;
        }
        match phase {
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if !self.touch.menu_open {
                    self.touch.menu_open = true;
                    self.touch_changed(cx);
                }
            }
            _ => self.close_edit_menu(cx),
        }
    }

    pub(super) fn update_auto_scroll(
        &mut self,
        position: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        // A finished gesture keeps its anchor for shift-click extension; only
        // a live drag may scroll.
        if !self.is_selecting {
            return;
        }
        let Some((_, registration)) = self.anchor_registration() else {
            return;
        };
        // Exactly one writer per drag: a participant that scrolls its own
        // content is notified directly; anything else gets a synthetic wheel.
        if registration.self_scroll {
            self.auto_scroll.stop();
            self.update_participant_auto_scroll(position, cx);
            return;
        }
        // Keeps the synthesized wheel event hit-testing inside the viewport.
        const HIT_TEST_INSET: Pixels = px(1.);
        // No text is hidden in either direction, or the viewport leaves an
        // empty clamp range below — stop.
        let Some(visible_bounds) = self.auto_scroll_viewport(&registration).filter(|bounds| {
            bounds.size.width >= HIT_TEST_INSET * 2. && bounds.size.height >= HIT_TEST_INSET * 2.
        }) else {
            self.stop_anchor_auto_scroll(cx);
            return;
        };
        let delta = AutoScroll::compute_delta(position.y, visible_bounds);
        let event_position = point(
            position.x.clamp(
                visible_bounds.left() + HIT_TEST_INSET,
                visible_bounds.right() - HIT_TEST_INSET,
            ),
            position.y.clamp(
                visible_bounds.top() + HIT_TEST_INSET,
                visible_bounds.bottom() - HIT_TEST_INSET,
            ),
        );
        self.auto_scroll.last_drag_position = Some(event_position);
        self.auto_scroll_stall = (None, 0);
        let window = window.window_handle();
        self.auto_scroll.set(delta, cx, move |delta, state, cx| {
            let Some(position) = state.auto_scroll.last_drag_position else {
                return;
            };
            // Hold off once the container has shown, over a few ticks, that
            // it has nowhere left to go; the next move of the finger asks
            // again.
            const STALLED_TICKS: u8 = 3;
            let geometry = state
                .anchor_registration()
                .map(|(_, registration)| (registration.bounds, registration.scroll_offset));
            let (last, stalled) = &mut state.auto_scroll_stall;
            if *last == geometry {
                *stalled = stalled.saturating_add(1);
                if *stalled >= STALLED_TICKS {
                    return;
                }
            } else {
                *last = geometry;
                *stalled = 0;
            }
            let window = window;
            cx.defer(move |cx| {
                _ = window.update(cx, |_, window, cx| {
                    window.dispatch_event(
                        ScrollEvent {
                            position,
                            delta: ScrollDelta::Pixels(point(px(0.), -delta)),
                            ..Default::default()
                        }
                        .to_platform_input(),
                        cx,
                    );
                });
            });
        });
    }

    /// The viewport a drag scrolls: between the nearest edges above and below
    /// `anchor` that cut selectable text off. A clip that hides no text, such as
    /// a rounded card around the anchor, is not an edge. A side with no hidden
    /// text has no edge, so the pointer never reaches it and nothing scrolls
    /// that way. `None` when no text is hidden at all.
    ///
    /// The edges stay where they are while the content scrolls, so a drag keeps
    /// scrolling the same region after the anchor has moved out of view.
    pub(super) fn auto_scroll_viewport(
        &self,
        anchor: &TextSelectionRegistration,
    ) -> Option<Bounds<Pixels>> {
        // Farther than any pointer position, for a side with no edge.
        const NO_EDGE: Pixels = px(1e7);
        let anchor_mask = anchor.hitbox.content_mask.bounds;
        let mut top = None::<Pixels>;
        let mut bottom = None::<Pixels>;
        for participant in self.participants.borrow().values() {
            let registration = &participant.registration;
            if registration.scope != self.active_scope {
                continue;
            }
            let mask = registration.hitbox.content_mask.bounds;
            if registration.bounds.top() < mask.top() && mask.top() <= anchor_mask.top() {
                top = Some(top.map_or(mask.top(), |top| top.max(mask.top())));
            }
            if registration.bounds.bottom() > mask.bottom() && mask.bottom() >= anchor_mask.bottom()
            {
                bottom = Some(bottom.map_or(mask.bottom(), |bottom| bottom.min(mask.bottom())));
            }
        }
        if top.is_none() && bottom.is_none() {
            return None;
        }
        Some(Bounds::from_corners(
            point(anchor_mask.left(), top.unwrap_or(-NO_EDGE)),
            point(anchor_mask.right(), bottom.unwrap_or(NO_EDGE)),
        ))
    }

    /// Drives the anchor participant's own scrolling, measured against the
    /// visible portion of the participant's element bounds.
    pub(super) fn update_participant_auto_scroll(&self, position: Point<Pixels>, cx: &mut App) {
        let Some((participant, registration)) = self.anchor_registration() else {
            return;
        };
        let visible_bounds = registration
            .bounds
            .intersect(&registration.hitbox.content_mask.bounds);
        let delta = if visible_bounds.size.width > px(0.) && visible_bounds.size.height > px(0.) {
            AutoScroll::compute_delta(position.y, visible_bounds)
        } else {
            None
        };
        participant.update(cx, |state, cx| state.set_auto_scroll(delta, cx));
    }

    pub(super) fn stop_anchor_auto_scroll(&mut self, cx: &mut App) {
        self.auto_scroll.stop();
        let Some(participant) = self.anchor_participant() else {
            return;
        };
        participant.update(cx, |state, cx| state.set_auto_scroll(None, cx));
    }
}

impl TextSelection {
    /// Closes the edit menu and keeps the selection with its handles.
    pub fn close_edit_menu(window: &mut Window, cx: &mut App) {
        if let Some(state) = live_text_selection_state(window, cx) {
            state.update(cx, |state, cx| state.close_edit_menu(cx));
        }
    }
}
