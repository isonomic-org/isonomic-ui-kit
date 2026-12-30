// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement, Pixels,
    RenderOnce, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, TextAlign,
    Window, div, prelude::FluentBuilder as _, px, relative,
};
use isonomic_ui_base::LogicalStyledExt as _;
use isonomic_ui_base::{
    Table as BaseTable, TableBody as BaseTableBody, TableCaption as BaseTableCaption,
    TableCell as BaseTableCell, TableHead as BaseTableHead, TableHeader as BaseTableHeader,
    TableRow as BaseTableRow,
};

use crate::{
    ActiveTheme as _, AnyChildElement, ChildElement, Sizable, Size, StyledExt as _, TextRole as _,
};

const MIN_CELL_WIDTH: Pixels = px(100.);

/// A basic table component for directly rendering tabular data.
///
/// Unlike [`DataTable`], this is a simple, stateless, composable table
/// without virtual scrolling or column management.
///
/// Size set via [`Sizable`] is automatically propagated to all children.
///
/// # Example
///
/// ```rust,ignore
/// Table::new()
///     .small()
///     .child(TableHeader::new().child(
///         TableRow::new()
///             .child(TableHead::new().child("Name"))
///             .child(TableHead::new().child("Email"))
///     ))
///     .child(TableBody::new()
///         .child(TableRow::new()
///             .child(TableCell::new().child("John"))
///             .child(TableCell::new().child("john@example.com")))
///     )
///     .child(TableCaption::new().child("A list of recent invoices."))
/// ```
#[derive(IntoElement)]
pub struct Table {
    ix: usize,
    style: StyleRefinement,
    children: Vec<AnyChildElement>,
    size: Size,
    accessibility_label: Option<SharedString>,
}

impl Table {
    pub fn new() -> Self {
        Self {
            ix: 0,
            style: StyleRefinement::default(),
            children: Vec::new(),
            size: Size::default(),
            accessibility_label: None,
        }
    }

    /// Set the name a screen reader announces for the table.
    ///
    /// A [`TableCaption`] is visible descriptive content and is not used
    /// automatically as the table's accessible name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn child(mut self, child: impl ChildElement + 'static) -> Self {
        self.children.push(AnyChildElement::new(child));
        self
    }

    pub fn children<E: ChildElement + 'static>(
        mut self,
        children: impl IntoIterator<Item = E>,
    ) -> Self {
        self.children
            .extend(children.into_iter().map(AnyChildElement::new));
        self
    }
}

