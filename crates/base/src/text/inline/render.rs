use super::*;

impl Element for Inline {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_element_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let text_style = self
            .text_style
            .clone()
            .unwrap_or_else(|| window.text_style());
        let runs = text_runs(self.text.len(), &text_style, &self.highlights);

        // Reuse the previous frame's shaped text when it was shaped from the
        // same text, runs and style; `StyledText` consumes its runs on every
        // layout, so they are handed over again either way.
        let retained = take_retained_layout(&self.state).filter(|retained| {
            retained.text == self.text
                && retained.runs == runs
                && retained.text_style == text_style
                && retained.base_rtl == self.base_rtl
        });
        self.styled_text = match retained {
            Some(retained) => retained.styled_text.with_runs(runs.clone()),
            None => with_base_direction(
                StyledText::new(self.text.clone()).with_runs(runs.clone()),
                self.base_rtl,
            ),
        };
        self.retained_key = Some((runs, text_style));
        let (layout_id, _) =
            self.styled_text
                .request_layout(global_element_id, inspector_id, window, cx);

        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let bounds = Bounds::new(self.paint_origin.unwrap_or(bounds.origin), bounds.size);
        self.styled_text
            .prepaint(id, inspector_id, bounds, &mut (), window, cx);
        self.rows = self.layout_rows(window);
        self.report_to_editor();

        // Report this element's laid-out extent so an ancestor TextView with
        // `max_lines` can snap its clip to a whole-line boundary. The state
        // stack only holds an entry during prepaint when that view set
        // `max_lines`, so this is a no-op otherwise.
        if let Some(text_view_state) = GlobalState::global(cx).text_view_state() {
            let state = text_view_state.read(cx);
            if state.max_lines.is_some()
                && let Ok(mut line_spans) = state.line_spans.lock()
            {
                line_spans.push(LineSpan {
                    top: bounds.top(),
                    bottom: bounds.bottom(),
                    line_height: window.line_height(),
                });
            }
        }

        self.request_reveal(window);

        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        self.prepaint_link_tooltip(&hitbox, window, cx);
        self.retain_styled_text(cx);
        hitbox
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let bounds = Bounds::new(self.paint_origin.unwrap_or(bounds.origin), bounds.size);
        #[cfg(feature = "test-support")]
        crate::test_support::record_text(self.text.clone(), false, bounds, window);
        let current_view = window.current_view();
        let hitbox = prepaint;
        if !self.reclaim_styled_text() {
            // Cannot happen (only this element takes what it handed over,
            // and a live state is never swept); skip the frame rather than
            // paint an unmeasured placeholder.
            return;
        }
        let text_layout = self.styled_text.layout().clone();
        let aligned = self.aligned_layout();
        if !self.range_backgrounds.is_empty() {
            self.paint_range_highlights(&text_layout, window);
        }
        self.paint_text(&text_layout, true, window, cx);

        // layout selections
        let (is_selectable, is_selection, selection) =
            self.layout_selections(&aligned, &bounds, cx);

        let Ok(mut state) = self.state.lock() else {
            self.paint_text(&text_layout, false, window, cx);
            return;
        };

        state.selection = selection;
        if let Some((source, range)) = &self.selection_source
            && let Some(selection) = selection
            && let Ok(mut source) = source.lock()
        {
            let start = range.start + selection.start;
            let end = range.start + selection.end;
            source.selection = Some(match source.selection {
                Some(previous) => Selection::new(previous.start.min(start), previous.end.max(end)),
                None => Selection::new(start, end),
            });
        }

        let shows_text_cursor = GlobalState::global(cx)
            .text_view_state()
            .is_some_and(|view| view.read(cx).shows_text_cursor());
        if (is_selection || is_selectable) && shows_text_cursor {
            window.set_cursor_style(CursorStyle::IBeam, &hitbox);
        }

