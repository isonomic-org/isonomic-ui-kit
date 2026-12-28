use super::*;

impl<D> TableState<D>
where
    D: TableDelegate,
{
    /// Set whether a row click with the secondary modifier or Shift held
    /// selects the row, default is `true`.
    pub fn select_on_modifier_click(mut self, select_on_modifier_click: bool) -> Self {
        self.select_on_modifier_click = select_on_modifier_click;
        self
    }

    /// Returns the row that has been right clicked.
    pub fn right_clicked_row(&self) -> Option<usize> {
        self.right_clicked_row
    }

    /// Returns the cell that has been right clicked, as `(row_ix, col_ix)`.
    pub fn right_clicked_cell(&self) -> Option<(usize, usize)> {
        self.right_clicked_cell
    }

    /// Set or clear the right-clicked row state.
    ///
    /// Pass `None` to clear — useful when opening a header context menu
    /// to prevent the row context menu from appearing simultaneously.
    pub fn set_right_clicked_row(&mut self, row: Option<usize>, cx: &mut Context<Self>) {
        self.right_clicked_row = row;
        cx.notify();
    }

    pub(super) fn on_row_right_click(
        &mut self,
        _: &MouseDownEvent,
        row_ix: Option<usize>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.right_clicked_row = row_ix;
        self.right_clicked_cell = None;
        cx.emit(TableEvent::RightClickedRow(row_ix));
    }

    pub(super) fn on_cell_right_click(
        &mut self,
        _: &MouseDownEvent,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.cell_selectable {
            return;
        }

        cx.stop_propagation();
        self.right_clicked_cell = Some((row_ix, col_ix));
        self.right_clicked_row = None;
        cx.emit(TableEvent::RightClickedCell(row_ix, col_ix));
    }

    pub(super) fn on_row_left_click(
        &mut self,
        e: &ClickEvent,
        row_ix: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.row_selectable {
            return;
        }

        cx.stop_propagation();
        if self.selects_row_on_click(e, cx) {
            self.set_selected_row(row_ix, cx);
        }

        if e.click_count() == 2 {
            cx.emit(TableEvent::DoubleClickedRow(row_ix));
        }
    }

    /// Whether a click on a row selects it, see `select_on_modifier_click`.
    pub(super) fn selects_row_on_click(&self, e: &ClickEvent, cx: &App) -> bool {
        let modifiers = e.modifiers();
        self.select_on_modifier_click || !(modifiers.secondary(cx) || modifiers.shift)
    }

    pub(super) fn on_col_head_click(
        &mut self,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.col_selectable {
            return;
        }

        let Some(col_group) = self.col_groups.get(col_ix) else {
            return;
        };

        if !col_group.column.selectable {
            return;
        }

        self.set_selected_col(col_ix, cx)
    }

    pub(super) fn on_cell_click(
        &mut self,
        e: &ClickEvent,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.cell_selectable {
            return;
        }

        cx.stop_propagation();

        let is_double_click = e.click_count() == 2;

        // When the row header column is hidden, a single click on the
        // already-selected cell escalates the selection to the entire row —
        // giving users a way to pick rows without the dedicated header column.
        // Double-clicks are passed through to `DoubleClickedCell` and never
        // trigger the escalation.
        let is_reselect = self.selected_cell() == Some((row_ix, col_ix));
        let should_escalate_to_row = !self.row_header
            && self.row_selectable
            && is_reselect
            && !is_double_click
            && self.selects_row_on_click(e, cx);
        if should_escalate_to_row {
            self.set_selected_row(row_ix, cx);
            return;
        }

        self.set_selected_cell(row_ix, col_ix, cx);

        if is_double_click {
            cx.emit(TableEvent::DoubleClickedCell(row_ix, col_ix));
        }
    }

    pub(in super::super) fn action_cancel(
        &mut self,
        _: &Cancel,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.has_selection() {
            self.clear_selection(cx);
            return;
        }
        cx.propagate();
    }

    pub(in super::super) fn action_select_prev(
        &mut self,
        _: &SelectUp,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows_count = self.delegate.rows_count(cx);
        if rows_count < 1 {
            return;
        }
        let last_row = rows_count - 1;

        // Cell selection mode: move up within the same column
        if self.selection_mode.is_cell() {
            match self.selected_cell {
                Some((row_ix, col_ix)) => {
                    let Some(col_ix) = self.cell_col(col_ix) else {
                        return;
                    };
                    let row_ix = row_ix.min(last_row);
                    let new_row = if row_ix > 0 {
                        row_ix - 1
                    } else if self.loop_selection {
                        last_row
                    } else {
                        row_ix
                    };
                    self.set_selected_cell(new_row, col_ix, cx);
                }
                None => self.select_first_cell(0, cx),
            }
            return;
        }

        // Row selection mode
        if !self.row_selectable {
            return;
        }
        let mut selected_row = self.selected_row.unwrap_or(0).min(last_row);
        if selected_row > 0 {
            selected_row -= 1;
        } else if self.loop_selection {
            selected_row = last_row;
        }

        self.set_selected_row(selected_row, cx);
    }

    pub(in super::super) fn action_select_next(
        &mut self,
        _: &SelectDown,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows_count = self.delegate.rows_count(cx);
        if rows_count < 1 {
            return;
        }
        let last_row = rows_count - 1;

        // Cell selection mode: move down within the same column
        if self.selection_mode.is_cell() {
            match self.selected_cell {
                Some((row_ix, col_ix)) => {
                    let Some(col_ix) = self.cell_col(col_ix) else {
                        return;
                    };
                    let row_ix = row_ix.min(last_row);
                    let new_row = if row_ix < last_row {
                        row_ix + 1
                    } else if self.loop_selection {
                        0
                    } else {
                        row_ix
                    };
                    self.set_selected_cell(new_row, col_ix, cx);
                }
                None => self.select_first_cell(0, cx),
            }
            return;
        }

        // Row selection mode
        if !self.row_selectable {
            return;
        }
        let selected_row = match self.selected_row.map(|row_ix| row_ix.min(last_row)) {
            Some(selected_row) if selected_row < last_row => selected_row + 1,
            Some(selected_row) => {
                if self.loop_selection {
                    0
                } else {
                    selected_row
                }
            }
            None => 0,
        };

        self.set_selected_row(selected_row, cx);
    }

    pub(in super::super) fn action_select_first_column(
        &mut self,
        _: &SelectFirst,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows_count = self.delegate.rows_count(cx);

        // Cell selection mode: move to first cell in current row
        if self.selection_mode.is_cell() {
            if rows_count == 0 {
                return;
            }
            let row_ix = self
                .selected_cell
                .map_or(0, |(row_ix, _)| row_ix.min(rows_count - 1));
            self.select_first_cell(row_ix, cx);
            return;
        }

        // Row selection mode: Home goes to the first row, as in a list
        if self.selection_mode.is_row() && self.row_selectable {
            if rows_count > 0 {
                self.set_selected_row(0, cx);
            }
            return;
        }

        // Column selection mode
        if !self.col_selectable {
            return;
        }
        if let Some(col_ix) = self.first_selectable_col() {
            self.set_selected_col(col_ix, cx);
        }
    }

    pub(in super::super) fn action_select_last_column(
        &mut self,
        _: &SelectLast,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows_count = self.delegate.rows_count(cx);

        // Cell selection mode: move to last cell in current row
        if self.selection_mode.is_cell() {
            if rows_count == 0 {
                return;
            }
            let row_ix = self
                .selected_cell
                .map_or(0, |(row_ix, _)| row_ix.min(rows_count - 1));
            if let Some(col_ix) = self.last_selectable_col() {
                self.set_selected_cell(row_ix, col_ix, cx);
            }
            return;
        }

        // Row selection mode: End goes to the last row, as in a list
        if self.selection_mode.is_row() && self.row_selectable {
            if rows_count > 0 {
                self.set_selected_row(rows_count - 1, cx);
            }
            return;
        }

        // Column selection mode
        if !self.col_selectable {
            return;
        }
        if let Some(col_ix) = self.last_selectable_col() {
            self.set_selected_col(col_ix, cx);
        }
    }

    pub(in super::super) fn action_select_page_up(
        &mut self,
        _: &SelectPageUp,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows_count = self.delegate.rows_count(cx);
        if rows_count == 0 {
            return;
        }
        let last_row = rows_count - 1;
        let step = self.page_item_count();

        // Cell selection mode: move up by page within the same column
        if self.selection_mode.is_cell() {
            match self.selected_cell {
                Some((row_ix, col_ix)) => {
                    let Some(col_ix) = self.cell_col(col_ix) else {
                        return;
                    };
                    let target = row_ix.min(last_row).saturating_sub(step);
                    self.set_selected_cell(target, col_ix, cx);
                }
                None => self.select_first_cell(0, cx),
            }
            return;
        }

        // Row selection mode
        if !self.row_selectable {
            return;
        }
        let current = self.selected_row.unwrap_or(0).min(last_row);
        let target = current.saturating_sub(step);
        self.set_selected_row(target, cx);
    }

    pub(in super::super) fn action_select_page_down(
        &mut self,
        _: &SelectPageDown,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows_count = self.delegate.rows_count(cx);
        if rows_count == 0 {
            return;
        }
        let last_row = rows_count - 1;
        let step = self.page_item_count();

        // Cell selection mode: move down by page within the same column
        if self.selection_mode.is_cell() {
            match self.selected_cell {
                Some((row_ix, col_ix)) => {
                    let Some(col_ix) = self.cell_col(col_ix) else {
                        return;
                    };
                    let target = row_ix.min(last_row).saturating_add(step).min(last_row);
                    self.set_selected_cell(target, col_ix, cx);
                }
                None => self.select_first_cell(0, cx),
            }
            return;
        }

        // Row selection mode
        if !self.row_selectable {
            return;
        }
        let current = self.selected_row.unwrap_or(0).min(last_row);
        let target = current.saturating_add(step).min(last_row);
        self.set_selected_row(target, cx);
    }

    pub(in super::super) fn action_select_prev_col(
        &mut self,
        _: &SelectPrevColumn,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_col_selection(false, cx);
    }

    pub(in super::super) fn action_select_next_col(
        &mut self,
        _: &SelectNextColumn,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_col_selection(true, cx);
    }

    /// Resolve the insertion gap for a column-header drag at the window
    /// coordinate `x`, or `None` when dropping there would not move the
    /// dragged column at `drag_col_ix`.
    pub(super) fn drag_gap_at(&self, x: Pixels, drag_col_ix: usize) -> Option<usize> {
        let scrollable_cols = self.scrollable_cols();

        // A column can only be reordered within its own region: rendering
        // pins the leading and trailing columns by count, so a cross-region
        // move would change which columns are pinned without updating their
        // `fixed` flags.
        let pointer_side = if scrollable_cols.start > 0 && x < self.fixed_head_cols_bounds.right() {
            Some(ColumnFixed::Left)
        } else if scrollable_cols.end < self.col_groups.len()
            && x >= self.fixed_right_head_cols_bounds.left()
        {
            Some(ColumnFixed::Right)
        } else {
            None
        };
        if self.col_fixed_side(drag_col_ix) != pointer_side {
            return None;
        }

        // Columns scrolled beneath the fixed regions keep stale bounds, so
        // resolve `x` against the fixed columns alone when it falls in either
        // region, and against the visible scrollable columns otherwise.
        let candidates = match pointer_side {
            Some(ColumnFixed::Left) => 0..scrollable_cols.start,
            Some(ColumnFixed::Right) => scrollable_cols.end..self.col_groups.len(),
            None => self.calculate_visible_leaf_col_range(scrollable_cols).0,
        };

        // The gap sits after the last candidate column whose center is left of `x`.
        let mut gap = candidates.start;
        for ix in candidates {
            if x < self.col_groups[ix].bounds.center().x {
                break;
            }
            gap = ix + 1;
        }

        // No gap if dropping there would put the dragged column back to
        // where it already is.
        if gap == drag_col_ix || gap == drag_col_ix + 1 {
            None
        } else {
            Some(gap)
        }
    }
}