impl Styled for Table {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for Table {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl ChildElement for Table {
    fn with_ix(mut self, ix: usize) -> Self {
        self.ix = ix;
        self
    }
}

impl RenderOnce for Table {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        BaseTable::new(("table", self.ix))
            .when_some(self.accessibility_label, |this, label| {
                this.accessibility_label(label)
            })
            .w_full()
            .text_body()
            .overflow_hidden()
            .bg(cx.theme().tokens.table)
            .refine_style(&self.style)
            .children(
                self.children
                    .into_iter()
                    .enumerate()
                    .map(|(ix, c)| c.into_any(ix, self.size)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_an_explicit_accessibility_label() {
        let plain = Table::new();
        assert_eq!(plain.accessibility_label, None);

        let named = Table::new().accessibility_label("Recent invoices");
        assert_eq!(
            named.accessibility_label.as_deref(),
            Some("Recent invoices")
        );
    }

    #[test]
    fn stores_a_row_hover_style() {
        assert!(TableRow::new().hover_style.is_none());

        let row = TableRow::new().hover(|this| this.opacity(0.5));
        assert_eq!(row.hover_style.and_then(|style| style.opacity), Some(0.5));
    }

    #[test]
    fn header_columns_follow_spans_without_changing_element_indices() {
        let mut row = TableRow::new();
        let heads = [
            TableHead::new().child("Invoice"),
            TableHead::new().col_span(2).child("Status"),
            TableHead::new().child("Amount"),
            TableHead::new().child("Date"),
        ];
        let indices: Vec<_> = heads
            .into_iter()
            .enumerate()
            .map(|(ix, head)| {
                let head = row.position_child(head).with_ix(ix);
                (head.ix, head.column_index())
            })
            .collect();
        assert_eq!(indices, [(0, 1), (1, 2), (2, 4), (3, 5)]);
    }

    #[test]
    fn body_columns_accumulate_spans_across_single_and_batch_children() {
        let mut row = TableRow::new()
            .child(TableCell::new().col_span(3))
            .children([TableCell::new().col_span(0), TableCell::new().col_span(2)]);
        let ix = row.children.len();
        let amount = row.position_child(TableCell::new()).with_ix(ix);
        assert_eq!((amount.ix, amount.column_index()), (3, 7));
        let first = TableRow::new().position_child(TableCell::new());
        assert_eq!(first.column_index(), 1);
    }

    #[cfg(feature = "test-support")]
    #[gpui::test]
    fn rendered_invoice_cells_expose_names_and_spanned_columns(cx: &mut gpui::TestAppContext) {
        use gpui::{Context, Render, Role};
        use isonomic_ui_base::test_support::find;

        struct Invoices;

        impl Render for Invoices {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                Table::new()
                    .child(
                        TableHeader::new().child(
                            TableRow::new()
                                .child(TableHead::new().child("Invoice"))
                                .child(TableHead::new().col_span(2).child("Status"))
                                .child(TableHead::new().child("Amount"))
                                .child(TableHead::new().child("Date")),
                        ),
                    )
                    .child(TableBody::new().child(TableRow::new().children([
                        TableCell::new().child("INV001"),
                        TableCell::new().col_span(2).child("Paid"),
                        TableCell::new().child("$250.00"),
                        TableCell::new().child("2024-01-15"),
                    ])))
            }
        }

        cx.update(crate::init);
        let (_, cx) = cx.add_window_view(|_, _| Invoices);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            for (ix, column, heading, value) in [
                (1usize, 2, "Status", "Paid"),
                (2, 4, "Amount", "$250.00"),
                (3, 5, "Date", "2024-01-15"),
            ] {
                for (id, role, label) in [
                    ("table-head", Role::ColumnHeader, heading),
                    ("table-cell", Role::Cell, value),
                ] {
                    let node = find(window, &[], &(id, ix).into()).expect("rendered invoice cell");
                    assert_eq!(node.role(), Some(role));
                    assert_eq!(node.label(), Some(label));
                    assert_eq!(node.column_index(), Some(column), "{label}");
                }
            }
        });
    }

    #[test]
    fn stores_an_explicit_row_id() {
        assert_eq!(TableRow::new().id, None);
        assert_eq!(
            TableRow::new().id("alice").id,
            Some(ElementId::from("alice"))
        );
    }
}

/// The header section of a [`Table`], wrapping header rows.
#[derive(IntoElement)]
pub struct TableHeader {
    ix: usize,
    style: StyleRefinement,
    children: Vec<AnyChildElement>,
    size: Size,
}

impl TableHeader {
    pub fn new() -> Self {
        Self {
            ix: 0,
            style: StyleRefinement::default(),
            children: Vec::new(),
            size: Size::default(),
        }
    }

    pub fn child(mut self, child: impl ChildElement + 'static) -> Self {
        self.children.push(AnyChildElement::new(child));
        self
    }

    pub fn children<E: ChildElement + 'static>(
        mut self,
        children: impl IntoIterator<Item = E>,
    ) -> Self {
        self.children
            .extend(children.into_iter().map(AnyChildElement::new));
        self
    }
}

