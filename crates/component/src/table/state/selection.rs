use super::*;

impl<D> TableState<D>
where
    D: TableDelegate,
{
    /// Set to loop selection, default to true.
    pub fn loop_selection(mut self, loop_selection: bool) -> Self {
        self.loop_selection = loop_selection;
        self
    }

    /// Set to enable/disable row selectable, default true
    pub fn row_selectable(mut self, row_selectable: bool) -> Self {
        self.row_selectable = row_selectable;
        self
    }

    /// Set to enable/disable column selectable, default true
    pub fn col_selectable(mut self, col_selectable: bool) -> Self {
        self.col_selectable = col_selectable;
        self
    }

    /// Set to enable/disable cell selection, default is false.
    ///
    /// When enabled:
    /// - Individual cells become selectable by clicking
    /// - A row header column appears on the left side (can be hidden via [`Self::row_header`])
    /// - Keyboard navigation operates at the cell level
    /// - Cell-specific events (SelectCell, DoubleClickedCell, RightClickedCell) are emitted
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let table_state = cx.new(|cx| {
    ///     TableState::new(delegate, window, cx)
    ///         .cell_selectable(true)  // Enable cell selection
    ///         .row_selectable(true)   // Also allow row selection via row header
    /// });
    /// ```
    pub fn cell_selectable(mut self, cell_selectable: bool) -> Self {
        self.cell_selectable = cell_selectable;
        self
    }

    /// Scroll to the row at the given index.
    pub fn scroll_to_row(&mut self, row_ix: usize, cx: &mut Context<Self>) {
        self.vertical_scroll_handle
            .scroll_to_item(row_ix, ScrollStrategy::Top);
        cx.notify();
    }

    /// Scroll to the column at the given index.
    ///
    /// Fixed columns, left or right, are always in view, so scrolling to one
    /// keeps the horizontal offset.
    pub fn scroll_to_col(&mut self, col_ix: usize, cx: &mut Context<Self>) {
        let scrollable_cols = self.scrollable_cols();
        // Fixed columns, on either side, are always in view.
        if col_ix < scrollable_cols.start || col_ix >= scrollable_cols.end {
            return;
        }
        let col_ix = col_ix.saturating_sub(scrollable_cols.start);

        // Resolve the offset here instead of deferring it to the virtual list.
        //
        // The header and the rows share `horizontal_scroll_handle`, but only
        // the rows are a `VirtualList`, and a deferred `scroll_to_item` is
        // applied during that list's prepaint — which runs *after* the header
        // has already been rendered and prepainted with the old offset. The
        // header would therefore stay one frame behind the rows.
        match self.horizontal_offset_for_col(col_ix) {
            Some(offset_x) => {
                let mut offset = self.horizontal_scroll_handle.offset();
                offset.x = offset_x;
                self.horizontal_scroll_handle.set_offset(offset);
            }
            // Before the first layout the viewport size is unknown, let the
            // virtual list resolve the offset once it has been laid out.
            None => self
                .horizontal_scroll_handle
                .scroll_to_item(col_ix, ScrollStrategy::Top),
        }

        cx.notify();
    }

    /// Returns the current selection as one value.
    ///
    /// A selected cell reports as [`TableSelection::Cell`] only; use
    /// `selected_cell().map(|(row_ix, _)| row_ix)` when the cell's row is wanted.
    pub fn selection(&self) -> TableSelection {
        if let Some(row_ix) = self.selected_row() {
            TableSelection::Row(row_ix)
        } else if let Some(col_ix) = self.selected_col() {
            TableSelection::Column(col_ix)
        } else if let Some((row_ix, col_ix)) = self.selected_cell() {
            TableSelection::Cell(row_ix, col_ix)
        } else {
            TableSelection::None
        }
    }

    /// Returns the selected row index.
    ///
    /// `Some` only when a row itself is selected; a selected cell does not
    /// count, see [`TableState::selection`].
    pub fn selected_row(&self) -> Option<usize> {
        self.selected_row.filter(|_| self.selection_mode.is_row())
    }

    /// Sets the selected row to the given index.
    pub fn set_selected_row(&mut self, row_ix: usize, cx: &mut Context<Self>) {
        let is_down = match self.selected_row {
            Some(selected_row) => row_ix > selected_row,
            None => true,
        };

        self.selection_mode = SelectionMode::Row;
        self.right_clicked_row = None;
        self.selected_row = Some(row_ix);
        if let Some(row_ix) = self.selected_row {
            self.vertical_scroll_handle.scroll_to_item(
                row_ix,
                if is_down {
                    ScrollStrategy::Bottom
                } else {
                    ScrollStrategy::Top
                },
            );
        }
        cx.emit(TableEvent::SelectRow(row_ix));
        cx.emit(TableEvent::RightClickedRow(None));
        cx.notify();
    }

    /// Returns the selected column index.
    ///
    /// `Some` only when a column itself is selected; a selected cell does not
    /// count, see [`TableState::selection`].
    pub fn selected_col(&self) -> Option<usize> {
        self.selected_col
            .filter(|_| self.selection_mode.is_column())
    }

    /// Sets the selected col to the given index.
    pub fn set_selected_col(&mut self, col_ix: usize, cx: &mut Context<Self>) {
        self.selection_mode = SelectionMode::Column;
        self.selected_col = Some(col_ix);
        if let Some(col_ix) = self.selected_col {
            self.scroll_to_col(col_ix, cx);
        }
        cx.emit(TableEvent::SelectColumn(col_ix));
        cx.notify();
    }

    /// Returns the selected cell as `(row_ix, col_ix)`.
    ///
    /// `Some` only when a cell is selected; see [`TableState::selection`].
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// if let Some((row_ix, col_ix)) = table_state.read(cx).selected_cell() {
    ///     println!("Selected cell: ({}, {})", row_ix, col_ix);
    /// }
    /// ```
    pub fn selected_cell(&self) -> Option<(usize, usize)> {
        self.selected_cell.filter(|_| self.selection_mode.is_cell())
    }

    /// Sets the selected cell to the given row and column indices.
    ///
    /// This method:
    /// - Switches the table to cell selection mode
    /// - Scrolls to make the cell visible (centered vertically)
    /// - Emits a [`TableEvent::SelectCell`] event
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// // Select the cell at row 5, column 3
    /// table_state.update(cx, |state, cx| {
    ///     state.set_selected_cell(5, 3, cx);
    /// });
    /// ```
    pub fn set_selected_cell(&mut self, row_ix: usize, col_ix: usize, cx: &mut Context<Self>) {
        self.selection_mode = SelectionMode::Cell;
        self.selected_cell = Some((row_ix, col_ix));
        self.right_clicked_cell = None;

        // Scroll to the cell
        self.vertical_scroll_handle
            .scroll_to_item(row_ix, ScrollStrategy::Center);
        self.scroll_to_col(col_ix, cx);

        cx.emit(TableEvent::SelectCell(row_ix, col_ix));
        cx.notify();
    }

    /// Sets the selection as one value; [`TableSelection::None`] clears it.
    ///
    /// Scrolls and emits exactly as the matching `set_selected_*` or
    /// [`TableState::clear_selection`] call would.
    pub fn set_selection(&mut self, selection: TableSelection, cx: &mut Context<Self>) {
        match selection {
            TableSelection::None => self.clear_selection(cx),
            TableSelection::Row(row_ix) => self.set_selected_row(row_ix, cx),
            TableSelection::Column(col_ix) => self.set_selected_col(col_ix, cx),
            TableSelection::Cell(row_ix, col_ix) => self.set_selected_cell(row_ix, col_ix, cx),
        }
    }

    /// Clear the selection of the table.
    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        self.selection_mode = SelectionMode::Row;
        self.selected_row = None;
        self.selected_col = None;
        self.selected_cell = None;
        cx.emit(TableEvent::ClearSelection);
        cx.notify();
    }

    /// The columns between the left and right fixed columns, which scroll
    /// horizontally.
    ///
    /// Left-fixed columns are the leading ones and right-fixed columns the
    /// trailing ones, so this is everything in between.
    pub(super) fn scrollable_cols(&self) -> Range<usize> {
        let total = self.col_groups.len();
        let left = self.fixed_cols_count(ColumnFixed::Left).min(total);
        let right = self.fixed_cols_count(ColumnFixed::Right).min(total - left);
        left..total - right
    }

    pub(super) fn has_selection(&self) -> bool {
        self.selection() != TableSelection::None
    }

    /// Left and Right: move the selected cell along its row, or the selected
    /// column, to the next column that can be selected.
    pub(super) fn step_col_selection(&mut self, forward: bool, cx: &mut Context<Self>) {
        // Cell selection mode: move within the same row
        if self.selection_mode.is_cell() {
            let rows_count = self.delegate.rows_count(cx);
            if rows_count == 0 {
                return;
            }
            match self.selected_cell {
                Some((row_ix, col_ix)) => {
                    if let Some(new_col) = self.step_selectable_col(col_ix, forward) {
                        self.set_selected_cell(row_ix.min(rows_count - 1), new_col, cx);
                    }
                }
                None => self.select_first_cell(0, cx),
            }
            return;
        }

        // Column selection mode
        if !self.col_selectable {
            return;
        }
        let from = self.selected_col.unwrap_or(0);
        let col_ix = self.step_selectable_col(from, forward).or_else(|| {
            // With nothing selected yet, a key that finds no column past
            // the first starts on the first one that can be selected.
            self.selected_col
                .is_none()
                .then(|| self.first_selectable_col())
                .flatten()
        });
        if let Some(col_ix) = col_ix {
            self.set_selected_col(col_ix, cx);
        }
    }

    /// Whether the column at `col_ix` exists and it and its cells can be
    /// selected ([`Column::selectable`]).
    pub(super) fn is_col_selectable_at(&self, col_ix: usize) -> bool {
        self.col_groups
            .get(col_ix)
            .is_some_and(|col_group| col_group.column.selectable)
    }

    pub(super) fn first_selectable_col(&self) -> Option<usize> {
        (0..self.col_groups.len()).find(|&col_ix| self.is_col_selectable_at(col_ix))
    }

    pub(super) fn last_selectable_col(&self) -> Option<usize> {
        (0..self.col_groups.len())
            .rev()
            .find(|&col_ix| self.is_col_selectable_at(col_ix))
    }

    /// The column a Left (`forward == false`) or Right key moves to from
    /// `from`: the nearest one that can be selected, wrapping round with
    /// `loop_selection`. When there is none, `from` itself if it can be
    /// selected, otherwise `None`. A `from` past the last column counts as
    /// the last column.
    pub(super) fn step_selectable_col(&self, from: usize, forward: bool) -> Option<usize> {
        let from = self.clamp_col(from)?;
        let count = self.col_groups.len();
        let mut col_ix = from;
        for _ in 1..count {
            col_ix = if forward {
                if col_ix + 1 < count {
                    col_ix + 1
                } else if self.loop_selection {
                    0
                } else {
                    break;
                }
            } else if col_ix > 0 {
                col_ix - 1
            } else if self.loop_selection {
                count - 1
            } else {
                break;
            };
            if self.is_col_selectable_at(col_ix) {
                return Some(col_ix);
            }
        }
        self.is_col_selectable_at(from).then_some(from)
    }

    /// Select the first cell of row `row_ix` that can be selected, if any.
    pub(super) fn select_first_cell(&mut self, row_ix: usize, cx: &mut Context<Self>) {
        if let Some(col_ix) = self.first_selectable_col() {
            self.set_selected_cell(row_ix, col_ix, cx);
        }
    }

    /// Scroll table when mouse position is near the edge of the table bounds.
    pub(super) fn scroll_table_by_col_resizing(
        &mut self,
        mouse_position: Point<Pixels>,
        col_group: &ColGroup,
    ) {
        // Do nothing if pos out of the table bounds right for avoid scroll to the right.
        if mouse_position.x > self.bounds.right() {
            return;
        }

        let mut offset = self.horizontal_scroll_handle.offset();
        let col_bounds = col_group.bounds;

        if mouse_position.x < self.bounds.left()
            && col_bounds.right() < self.bounds.left() + px(20.)
        {
            offset.x += px(1.);
        } else if mouse_position.x > self.bounds.right()
            && col_bounds.right() > self.bounds.right() - px(20.)
        {
            offset.x -= px(1.);
        }

        self.horizontal_scroll_handle.set_offset(offset);
    }

    pub(super) fn move_column(
        &mut self,
        col_ix: usize,
        to_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Both indexes must name a column: a drag can outlive a refresh that
        // removed columns.
        let col_count = self.col_groups.len();
        if col_ix == to_ix || col_ix >= col_count || to_ix >= col_count {
            return;
        }

        self.delegate.move_column(col_ix, to_ix, window, cx);
        let col_group = self.col_groups.remove(col_ix);
        self.col_groups.insert(to_ix, col_group);
        // Group header cells are as wide as the columns now under them.
        self.update_header_layout(cx);

        cx.emit(TableEvent::MoveColumn(col_ix, to_ix));
        cx.notify();
    }
}