        // link cursor pointer. Only text under the pointer reads where the pointer
        // is: under GPUI's retained views, reading it makes the text depend on
        // every pointer move, so a transcript of markdown would be drawn again
        // whenever the pointer moved anywhere.
        let hovered_link = hitbox
            .is_hovered(window)
            .then(|| Self::link_range_for_position(&aligned, &self.links, window.mouse_position()))
            .flatten();
        if hovered_link.is_some() {
            window.set_cursor_style(CursorStyle::PointingHand, &hitbox);
        }

        if self.link_tooltip
            && let Some(view) = GlobalState::global(cx).text_view_state()
        {
            let key = (state_key(&self.state), hitbox.bounds);
            let target = hovered_link.as_ref().and_then(|range| {
                self.links
                    .iter()
                    .find(|(candidate, _)| candidate == range)
                    .map(|(_, link)| (key, link.url.clone()))
            });
            let changed = view.update(cx, |state, _| {
                let owns_target = state
                    .link_tooltip_target
                    .as_ref()
                    .is_some_and(|(owner, _)| *owner == key);
                if (target.is_some() || owns_target) && state.link_tooltip_target != target {
                    state.link_tooltip_target = target;
                    true
                } else {
                    false
                }
            });
            if changed {
                cx.notify(current_view);
                window.request_animation_frame();
            }
        }

        if let Some(selection) = state.selection {
            let color = GlobalState::global(cx)
                .text_view_state()
                .map(|state| state.read(cx).text_view_style.selection())
                .unwrap_or_else(|| crate::Theme::global(cx).tokens.colors.selection);
            selection_paint::visit(
                &text_layout,
                &self.rows,
                selection.start.min(selection.end)..selection.start.max(selection.end),
                window.content_mask().bounds,
                &mut state.selection_rows,
                |rect| window.paint_quad(gpui::fill(rect, color)),
            );
            if let Some((start, end)) = Self::selection_edges(&selection, &aligned)
                && let Some(text_view_state) = GlobalState::global(cx).text_view_state()
            {
                text_view_state
                    .read(cx)
                    .selection_adapter
                    .register_selection_edges(start, end);
            }
        } else {
            state.selection_rows = None;
        }

        self.paint_text(&text_layout, false, window, cx);
        if !self.range_lines.is_empty() {
            self.paint_range_lines(&text_layout, window);
        }