impl Styled for TableHeader {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ChildElement for TableHeader {
    fn with_ix(mut self, ix: usize) -> Self {
        self.ix = ix;
        self
    }
}

impl Sizable for TableHeader {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl RenderOnce for TableHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        BaseTableHeader::new(("table-header", self.ix))
            .w_full()
            .bg(cx.theme().tokens.table_head)
            .text_color(cx.theme().table_head_foreground)
            .refine_style(&self.style)
            .border_b_1()
            .border_color(cx.theme().table_row_border)
            .children(
                self.children
                    .into_iter()
                    .enumerate()
                    .map(|(ix, c)| c.into_any(ix, self.size)),
            )
    }
}

/// The body section of a [`Table`], wrapping data rows.
#[derive(IntoElement)]
pub struct TableBody {
    ix: usize,
    style: StyleRefinement,
    children: Vec<AnyChildElement>,
    size: Size,
}

impl TableBody {
    pub fn new() -> Self {
        Self {
            ix: 0,
            style: StyleRefinement::default(),
            children: Vec::new(),
            size: Size::default(),
        }
    }

    pub fn child(mut self, child: impl ChildElement + 'static) -> Self {
        self.children.push(AnyChildElement::new(child));
        self
    }

    pub fn children<E: ChildElement + 'static>(
        mut self,
        children: impl IntoIterator<Item = E>,
    ) -> Self {
        self.children
            .extend(children.into_iter().map(AnyChildElement::new));
        self
    }
}

impl Styled for TableBody {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for TableBody {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl ChildElement for TableBody {
    fn with_ix(mut self, ix: usize) -> Self {
        self.ix = ix;
        self
    }
}

impl RenderOnce for TableBody {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        BaseTableBody::new(("table-body", self.ix))
            .w_full()
            .refine_style(&self.style)
            .children(
                self.children
                    .into_iter()
                    .enumerate()
                    .map(|(ix, c)| c.into_any(ix, self.size)),
            )
    }
}

/// The footer section of a [`Table`], wrapping footer rows.
#[derive(IntoElement)]
pub struct TableFooter {
    ix: usize,
    style: StyleRefinement,
    children: Vec<AnyChildElement>,
    size: Size,
}

impl TableFooter {
    pub fn new() -> Self {
        Self {
            ix: 0,
            style: StyleRefinement::default(),
            children: Vec::new(),
            size: Size::default(),
        }
    }

    pub fn child(mut self, child: impl ChildElement + 'static) -> Self {
        self.children.push(AnyChildElement::new(child));
        self
    }

    pub fn children<E: ChildElement + 'static>(
        mut self,
        children: impl IntoIterator<Item = E>,
    ) -> Self {
        self.children
            .extend(children.into_iter().map(AnyChildElement::new));
        self
    }
}

impl Styled for TableFooter {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for TableFooter {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl ChildElement for TableFooter {
    fn with_ix(mut self, ix: usize) -> Self {
        self.ix = ix;
        self
    }
}

impl RenderOnce for TableFooter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .id(("table-footer", self.ix))
            .w_full()
            .bg(cx.theme().tokens.table_foot)
            .text_color(cx.theme().table_foot_foreground)
            .border_t_1()
            .border_color(cx.theme().table_row_border)
            .refine_style(&self.style)
            .children(
                self.children
                    .into_iter()
                    .enumerate()
                    .map(|(ix, c)| c.into_any(ix, self.size)),
            )
    }
}

/// A row in a [`Table`].
#[derive(IntoElement)]
pub struct TableRow {
    id: Option<ElementId>,
    ix: usize,
    style: StyleRefinement,
    extra_columns: usize,
    hover_style: Option<Box<StyleRefinement>>,
    children: Vec<AnyChildElement>,
    size: Size,
}

impl TableRow {
    pub fn new() -> Self {
        Self {
            id: None,
            ix: 0,
            style: StyleRefinement::default(),
            extra_columns: 0,
            hover_style: None,
            children: Vec::new(),
            size: Size::default(),
        }
    }

