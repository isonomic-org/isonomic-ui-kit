use super::*;

impl TableVisibleRange {
    /// Returns the visible range of the columns.
    pub fn cols(&self) -> &Range<usize> {
        &self.cols
    }
}

impl<D> TableState<D>
where
    D: TableDelegate,
{
    /// Returns a reference to the delegate.
    pub fn delegate(&self) -> &D {
        &self.delegate
    }

    /// Returns a mutable reference to the delegate.
    pub fn delegate_mut(&mut self) -> &mut D {
        &mut self.delegate
    }

    /// Set to enable/disable column movable, default to true.
    pub fn col_movable(mut self, col_movable: bool) -> Self {
        self.col_movable = col_movable;
        self
    }

    /// Set to enable/disable column resizable, default to true.
    pub fn col_resizable(mut self, col_resizable: bool) -> Self {
        self.col_resizable = col_resizable;
        self
    }

    /// Set to enable/disable column sortable, default true
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    /// When we update columns or rows, we need to refresh the table.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let old_col_count = self.col_groups.len();
        self.prepare_col_groups(cx);

        // A pointer drag that started before the refresh may point at a
        // column that is gone: when the columns changed in number, drop the
        // pending gap of a header drag, and stop a resize whose column no
        // longer exists. A refresh that keeps the columns keeps the gap, so
        // the drop still moves the column.
        let col_count = self.col_groups.len();
        if col_count != old_col_count {
            self.col_drag_gap = None;
        }
        if self.resizing_col.is_some_and(|col_ix| col_ix >= col_count) {
            self.resizing_col = None;
            self.resize_origin = None;
        }
        if self.fitted_col.is_some_and(|col_ix| col_ix >= col_count) {
            self.fitted_col = None;
        }
    }

    /// Dump the header row of the table.
    ///
    /// Batched exporters can read the headers once with this, then stream the
    /// rows with [`Self::dump_range`].
    pub fn headers(&self, cx: &App) -> Vec<String> {
        let columns_count = self.delegate.columns_count(cx);
        let mut headers = Vec::with_capacity(columns_count);
        for col_ix in 0..columns_count {
            let column = self.delegate.column(col_ix, cx);
            headers.push(column.name.to_string());
        }

        headers
    }

    /// Dump table data.
    ///
    /// Returns a tuple of (headers, rows) where each row is a vector of cell values.
    ///
    /// This materializes the complete table in memory. For large tables, prefer
    /// [`Self::dump_range`] and process rows in batches.
    pub fn dump(&self, cx: &App) -> (Vec<String>, Vec<Vec<String>>) {
        self.dump_range(0..self.delegate.rows_count(cx), cx)
    }

    pub(super) fn prepare_col_groups(&mut self, cx: &mut Context<Self>) {
        self.col_groups = (0..self.delegate.columns_count(cx))
            .map(|col_ix| {
                let column = self.delegate().column(col_ix, cx);
                ColGroup {
                    width: column.width,
                    bounds: Bounds::default(),
                    column,
                }
            })
            .collect();

        self.update_header_layout(cx);
    }

    pub(super) fn fixed_cols_count(&self, side: ColumnFixed) -> usize {
        if !self.col_fixed {
            return 0;
        }

        self.col_groups
            .iter()
            .filter(|col| col.column.fixed == Some(side))
            .count()
    }

    /// The fixed side of the column at `col_ix`, `None` for a scrollable column.
    pub(super) fn col_fixed_side(&self, col_ix: usize) -> Option<ColumnFixed> {
        let scrollable_cols = self.scrollable_cols();
        if col_ix < scrollable_cols.start {
            Some(ColumnFixed::Left)
        } else if col_ix >= scrollable_cols.end {
            Some(ColumnFixed::Right)
        } else {
            None
        }
    }

    pub(super) fn page_item_count(&self) -> usize {
        let row_height = self.options.size.table_row_height();
        let body_height = (self.bounds.size.height - self.header_band_height()).max(px(0.));
        let count = (body_height / row_height).floor() as usize;
        count.max(1)
    }

    /// `col_ix` brought into the table: an index past the last column counts
    /// as the last column. `None` for a table without columns.
    pub(super) fn clamp_col(&self, col_ix: usize) -> Option<usize> {
        let last_col = self.col_groups.len().checked_sub(1)?;
        Some(col_ix.min(last_col))
    }

    /// The column an Up, Down or Page key keeps a selected cell in: its own,
    /// brought into the table, or the nearest one that can be selected when
    /// its own cannot. `None` when no column can be selected.
    pub(super) fn cell_col(&self, col_ix: usize) -> Option<usize> {
        let col_ix = self.clamp_col(col_ix)?;
        if self.is_col_selectable_at(col_ix) {
            return Some(col_ix);
        }
        (0..col_ix)
            .rev()
            .find(|&ix| self.is_col_selectable_at(ix))
            .or_else(|| {
                (col_ix + 1..self.col_groups.len()).find(|&ix| self.is_col_selectable_at(ix))
            })
    }

    /// Fits column `col_ix` to its content, as a double-click on its resize
    /// handle does.
    ///
    /// The width is [`TableDelegate::fit_column`] plus the cell padding,
    /// clamped to the column's `min_width` and `max_width`, and
    /// [`TableEvent::ColumnWidthsChanged`] is emitted when it changed. Returns
    /// whether the delegate gave a width: `false` when the column cannot be
    /// resized or the delegate answered `None`.
    pub fn fit_col(&mut self, col_ix: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.is_col_resizable(col_ix) {
            return false;
        }
        let Some(content) = self.delegate.fit_column(col_ix, window, cx) else {
            return false;
        };
        let padding = self
            .col_groups
            .get(col_ix)
            .and_then(|group| group.column.paddings)
            .unwrap_or_else(|| self.options.size.table_cell_padding());
        // Layout rounds a width to the nearest device pixel, and text even a
        // fraction of a pixel wider than its cell is truncated, so round every
        // part up to a whole device pixel.
        let scale_factor = window.scale_factor();
        let device_pixels = |length: Pixels| (f32::from(length) * scale_factor).ceil();
        let mut content_pixels = device_pixels(content);
        // Dividing back can land one ulp below the content at a fractional
        // scale, and the text is cut for that ulp too.
        if px(content_pixels / scale_factor) < content {
            content_pixels += 1.;
        }
        let width = content_pixels + device_pixels(padding.left) + device_pixels(padding.right);
        if self.resize_cols(col_ix, px(width / scale_factor), window, cx) {
            let new_widths = self.col_groups.iter().map(|g| g.width).collect();
            cx.emit(TableEvent::ColumnWidthsChanged(new_widths));
        }
        true
    }

    pub(super) fn perform_sort(
        &mut self,
        col_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.sortable {
            return;
        }

        let Some(sort) = self.col_groups.get(col_ix).and_then(|g| g.column.sort) else {
            return;
        };
        let sort = match sort {
            ColumnSort::Ascending => ColumnSort::Default,
            ColumnSort::Descending => ColumnSort::Ascending,
            ColumnSort::Default => ColumnSort::Descending,
        };

        for (ix, col_group) in self.col_groups.iter_mut().enumerate() {
            if ix == col_ix {
                col_group.column.sort = Some(sort);
            } else {
                if col_group.column.sort.is_some() {
                    col_group.column.sort = Some(ColumnSort::Default);
                }
            }
        }

        self.delegate_mut().perform_sort(col_ix, sort, window, cx);

        cx.notify();
    }

    /// Dispatch delegate's `load_more` method when the visible range is near the end.
    pub(super) fn load_more_if_need(
        &mut self,
        rows_count: usize,
        visible_end: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let threshold = self.delegate.load_more_threshold();
        // Securely handle subtract logic to prevent attempt to subtract with overflow
        if visible_end >= rows_count.saturating_sub(threshold) {
            if !self.delegate.has_more(cx) {
                return;
            }

            self._load_more_task = cx.spawn_in(window, async move |view, window| {
                _ = view.update_in(window, |view, window, cx| {
                    view.delegate.load_more(window, cx);
                });
            });
        }
    }

    /// Expose a body cell to assistive technology: its role, its column and
    /// the delegate's [`cell_label`](TableDelegate::cell_label).
    ///
    /// In cell selection mode the cell is a `GridCell` that reports whether it
    /// is selected; otherwise it is a plain `Cell`.
    pub(super) fn a11y_cell<E>(
        &mut self,
        cell: E,
        row_ix: usize,
        col_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> E
    where
        E: gpui::StatefulInteractiveElement + FluentBuilder + ParentElement,
    {
        let cell = if self.cell_selectable {
            let is_selected = self.selected_cell() == Some((row_ix, col_ix));
            cell.role(gpui::Role::GridCell)
                .aria_selected(is_selected)
                // While the table has focus, the selected cell is the
                // focused node for assistive technology.
                .when(
                    is_selected && self.focus_handle.is_focused(window),
                    |this| this.aria_active_descendant(),
                )
        } else {
            cell.role(gpui::Role::Cell)
        };
        let mut content = self.measure_render_td(row_ix, col_ix, window, cx);
        // Labels are only read through the accessibility tree, so skip
        // building them when no assistive technology is connected (tests
        // read them through test support).
        let label = if window.is_a11y_active() || cfg!(feature = "test-support") {
            self.delegate
                .cell_label(row_ix, col_ix, cx)
                .or_else(|| isonomic_ui_base::plain_text(&mut content))
        } else {
            None
        };
        cell.aria_column_index(col_ix)
            .when_some(label, |this, label| this.aria_label(label))
            .child(content)
    }
}
