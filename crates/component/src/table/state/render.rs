use super::*;

impl<D> TableState<D>
where
    D: TableDelegate,
{
    /// Render the body cells of the fixed columns `cols` pinned to `side`.
    pub(super) fn render_fixed_cells(
        &mut self,
        row_ix: usize,
        cols: Range<usize>,
        side: ColumnFixed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let items: Vec<_> = cols
            .map(|col_ix| {
                let is_cell_selected = self.selected_cell() == Some((row_ix, col_ix));
                let is_cell_right_clicked = self.right_clicked_cell == Some((row_ix, col_ix));

                self.render_col_wrap(Some(row_ix), col_ix, window, cx)
                    .child(
                        self.a11y_cell(
                            self.render_cell(Some(row_ix), col_ix, window, cx)
                                .id(format!("table-cell:{}:{}", row_ix, col_ix))
                                .test_support(),
                            row_ix,
                            col_ix,
                            window,
                            cx,
                        )
                        .relative()
                        .child(self.measure_render_td(row_ix, col_ix, window, cx))
                        .when(is_cell_selected, |this| {
                            this.child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .bg(cx.theme().tokens.table_active)
                                    .border_1()
                                    .border_color(cx.theme().table_active_border),
                            )
                        })
                        .when(is_cell_right_clicked && !is_cell_selected, |this| {
                            this.child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .border_1()
                                    .border_color(cx.theme().table_active_border.opacity(0.5)),
                            )
                        })
                        .when(self.cell_selectable, |this| {
                            this.pressable(true)
                                .press_tint(cx)
                                .on_click(cx.listener(move |table, e, window, cx| {
                                    table.on_cell_click(e, row_ix, col_ix, window, cx);
                                }))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |table, e, window, cx| {
                                        table.on_cell_right_click(e, row_ix, col_ix, window, cx);
                                    }),
                                )
                        }),
                    )
            })
            .collect();

        h_flex()
            .relative()
            .h_full()
            .flex_shrink_0()
            .children(items)
            .children(self.render_fixed_cols_border(side, cx))
    }

    #[inline]
    pub(super) fn measure_render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if !crate::measure_enable() {
            return self
                .delegate
                .render_td(row_ix, col_ix, window, cx)
                .into_any_element();
        }

        let start = std::time::Instant::now();
        let el = self.delegate.render_td(row_ix, col_ix, window, cx);
        self._measure.push(start.elapsed());
        el.into_any_element()
    }

    pub(super) fn render_vertical_scrollbar(
        &mut self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        Some(
            div()
                .absolute()
                .top(self.header_band_height())
                .right_0()
                .bottom_0()
                .w(Scrollbar::width())
                .child(
                    Scrollbar::vertical(&self.vertical_scroll_handle)
                        .viewport_from_layout()
                        .when_some(self.options.scrollbar_mode, |this, mode| this.mode(mode))
                        .max_fps(60),
                ),
        )
    }

    pub(super) fn render_horizontal_scrollbar(
        &mut self,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .absolute()
            .left(self.fixed_head_cols_bounds.size.width)
            .right(self.fixed_right_head_cols_bounds.size.width)
            .bottom_0()
            .h(Scrollbar::width())
            .child(
                Scrollbar::horizontal(&self.horizontal_scroll_handle)
                    .viewport_from_layout()
                    .when_some(self.options.scrollbar_mode, |this, mode| this.mode(mode)),
            )
    }
}