    /// Apply the given style to the row while the pointer is over it, such as
    /// `.hover(|this| this.bg(cx.theme().table_hover))`.
    pub fn hover(mut self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.hover_style = Some(Box::new(f(StyleRefinement::default())));
        self
    }

    /// Set a stable identity for the row. Without one a row is identified by
    /// its position, so element state inside it (an open popover, a tooltip)
    /// stays at that position when the rows reorder.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    // Capture the span before erasing the child type. The ordinal still
    // identifies the element, even when a preceding cell spans more columns.
    fn position_child<C: ChildElement + 'static>(&mut self, mut child: C) -> C {
        let cell = &mut child as &mut dyn std::any::Any;
        let span = if let Some(head) = cell.downcast_mut::<TableHead>() {
            head.extra_columns = self.extra_columns;
            head.col_span
        } else if let Some(cell) = cell.downcast_mut::<TableCell>() {
            cell.extra_columns = self.extra_columns;
            cell.col_span
        } else {
            1
        };
        self.extra_columns = self.extra_columns.saturating_add(span - 1);
        child
    }

    pub fn child(self, child: impl ChildElement + 'static) -> Self {
        self.children(std::iter::once(child))
    }

    pub fn children<E: ChildElement + 'static>(
        mut self,
        children: impl IntoIterator<Item = E>,
    ) -> Self {
        for child in children {
            let child = self.position_child(child);
            self.children.push(AnyChildElement::new(child));
        }
        self
    }
}

impl Styled for TableRow {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl Sizable for TableRow {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl ChildElement for TableRow {
    fn with_ix(mut self, ix: usize) -> Self {
        self.ix = ix;
        self
    }
}

impl RenderOnce for TableRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.unwrap_or_else(|| ("table-row", self.ix).into());
        BaseTableRow::new(id, self.ix + 1)
            .w_full()
            .flex_row_dir(cx)
            .refine_style(&self.style)
            .border_color(cx.theme().table_row_border)
            .when(self.ix > 0, |this| this.border_t_1())
            .when_some(self.hover_style, |this, style| this.hover(move |_| *style))
            .children(
                self.children
                    .into_iter()
                    .enumerate()
                    .map(|(ix, c)| c.into_any(ix, self.size)),
            )
    }
}

/// A header cell in a [`TableRow`].
#[derive(IntoElement)]
pub struct TableHead {
    ix: usize,
    style: StyleRefinement,
    children: Vec<AnyElement>,
    accessibility_label: Option<SharedString>,
    col_span: usize,
    extra_columns: usize,
    align: TextAlign,
    size: Size,
}

impl TableHead {
    pub fn new() -> Self {
        Self {
            ix: 0,
            style: StyleRefinement::default(),
            children: Vec::new(),
            accessibility_label: None,
            col_span: 1,
            extra_columns: 0,
            align: TextAlign::Left,
            size: Size::default(),
        }
    }

    /// Name custom content. A single plain string supplies its own name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    fn column_index(&self) -> usize {
        self.extra_columns.saturating_add(self.ix + 1)
    }

    /// Set the column span of this header cell.
    pub fn col_span(mut self, span: usize) -> Self {
        self.col_span = span.max(1);
        self
    }

    /// Set text alignment to center.
    pub fn text_center(mut self) -> Self {
        self.align = TextAlign::Center;
        self
    }

    /// Set text alignment to right.
    pub fn text_right(mut self) -> Self {
        self.align = TextAlign::Right;
        self
    }
}

impl ParentElement for TableHead {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Sizable for TableHead {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl ChildElement for TableHead {
    fn with_ix(mut self, ix: usize) -> Self {
        self.ix = ix;
        self
    }
}

impl Styled for TableHead {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TableHead {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let paddings = self.size.table_cell_padding();

