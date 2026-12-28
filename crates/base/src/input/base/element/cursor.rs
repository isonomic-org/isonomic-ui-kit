use super::*;

impl<M: InputModeKind> TextElement<M> {
    /// Lays out the carets and updates the scroll position for the active one.
    pub(super) fn layout_cursors(
        &self,
        last_layout: &LastLayout,
        bounds: &mut Bounds<Pixels>,
        scroll_size: Size<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> (Vec<CursorRenderInfo>, Point<Pixels>, Option<usize>, bool) {
        let state = self.state.read(cx);

        let line_height = last_layout.line_height;
        let visible_range = &last_layout.visible_range;
        let lines = &last_layout.lines;
        let line_number_width = last_layout.line_number_width;

        let active_id = state.active_selection().id;
        let mut scroll_offset = state.scroll_handle.offset();
        let mut current_row = None;
        let mut resize_reveal_owned = false;
        let mut cursor_infos: Vec<CursorRenderInfo> = Vec::with_capacity(state.selections.len());

        // Padding kept between the cursor and the viewport's top/bottom
        // edges, used by the auto-scroll-into-view computation below.
        let top_bottom_margin = cursor_surrounding_padding(
            state.mode.is_auto_grow(),
            state.cursor_surrounding_lines,
            viewport_visible_lines(bounds.size.height, line_height),
            line_height,
        );

        // Keep a visible, focused caret visible when its viewport reflows, but
        // do not undo deliberate scrolling away from an unchanged selection.
        let resized = state.last_bounds.is_some_and(|old| old.size != bounds.size)
            || state
                .last_layout
                .as_ref()
                .is_some_and(|old| old.line_height != line_height);
        let reveal_on_resize = resized
            && state.deferred_scroll_offset.is_none()
            && state.focus_handle.is_focused(window)
            && state.prepaint_caret_geometry.is_some_and(|old| {
                // An unshaped caret has provisional x until the notified
                // repaint. Consecutive resize frames retain ownership only
                // while no intervening scroll changed the viewport.
                if old.resize_reveal_owned {
                    return old.scroll_offset() == scroll_offset;
                }
                let caret = old.cursor_bounds();
                let viewport = old.input_bounds();
                let top = caret.top() + scroll_offset.y;
                // Cached x already contains its painted scroll; account only
                // for a wheel offset change since that geometry was produced.
                let left = caret.left() + scroll_offset.x - old.scroll_offset().x;
                top >= viewport.top()
                    && top + caret.size.height <= viewport.bottom()
                    && left >= viewport.left()
                    && left + caret.size.width <= viewport.right()
            });

        // Resolve a cursor or selection endpoint to a content-space position.
        let visible_buffer_lines = &last_layout.visible_buffer_lines;
        let caret_for = |row: usize, offset: usize, affinity: bool| -> Point<Pixels> {
            // y of the top of buffer line `row` in content space.
            let top = line_height * state.display_map.buffer_line_to_display_row(row);
            let line_origin = point(px(0.), top);

            if let Some(vi) = visible_buffer_lines.iter().position(|&bl| bl == row) {
                let line = &lines[vi];
                let line_start = last_layout.visible_line_byte_offsets[vi];
                let local = offset.saturating_sub(line_start);
                if let Some(pos) = line.position_for_index(local, last_layout, affinity) {
                    return line_origin + pos;
                }
            }
            if state.masks_by_char() {
                return line_origin;
            }
            point(
                px(0.),
                line_height * state.display_map.offset_to_display_row(offset, affinity),
            )
        };

        let cursor_height = 0.85 * line_height;

        for selection in state.selections.iter() {
            let is_active = selection.id == active_id;

            let mut selected_range = *selection;
            let mut cursor = selection.cursor_offset();
            if is_active {
                if let Some(ime_marked_range) = &state.ime_marked_range {
                    selected_range = (ime_marked_range.end..ime_marked_range.end).into();
                    cursor = ime_marked_range.end;
                }
            }
            let is_selected_all = selected_range.len() == state.text.len();

            // Buffer rows from the raw (pre-mask) offsets, used to locate the cursor line.
            let cursor_row = state.text.offset_to_point(cursor).row;

            // Skip inactive cursors that are far outside the visible range. The
            // active cursor is always processed so scroll tracking keeps working.
            if !is_active
                && (cursor_row + 2 < visible_range.start || cursor_row > visible_range.end + 2)
            {
                continue;
            }

            let sel_start_row = state.text.offset_to_point(selected_range.start).row;
            let sel_end_row = state.text.offset_to_point(selected_range.end).row;
            if state.masks_by_char() {
                selected_range.start = masked_display_offset(&state.text, selected_range.start);
                selected_range.end = masked_display_offset(&state.text, selected_range.end);
                cursor = masked_display_offset(&state.text, cursor);
            }

            let affinity = is_active && state.cursor_line_end_affinity;
            let cursor_pos = caret_for(cursor_row, cursor, affinity);
            let cursor_start = caret_for(sel_start_row, selected_range.start, false);
            let cursor_end = caret_for(sel_end_row, selected_range.end, false);

            if is_active {
                current_row = Some(cursor_row);

                let selection_changed = state.last_selected_range != Some(selected_range);
                let auto_scrolling = state.auto_scroll.is_active();
                if (selection_changed || reveal_on_resize) && !is_selected_all {
                    // Resize-follow owns only vertical visibility. An unshaped
                    // target has no reliable x; retain the existing x offset.
                    if selection_changed {
                        // Right-aligned carets are clamped instead of scrolling.
                        let safety_margin = match last_layout.text_align {
                            TextAlign::Left => RIGHT_MARGIN,
                            TextAlign::Right => px(0.),
                            TextAlign::Center => CURSOR_WIDTH,
                        };
                        scroll_offset.x = if scroll_offset.x + cursor_pos.x
                            > (bounds.size.width - line_number_width - safety_margin)
                        {
                            bounds.size.width - line_number_width - safety_margin - cursor_pos.x
                        } else if scroll_offset.x + cursor_pos.x < px(0.) {
                            -cursor_pos.x
                        } else {
                            scroll_offset.x
                        };
                    }

                    // Vertical cursor-follow is suppressed while auto-scroll manages the y axis,
                    // to prevent fighting the background scroll task.
                    if !auto_scrolling {
                        scroll_offset.y = reveal_row(
                            scroll_offset.y,
                            cursor_pos.y,
                            line_height,
                            bounds.size.height,
                            top_bottom_margin,
                        );
                        resize_reveal_owned = reveal_on_resize;
                    }

                    // For selection to move scroll
                    if selection.reversed {
                        if selection_changed && scroll_offset.x + cursor_start.x < px(0.) {
                            // selection start is out of left
                            scroll_offset.x = -cursor_start.x;
                        }
                        if !auto_scrolling && scroll_offset.y + cursor_start.y < px(0.) {
                            // selection start is out of top
                            scroll_offset.y = -cursor_start.y;
                        }
                    } else {
                        // TODO: Consider to remove this part,
                        // maybe is not necessary (But selection_reversed is needed).
                        if selection_changed && scroll_offset.x + cursor_end.x <= px(0.) {
                            // selection end is out of left
                            scroll_offset.x = -cursor_end.x;
                        }
                        if !auto_scrolling && scroll_offset.y + cursor_end.y <= px(0.) {
                            // selection end is out of top
                            scroll_offset.y = -cursor_end.y;
                        }
                    }
                }
            }

            // Apply the final horizontal offset to every caret after cursor-follow and
            // deferred scrolling have been resolved, regardless of selection order.
            let cursor_x = bounds.left() + cursor_pos.x + line_number_width;
            cursor_infos.push(CursorRenderInfo {
                bounds: Bounds::new(
                    point(
                        cursor_x,
                        bounds.top() + cursor_pos.y + ((line_height - cursor_height) / 2.),
                    ),
                    size(CURSOR_WIDTH, cursor_height),
                ),
                is_active,
            });
        }

        if let Some(deferred_scroll_offset) = state.deferred_scroll_offset {
            scroll_offset = deferred_scroll_offset;
        }
        scroll_offset.x = clamp_horizontal_scroll_offset(
            scroll_offset.x,
            scroll_size.width,
            bounds.size.width,
            last_layout.text_align,
        );
        for info in &mut cursor_infos {
            info.bounds.origin.x += scroll_offset.x;
            // Right-aligned text keeps the caret inside the viewport edge.
            if last_layout.text_align == TextAlign::Right {
                info.bounds.origin.x = info.bounds.origin.x.min(bounds.right() - CURSOR_WIDTH);
            }
        }
        scroll_offset.y =
            clamp_vertical_scroll_offset(scroll_offset.y, scroll_size.height, bounds.size.height);

        bounds.origin = bounds.origin + scroll_offset;

        (
            cursor_infos,
            scroll_offset,
            current_row,
            resize_reveal_owned,
        )
    }
}