        if is_selectable {
            if let Some(text_view_state) = GlobalState::global(cx).text_view_state() {
                let copy_layout = PaintedSelectionLayout::new(&text_layout, self.rows.clone());
                let text_bounds = Self::text_line_bounds(
                    &copy_layout,
                    text_layout.line_height(),
                    window.content_mask().bounds,
                );
                let adapter = &text_view_state.read(cx).selection_adapter;
                adapter.register_inline(text_bounds);
                adapter.register_text_run(
                    crate::TextSelectionRun::new(
                        self.text.clone(),
                        text_layout.clone(),
                        hitbox.bounds,
                    )
                    .with_rows(self.rows.clone())
                    .with_paragraph(self.selection_bounds),
                );
                let (source, range) = self
                    .selection_source
                    .as_ref()
                    .map(|(source, range)| (source, range.clone()))
                    .unwrap_or((&self.state, 0..self.text.len()));
                adapter.register_copy_projection(
                    super::super::selection_adapter::CopyProjection::Text(
                        InlineSelectionProjection {
                            source: Arc::downgrade(source),
                            range,
                            text: self.text.clone(),
                            layout: copy_layout,
                            selection_bounds: self.selection_bounds,
                        },
                    ),
                    cx,
                );
            }

            window.on_mouse_event({
                let hitbox = hitbox.clone();
                let text_layout = aligned.clone();
                let inline_state = self.state.clone();
                let text = self.text.clone();
                let text_view_state = GlobalState::global(cx).text_view_state();
                let line_bounds = self.selection_bounds;
                let paragraph_rows = self
                    .paragraph_rows
                    .or_else(|| line_bounds.map(ParagraphRows::single));
                move |event: &MouseDownEvent, phase, window, cx| {
                    if !phase.bubble()
                        || !hitbox.is_hovered(window)
                        || event.button != MouseButton::Left
                    {
                        return;
                    }

                    if event.click_count == 3
                        && let Some(rows) = paragraph_rows
                    {
                        GlobalState::suppress_text_selection(cx);
                        if let Some(view) = &text_view_state {
                            view.update(cx, |state, cx| state.set_multi_click_line(rows, cx));
                        }
                        cx.notify(current_view);
                        return;
                    }

                    // A finger selects read-only text with a long press only;
                    // a double tap selects nothing here, neither the mouse's
                    // plain word nor the window layer's touch selection. The
                    // handles and the menu on a double tap belong to `Input`.
                    if event.click_count == 2 && GlobalState::is_touch_press(cx) {
                        GlobalState::suppress_text_selection(cx);
                        return;
                    }

                    let kind = match event.click_count {
                        2 => TextViewMultiClickKind::Word,
                        3 => TextViewMultiClickKind::Paragraph,
                        _ => return,
                    };

                    let Some(range) = selection_for_multi_click(
                        &text,
                        &text_layout,
                        hitbox.bounds,
                        event.position,
                        kind,
                    ) else {
                        return;
                    };
                    let Some(carets) = range_carets(&text_layout, &range, line_bounds) else {
                        return;
                    };

                    let selected_text = text[range.clone()].to_string();

                    // This renderer owns multi-click selection. Prevent the
                    // window selection layer from handling the same press.
                    GlobalState::suppress_text_selection(cx);

                    if let Ok(mut inline_state) = inline_state.lock() {
                        inline_state.selection = Some(range.into());
                    }
                    if let Some(text_view_state) = &text_view_state {
                        text_view_state.update(cx, |state, cx| {
                            state.set_multi_click_selection(
                                event.position,
                                kind,
                                selected_text,
                                carets,
                                cx,
                            );
                        });
                    }
                    cx.notify(current_view);
                }
            });
        }

        // Mouse move: repaint only when the pointer enters, leaves or moves
        // between links, so the link cursor follows it. Hovering plain text
        // changes nothing painted.
        if !self.links.is_empty() {
            window.on_mouse_event({
                let hitbox = hitbox.clone();
                let text_layout = aligned.clone();
                let links = self.links.clone();
                let link_tooltip = self.link_tooltip;
                let mut hovered_link = hovered_link;
                move |event: &MouseMoveEvent, phase, window, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    if !hitbox.is_hovered(window) {
                        if link_tooltip && hovered_link.take().is_some() {
                            cx.notify(current_view);
                        }
                        return;
                    }

                    let updated =
                        Self::link_range_for_position(&text_layout, &links, event.position);
                    if hovered_link != updated || (link_tooltip && updated.is_some()) {
                        hovered_link = updated;
                        cx.notify(current_view);
                    }
                }
            });
        }

        if !is_selection {
            // click to open link
            window.on_mouse_event({
                let links = self.links.clone();
                let text_layout = aligned.clone();
                let hitbox = hitbox.clone();
                let text_view_state = GlobalState::global(cx).text_view_state();
                let link_click_handler = self.link_click_handler.clone();

                move |event: &MouseUpEvent, phase, window, cx| {
                    if !phase.bubble() || !hitbox.is_hovered(window) {
                        return;
                    }
                    if text_view_state
                        .as_ref()
                        .is_some_and(|state| state.read(cx).has_selection(cx))
                    {
                        return;
                    }

                    if let Some(link) =
                        Self::link_for_position(&text_layout, &links, event.position)
                    {
                        TextSelection::end(window, cx);
                        cx.stop_propagation();
                        let click = ClickEvent::Mouse(MouseClickEvent {
                            down: MouseDownEvent {
                                button: event.button,
                                position: event.position,
                                modifiers: event.modifiers,
                                click_count: event.click_count,
                                first_mouse: false,
                            },
                            up: event.clone(),
                        });
                        handle_link_click(&link_click_handler, link.url, click, window, cx);
                    }
                }
            });
        }

        drop(state);
        self.retain_styled_text(cx);
    }
}