        BaseTableHead::new(("table-head", self.ix), self.column_index())
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .flex_row_dir(cx)
            .items_center()
            .when(self.style.size.width.is_none(), |this| {
                this.flex_shrink_1()
                    .flex_basis(relative(self.col_span as f32))
            })
            .min_w(MIN_CELL_WIDTH * self.col_span)
            .px(paddings.left)
            .py(paddings.top)
            .when(self.align == TextAlign::Center, |this| {
                this.justify_center()
            })
            .when(self.align == TextAlign::Right, |this| {
                this.justify_flex_end()
            })
            .refine_style(&self.style)
            .children(self.children)
    }
}

/// A data cell in a [`TableRow`].
#[derive(IntoElement)]
pub struct TableCell {
    ix: usize,
    style: StyleRefinement,
    children: Vec<AnyElement>,
    accessibility_label: Option<SharedString>,
    col_span: usize,
    extra_columns: usize,
    align: TextAlign,
    size: Size,
}

impl TableCell {
    pub fn new() -> Self {
        Self {
            ix: 0,
            style: StyleRefinement::default(),
            children: Vec::new(),
            accessibility_label: None,
            col_span: 1,
            extra_columns: 0,
            align: TextAlign::Left,
            size: Size::default(),
        }
    }

    /// Name custom content. A single plain string supplies its own name.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    fn column_index(&self) -> usize {
        self.extra_columns.saturating_add(self.ix + 1)
    }

    /// Set the column span of this cell.
    pub fn col_span(mut self, span: usize) -> Self {
        self.col_span = span.max(1);
        self
    }

    /// Set text alignment to center.
    pub fn text_center(mut self) -> Self {
        self.align = TextAlign::Center;
        self
    }

    /// Set text alignment to right.
    pub fn text_right(mut self) -> Self {
        self.align = TextAlign::Right;
        self
    }
}

impl ParentElement for TableCell {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Sizable for TableCell {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl ChildElement for TableCell {
    fn with_ix(mut self, ix: usize) -> Self {
        self.ix = ix;
        self
    }
}

impl Styled for TableCell {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TableCell {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let paddings = self.size.table_cell_padding();

        BaseTableCell::new(("table-cell", self.ix), self.column_index())
            .when_some(self.accessibility_label, |this, label| {
                this.aria_label(label)
            })
            .flex_row_dir(cx)
            .items_center()
            .when(self.style.size.width.is_none(), |this| {
                this.flex_shrink_1()
                    .flex_basis(relative(self.col_span as f32))
            })
            .min_w(MIN_CELL_WIDTH * self.col_span)
            .px(paddings.left)
            .py(paddings.top)
            .when(self.align == TextAlign::Center, |this| {
                this.justify_center()
            })
            .when(self.align == TextAlign::Right, |this| {
                this.justify_flex_end()
            })
            .refine_style(&self.style)
            .children(self.children)
    }
}

/// A caption displayed below the [`Table`].
#[derive(IntoElement)]
pub struct TableCaption {
    ix: usize,
    style: StyleRefinement,
    children: Vec<AnyElement>,
    size: Size,
}

impl TableCaption {
    pub fn new() -> Self {
        Self {
            ix: 0,
            style: StyleRefinement::default(),
            children: Vec::new(),
            size: Size::default(),
        }
    }
}

impl ParentElement for TableCaption {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Sizable for TableCaption {
    fn with_size(mut self, size: impl Into<Size>) -> Self {
        self.size = size.into();
        self
    }
}

impl ChildElement for TableCaption {
    fn with_ix(mut self, ix: usize) -> Self {
        self.ix = ix;
        self
    }
}

impl Styled for TableCaption {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TableCaption {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let paddings = self.size.table_cell_padding();

        BaseTableCaption::new(("table-caption", self.ix))
            .w_full()
            .px(paddings.left)
            .py(paddings.top)
            .text_caption()
            .text_color(crate::look::ink::subtle(cx))
            .text_center()
            .refine_style(&self.style)
            .children(self.children)
    }
}
