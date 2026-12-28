use super::*;

impl<D> TableState<D>
where
    D: TableDelegate,
{
    pub(super) fn render_cell(
        &self,
        _row_ix: Option<usize>,
        col_ix: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(col_group) = self.col_groups.get(col_ix) else {
            return div();
        };
        let is_rtl = isonomic_ui_base::LayoutDirection::global(cx).is_rtl();

        let col_width = col_group.width;
        let col_padding = col_group.column.paddings;

        div()
            .w(col_width)
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .table_cell_size(self.options.size)
            // Text alignment is inherited, so this aligns the header name and
            // the delegate's cell text without changing how cells lay out.
            // `Left`/`Right` read as start/end, so they swap right to left.
            .map(|this| match (col_group.column.align, is_rtl) {
                (TextAlign::Center, _) => this.text_center(),
                (TextAlign::Right, false) | (TextAlign::Left, true) => this.text_right(),
                (TextAlign::Right, true) => this.text_left(),
                _ => this,
            })
            .map(|this| match col_padding {
                Some(padding) => this
                    .pl(padding.left)
                    .pr(padding.right)
                    .pt(padding.top)
                    .pb(padding.bottom),
                None => this,
            })
    }

    /// Show Column selection style, when the column is selected and the selection state is Column.
    /// Note: When a cell is selected, column selection style is not shown.
    pub(super) fn render_col_wrap(
        &self,
        _row_ix: Option<usize>,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let el = h_flex().h_full();
        let selectable = self.col_selectable
            && self
                .col_groups
                .get(col_ix)
                .map(|col_group| col_group.column.selectable)
                .unwrap_or(false);

        // `selected_col()` is `None` outside column mode, so a selected cell
        // never leaves its column highlighted.
        if selectable && self.selected_col() == Some(col_ix) {
            el.bg(cx.theme().tokens.table_active)
        } else {
            el
        }
    }

    /// The other half of that band, for the boundary on the *left* of column
    /// `ix` — the one owned by column `ix - 1`.
    ///
    /// It is positioned absolutely so that reaching back over the boundary
    /// costs the header row no width, and it paints after this column's own
    /// cell so that it, and not a column reorder, receives the drag.
    pub(super) fn render_leading_resize_handle(
        &self,
        ix: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // The first right-fixed column stays put while the column before it
        // resizes, so its edge would not follow the pointer; that column's
        // own handle remains.
        let is_fixed_right = |ix: usize| {
            self.col_fixed
                && self.col_groups.get(ix).and_then(|col| col.column.fixed)
                    == Some(ColumnFixed::Right)
        };
        let Some(prev) = ix.checked_sub(1).filter(|prev| {
            self.is_col_resizable(*prev) && (!is_fixed_right(ix) || is_fixed_right(*prev))
        }) else {
            return div().into_any_element();
        };

        self.resize_handle_band(prev, ("resizable-handle-leading", ix).into(), cx)
            .absolute()
            .top_0()
            .left_0()
            .h_full()
            .w(HANDLE_PADDING)
            .into_any_element()
    }

    /// The half of column `ix`'s resize handle that lies inside column `ix`,
    /// along with the hairline that marks the boundary.
    ///
    /// It is [`HANDLE_PADDING`] wide, like the half on the far side, so the
    /// grab area is symmetric about the boundary. The negative margin keeps
    /// the band's net contribution to the header row zero, and `justify_end`
    /// pins the hairline to the column edge.
    pub(super) fn render_resize_handle(
        &self,
        ix: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if !self.is_col_resizable(ix) {
            return div().into_any_element();
        }

        let group_id = SharedString::from(format!("resizable-handle:{}", ix));

        self.resize_handle_band(ix, ("resizable-handle", ix).into(), cx)
            .group(group_id.clone())
            .h_full()
            .w(HANDLE_PADDING)
            .ml(-HANDLE_PADDING)
            .justify_end()
            .items_center()
            .child(
                div()
                    .h_full()
                    .justify_center()
                    .bg(cx.theme().table_row_border)
                    .group_hover(&group_id, |this| this.bg(cx.theme().border).h_full())
                    .w(px(1.)),
            )
            .into_any_element()
    }

    /// The border on the inner edge of the fixed columns pinned to `side`,
    /// unless turned off with [`DataTable::fixed_cols_border`].
    pub(super) fn render_fixed_cols_border(&self, side: ColumnFixed, cx: &App) -> Option<Div> {
        self.options.fixed_cols_border.then(|| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w_0()
                .flex_shrink_0()
                .border_color(cx.theme().border)
                .map(|this| match side {
                    ColumnFixed::Left => this.right_0().border_r_1(),
                    ColumnFixed::Right => this.left_0().border_l_1(),
                })
        })
    }

    /// Render the row header cell (when cell_selectable is enabled)
    pub(super) fn render_row_header_cell(
        &self,
        row_ix: usize,
        is_head: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        // A 40px select column: each row's box is checked while the row is
        // selected; the head keeps the column's place.
        let checked = !is_head && self.selected_row == Some(row_ix);
        let selectable = !is_head && self.row_selectable;
        div()
            .id(("row-header", row_ix))
            .debug_selector(move || {
                format!(
                    "table-select-{}",
                    if is_head {
                        "head".into()
                    } else {
                        row_ix.to_string()
                    }
                )
            })
            .w(px(40.))
            .h_full()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .when(selectable, |this| {
                this.child(
                    Checkbox::new(("row-select", row_ix))
                        .xsmall()
                        .checked(checked)
                        .tab_stop(false)
                        .accessibility_label(SharedString::from(format!("Row {}", row_ix + 1)))
                        .on_click(cx.listener(move |table, _: &bool, _, cx| {
                            table.set_selected_row(row_ix, cx);
                        })),
                )
                .pressable(true)
                .hover(|this| this.bg(crate::look::ink::wash(cx)))
                .on_click(cx.listener(
                    move |table, e: &ClickEvent, _window, cx| {
                        cx.stop_propagation();
                        if table.selects_row_on_click(e, cx) {
                            table.set_selected_row(row_ix, cx);
                        }
                    },
                ))
            })
    }

    pub(super) fn render_sort_icon(
        &self,
        col_ix: usize,
        col_group: &ColGroup,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        if !self.sortable {
            return None;
        }

        let Some(sort) = col_group.column.sort else {
            return None;
        };

        let (icon, is_on) = match sort {
            ColumnSort::Ascending => (IconName::SortAscending, true),
            ColumnSort::Descending => (IconName::SortDescending, true),
            ColumnSort::Default => (IconName::ChevronsUpDown, false),
        };

        Some(
            div()
                .id(("icon-sort", col_ix))
                .test_support()
                .role(gpui::Role::Button)
                .aria_label(t!("Table.SortBy", column = col_group.column.name).to_string())
                .p(px(2.))
                .rounded(cx.theme().radius / 2.)
                .map(|this| match is_on {
                    true => this,
                    false => this.opacity(0.5),
                })
                .hover(|this| this.bg(cx.theme().tokens.secondary).opacity(7.))
                .active(|this| this.bg(cx.theme().tokens.secondary_active).opacity(1.))
                .pressable(true)
                .on_click(
                    cx.listener(move |table, _, window, cx| table.perform_sort(col_ix, window, cx)),
                )
                .child(
                    Icon::new(icon)
                        .size_3()
                        .text_color(cx.theme().secondary_foreground),
                ),
        )
    }

    /// Render the column header.
    /// The children must be one by one items.
    /// Because the horizontal scroll handle will use the child_item_bounds to
    /// calculate the item position for itself's `scroll_to_item` method.
    pub(super) fn render_th(
        &mut self,
        col_ix: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let entity_id = cx.entity_id();
        // An index past the columns draws an empty header cell.
        let Some(col_group) = self.col_groups.get(col_ix) else {
            return div();
        };

        let movable = self.col_movable && col_group.column.movable;
        let selectable = self.col_selectable && col_group.column.selectable;
        let paddings = col_group.column.paddings;
        let name = col_group.column.name.clone();

        h_flex()
            .h_full()
            .child(
                self.render_cell(None, col_ix, window, cx)
                    // Column names are small medium labels.
                    .text_label_small()
                    // A header given its own height may be shorter than a
                    // row, with no room for a row's padding above and below
                    // the name, so the name centres in it instead. A column's
                    // own paddings still apply.
                    .when(
                        self.options.header_row_height.is_some() && paddings.is_none(),
                        |this| this.py_0(),
                    )
                    .id(("col-header", col_ix))
                    .role(gpui::Role::ColumnHeader)
                    .aria_label(name.clone())
                    .aria_column_index(col_ix)
                    .test_support()
                    // A header that selects its column on a press shows it.
                    .when(selectable, |this| this.pressable(true))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.on_col_head_click(col_ix, window, cx);
                    }))
                    .child(
                        h_flex()
                            .size_full()
                            .justify_between()
                            .items_center()
                            .child(self.delegate.render_th(col_ix, window, cx))
                            .when_some(paddings, |this, paddings| {
                                // Leave right space for the sort icon, if this column have custom padding
                                let offset_pr =
                                    self.options.size.table_cell_padding().right - paddings.right;
                                this.pr(offset_pr.max(px(0.)))
                            })
                            .children(self.render_sort_icon(col_ix, &col_group, window, cx)),
                    )
                    .when(movable, |this| {
                        this.on_drag(
                            DragColumn {
                                entity_id,
                                col_ix,
                                name,
                                width: col_group.width,
                            },
                            |drag, _, _, cx| {
                                cx.stop_propagation();
                                cx.new(|_| drag.clone())
                            },
                        )
                    })
                    .map(|this| {
                        // Draw the insertion indicator on the left edge of the gap
                        // column, or on the right edge of the last column for the
                        // trailing gap. Use an absolutely positioned overlay instead
                        // of a border, to avoid shifting the cell content.
                        let last_gap = col_ix + 1 == self.col_groups.len();
                        match self.col_drag_gap {
                            Some(gap)
                                if cx.has_active_drag()
                                    && (gap == col_ix || (last_gap && gap == col_ix + 1)) =>
                            {
                                let right_side = gap == col_ix + 1;
                                this.relative().child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .bottom_0()
                                        .w(px(2.))
                                        .map(|d| if right_side { d.right_0() } else { d.left_0() })
                                        .bg(cx.theme().drag_border),
                                )
                            }
                            _ => this,
                        }
                    }),
            )
            // resize handle cell right side
            .child(self.render_resize_handle(col_ix, window, cx))
            // resize handle cell left side
            .child(self.render_leading_resize_handle(col_ix, window, cx))
            // to save the bounds of this col.
            .on_prepaint({
                let view = cx.entity();
                move |bounds, _, cx| view.update(cx, |r, _| r.col_groups[col_ix].bounds = bounds)
            })
    }
}
