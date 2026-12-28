use super::*;

impl<D> TableState<D>
where
    D: TableDelegate,
{
    pub(super) fn render_table_header(
        &mut self,
        scrollable_cols: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let horizontal_scroll_handle = self.horizontal_scroll_handle.clone();

        // Header leaf-column virtualization.
        //
        // `render_th` creates interactive elements with resize-handle listeners.
        // Calling it for every column every frame is O(n) in column count; with
        // 1000+ columns this alone drops FPS below 60 even in release mode.
        //
        // We restrict rendering to the columns currently visible inside the
        // overflow-scroll viewport, surrounding them with inert spacer divs:
        //
        //   [left_spacer] [visible columns…] [right_spacer] [last_empty_col]
        //
        // The spacers preserve the flex container's total content width so that
        // the scrollbar range stays correct.
        let total_cols = self.col_groups.len();
        let left_columns_count = scrollable_cols.start;
        let right_columns_start = scrollable_cols.end;
        let (visible_col_range, left_spacer) =
            self.calculate_visible_leaf_col_range(scrollable_cols.clone());

        let layout_len = self.header_layout.len();
        let header_row_height = self.header_row_height();

        // Reset fixed head columns bounds, if no fixed columns are present
        if left_columns_count == 0 {
            self.fixed_head_cols_bounds = Bounds::default();
        }
        if right_columns_start == total_cols {
            self.fixed_right_head_cols_bounds = Bounds::default();
        }

        let mut header = self.delegate_mut().render_header(window, cx);
        let style = header.style().clone();
        let layout = self.header_layout.clone();

        header
            // One header row holds every column header, including the pinned
            // ones, which are laid out in a separate container.
            .role(gpui::Role::Row)
            .aria_row_index(0)
            .h_flex()
            .w_full()
            .flex_shrink_0()
            .bg(cx.theme().tokens.table_head)
            .text_color(cx.theme().table_head_foreground)
            .refine_style(&style)
            .on_drag_move(cx.listener(|table, e: &DragMoveEvent<DragColumn>, _, cx| {
                let drag = e.drag(cx);
                let (drag_entity_id, drag_col_ix) = (drag.entity_id, drag.col_ix);

                let gap =
                    if drag_entity_id == cx.entity_id() && e.bounds.contains(&e.event.position) {
                        table.drag_gap_at(e.event.position.x, drag_col_ix)
                    } else {
                        None
                    };

                if table.col_drag_gap != gap {
                    table.col_drag_gap = gap;
                    cx.notify();
                }
            }))
            .on_drop(cx.listener(|table, drag: &DragColumn, window, cx| {
                if drag.entity_id != cx.entity_id() {
                    return;
                }

                // Insert the dragged column into the indicated gap.
                let Some(gap) = table.col_drag_gap.take() else {
                    return;
                };
                let to_ix = if drag.col_ix < gap { gap - 1 } else { gap };
                table.move_column(drag.col_ix, to_ix, window, cx);
            }))
            .when(self.cell_selectable && self.row_header, |this| {
                this.child(self.render_row_header_cell(0, true, cx))
            })
            .when(left_columns_count > 0, |this| {
                this.child(self.render_fixed_head_cols(
                    0..left_columns_count,
                    ColumnFixed::Left,
                    window,
                    cx,
                ))
            })
            .child(
                // Columns
                h_flex()
                    .id("table-head")
                    .size_full()
                    .overflow_scroll()
                    .relative()
                    .track_scroll(&horizontal_scroll_handle)
                    .bg(cx.theme().tokens.table_head)
                    .child(v_flex().min_w_full().flex_shrink_0().children(
                        layout.iter().enumerate().map(|(row_ix, row_cells)| {
                            let is_leaf_row = row_ix + 1 == layout_len;
                            h_flex()
                                .min_w_full()
                                .h(header_row_height)
                                .border_b_1()
                                .border_color(cx.theme().border)
                                .map(|this| {
                                    if is_leaf_row {
                                        // Leaf row: apply the spacer virtualization pattern.
                                        // Only columns in `visible_range` are rendered; the two
                                        // spacer divs preserve the container's total content width
                                        // so the scrollbar range stays correct.
                                        this.when(left_spacer > px(0.), |r| {
                                            r.child(div().w(left_spacer).h_full().flex_shrink_0())
                                        })
                                        .children(row_cells.iter().filter_map(|cell| {
                                            if cell.is_leaf {
                                                let ix = cell.leaf_col_ix?;
                                                if !visible_col_range.contains(&ix) {
                                                    return None;
                                                }
                                                Some(
                                                    self.render_th(ix, window, cx)
                                                        .into_any_element(),
                                                )
                                            } else {
                                                None
                                            }
                                        }))
                                        .when(visible_col_range.end < right_columns_start, |r| {
                                            let right_spacer: Pixels = self.col_groups
                                                [visible_col_range.end..right_columns_start]
                                                .iter()
                                                .map(|g| g.width)
                                                .sum();
                                            r.child(div().w(right_spacer).h_full().flex_shrink_0())
                                        })
                                        .child(self.delegate.render_last_empty_col(window, cx))
                                    } else {
                                        // Group header rows have far fewer cells (one per group),
                                        // so the cost of rendering all of them is negligible.
                                        this.children(row_cells.iter().filter_map(|cell| {
                                            if scrollable_cols.contains(&cell.start_leaf_col_ix) {
                                                if cell.is_leaf {
                                                    if let Some(ix) = cell.leaf_col_ix {
                                                        return Some(
                                                            self.render_th(ix, window, cx)
                                                                .into_any_element(),
                                                        );
                                                    }
                                                } else {
                                                    return Some(
                                                        self.delegate_mut()
                                                            .render_group_th(
                                                                &cell.label,
                                                                cell.col_span,
                                                                cell.width,
                                                                window,
                                                                cx,
                                                            )
                                                            .into_any_element(),
                                                    );
                                                }
                                            }
                                            None
                                        }))
                                        .child(self.delegate.render_last_empty_col(window, cx))
                                    }
                                })
                        }),
                    )),
            )
            .when(right_columns_start < total_cols, |this| {
                this.child(self.render_fixed_head_cols(
                    right_columns_start..total_cols,
                    ColumnFixed::Right,
                    window,
                    cx,
                ))
            })
    }

    /// Render the header cells of the fixed columns `cols` pinned to `side`,
    /// including group header cells that start in `cols`.
    pub(super) fn render_fixed_head_cols(
        &mut self,
        cols: Range<usize>,
        side: ColumnFixed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let view = cx.entity();
        let header_row_height = self.header_row_height();
        let layout = self.header_layout.clone();

        h_flex()
            .relative()
            .h_full()
            .flex_shrink_0()
            .bg(cx.theme().tokens.table_head)
            .child(
                v_flex()
                    .min_w_full()
                    .flex_shrink_0()
                    .children(layout.iter().map(|row_cells| {
                        h_flex()
                            .min_w_full()
                            .h(header_row_height)
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .children(row_cells.iter().filter_map(|cell| {
                                if !cols.contains(&cell.start_leaf_col_ix) {
                                    return None;
                                }

                                if cell.is_leaf {
                                    let ix = cell.leaf_col_ix?;
                                    Some(self.render_th(ix, window, cx).into_any_element())
                                } else {
                                    Some(
                                        self.delegate_mut()
                                            .render_group_th(
                                                &cell.label,
                                                cell.col_span,
                                                cell.width,
                                                window,
                                                cx,
                                            )
                                            .into_any_element(),
                                    )
                                }
                            }))
                    })),
            )
            .children(self.render_fixed_cols_border(side, cx))
            .on_prepaint(move |bounds, _, cx| {
                view.update(cx, |table, _| match side {
                    ColumnFixed::Left => table.fixed_head_cols_bounds = bounds,
                    ColumnFixed::Right => table.fixed_right_head_cols_bounds = bounds,
                })
            })
    }
}