impl<D> Render for TableState<D>
where
    D: TableDelegate,
{
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.measure(window, cx);

        let columns_count = self.delegate.columns_count(cx);
        let scrollable_cols = self.scrollable_cols();
        let rows_count = self.delegate.rows_count(cx);
        let loading = self.delegate.loading(cx);

        let row_height = self.options.size.table_row_height();
        let total_height = self
            .vertical_scroll_handle
            .0
            .borrow()
            .base_handle
            .bounds()
            .size
            .height;
        let actual_height = row_height * rows_count as f32;
        let extra_rows_count =
            self.calculate_extra_rows_needed(total_height, actual_height, row_height);
        let render_rows_count = if self.options.stripe {
            rows_count + extra_rows_count
        } else {
            rows_count
        };
        let has_right_click = self.right_clicked_row.is_some() || self.right_clicked_cell.is_some();
        let is_filled = total_height > Pixels::ZERO && total_height <= actual_height;

        let loading_view = if loading {
            Some(
                self.delegate
                    .render_loading(self.options.size, window, cx)
                    .into_any_element(),
            )
        } else {
            None
        };

        let empty_view = if rows_count == 0 {
            // The rows list is not rendered, so report the empty range here.
            self.update_visible_range_if_need(0..0, 0, Axis::Vertical, window, cx);
            Some(
                div()
                    .size_full()
                    .child(self.delegate.render_empty(window, cx))
                    .into_any_element(),
            )
        } else {
            None
        };

        let inner_table = v_flex()
            .id("table-inner")
            .test_support()
            .size_full()
            .overflow_hidden()
            .child(self.render_table_header(scrollable_cols.clone(), window, cx))
            .context_menu({
                let view = cx.entity();
                move |this, window: &mut Window, cx: &mut Context<PopupMenu>| {
                    if let Some(row_ix) = view.read(cx).right_clicked_row {
                        view.update(cx, |menu, cx| {
                            menu.delegate_mut().context_menu(row_ix, this, window, cx)
                        })
                    } else {
                        this
                    }
                }
            })
            .map(|this| {
                if rows_count == 0 {
                    this.children(empty_view)
                } else {
                    this.child(
                        h_flex().id("table-body").flex_grow_1().size_full().child(
                            uniform_list(
                                "table-uniform-list",
                                render_rows_count,
                                cx.processor(
                                    move |table, visible_range: Range<usize>, window, cx| {
                                        // Use `col.width` (always up-to-date) rather than
                                        // `col.bounds.size.width`, which is only set after
                                        // prepaint and is therefore zero on the first frame.
                                        let col_sizes: Rc<Vec<gpui::Size<Pixels>>> = Rc::new(
                                            table
                                                .col_groups
                                                .get(scrollable_cols.clone())
                                                .unwrap_or_default()
                                                .iter()
                                                .map(|col| gpui::Size {
                                                    width: col.width,
                                                    height: px(0.),
                                                })
                                                .collect(),
                                        );

                                        table.load_more_if_need(
                                            rows_count,
                                            visible_range.end,
                                            window,
                                            cx,
                                        );
                                        table.update_visible_range_if_need(
                                            visible_range.clone(),
                                            rows_count,
                                            Axis::Vertical,
                                            window,
                                            cx,
                                        );

                                        if visible_range.end > rows_count {
                                            table.scroll_to_row(
                                                std::cmp::min(
                                                    visible_range.start,
                                                    rows_count.saturating_sub(1),
                                                ),
                                                cx,
                                            );
                                        }

                                        let mut items = Vec::with_capacity(
                                            visible_range.end.saturating_sub(visible_range.start),
                                        );

                                        // Render fake rows to fill the table
                                        visible_range.for_each(|row_ix| {
                                            // Render real rows for available data
                                            items.push(table.render_table_row(
                                                row_ix,
                                                rows_count,
                                                scrollable_cols.clone(),
                                                col_sizes.clone(),
                                                columns_count,
                                                is_filled,
                                                window,
                                                cx,
                                            ));
                                        });

                                        items
                                    },
                                ),
                            )
                            .flex_grow_1()
                            .size_full()
                            .with_sizing_behavior(ListSizingBehavior::Auto)
                            .track_scroll(&self.vertical_scroll_handle)
                            .map(|rows| {
                                isonomic_ui_base::ScrollBounce::new(
                                    "table-scroll-bounce",
                                    &self.vertical_scroll_handle,
                                    rows,
                                )
                                .when_some(self.options.scroll_bounce, |bounce, on| {
                                    bounce.enabled(on)
                                })
                            })
                            .into_any_element(),
                        ),
                    )
                }
            });

        div()
            .size_full()
            .children(loading_view)
            .when(!loading, |this| {
                this.child(inner_table)
                    .child(ScrollableMask::new(
                        Axis::Horizontal,
                        &self.horizontal_scroll_handle,
                    ))
                    // Keep vertical wheel scrolling from leaking into an
                    // ancestor scroller. Skipped when the table is empty:
                    // the `uniform_list` is not rendered then, so the
                    // handle's offset and `max_offset` are stale.
                    .when(rows_count > 0, |this| {
                        this.child(ScrollableMask::new(
                            Axis::Vertical,
                            &self.vertical_scroll_handle.0.borrow().base_handle,
                        ))
                    })
                    .when(has_right_click, |this| {
                        this.on_mouse_down_out(cx.listener(|this, e, window, cx| {
                            this.on_row_right_click(e, None, window, cx);
                            cx.notify();
                        }))
                    })
            })
            .on_prepaint({
                let state = cx.entity();
                move |bounds, _, cx| state.update(cx, |state, _| state.bounds = bounds)
            })
            .when(!window.is_inspector_picking(cx), |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .size_full()
                        .when(self.options.scrollbar_visible.bottom, |this| {
                            this.child(self.render_horizontal_scrollbar(window, cx))
                        })
                        .when(
                            self.options.scrollbar_visible.right && rows_count > 0,
                            |this| this.children(self.render_vertical_scrollbar(window, cx)),
                        ),
                )
            })
    }
}
