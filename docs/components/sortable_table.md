# Sortable table

A table with sortable headings, optional row selection, totals, a filter,
a pager and a Copy as CSV button. Leave out `on_select` for a read-only
table without checkboxes.

On a narrow screen, scroll sideways to see the remaining columns. Tab moves
to the next control and brings its column into view. The filter and pager
stay in place.

## When to use

- Small sets of records that people scan, compare and pick from: bills,
  suppliers, budgets, contacts
- Figures that leave the app for a spreadsheet, through Copy as CSV
- Lists where people select several rows to act on together

## When not to use

- Thousands of rows: use the kit's virtualised
  [`table`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/table)
  instead
- Changing one record that has lots of fields: use a form

## Usage

The table shows what you pass it: keep the sort and the selection in your
view and update them from `on_sort` and `on_select`. Cells are text; a cell
that reads as a number, such as `"$1,240.50"`, `"-12%"` or `"(80)"`, sorts
as a number.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::sortable_table::{SortableTable, TableColumn, TableRow};

struct Vendors {
    sort: Option<(usize, bool)>,
    selected: Vec<SharedString>,
}

impl Render for Vendors {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (sorter, picker) = (cx.entity(), cx.entity());
        SortableTable::new(
            "vendors",
            vec![
                TableColumn::text("Vendor"),
                TableColumn::text("Category"),
                TableColumn::number("Spend").totalled(),
            ],
            vec![
                TableRow::new("v1", vec!["Lumen Print", "Marketing", "$4,120.00"]),
                TableRow::new("v2", vec!["Fernhill Cloud", "Hosting", "$1,980.40"]),
                TableRow::new("v3", vec!["Quayside Legal", "Advice", "$760.00"]),
            ],
        )
        .sort(self.sort)
        .selected(self.selected.clone())
        .on_sort(move |col, _window, cx| {
            sorter.update(cx, |this, cx| {
                this.sort = match this.sort {
                    Some((current, ascending)) if current == col => Some((col, !ascending)),
                    _ => Some((col, true)),
                };
                cx.notify();
            })
        })
        .on_select(move |ids, _window, cx| {
            picker.update(cx, |this, cx| {
                this.selected = ids;
                cx.notify();
            })
        })
    }
}
```

## Examples

### Read only

Omit `on_select` to remove the checkbox column, including its space in
the totals row. The first column starts at the table padding. Keep
`on_sort` to let people change the sort, or supply only `sort` to fix
the order.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::sortable_table::{SortableTable, TableColumn, TableRow};

fn standings() -> impl IntoElement {
    SortableTable::new(
        "standings",
        vec![TableColumn::text("Team"), TableColumn::number("Points")],
        vec![
            TableRow::new("t1", vec!["Rovers", "41"]),
            TableRow::new("t2", vec!["United", "47"]),
            TableRow::new("t3", vec!["Athletic", "38"]),
        ],
    )
    .sort(Some((1, false)))
}
```

### Fixed widths, totals and an empty state

`width` pins a column to a number of pixels while the others share what is
left, and `empty` sets the words shown when there are no rows.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::sortable_table::{SortableTable, TableColumn, TableRow};

fn expenses(rows: Vec<TableRow>) -> impl IntoElement {
    SortableTable::new(
        "expenses",
        vec![
            TableColumn::text("Date").width(96.),
            TableColumn::text("Description"),
            TableColumn::number("Amount").width(120.).totalled(),
        ],
        rows,
    )
    .empty("No expenses this month.")
}
```

## API reference

### SortableTable

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `SortableTable::new` | `(impl Into<ElementId>, Vec<TableColumn>, Vec<TableRow>)` | none | The id that keeps the filter text and page, the columns and the rows. |
| `sort` | `Option<(usize, bool)>` | `None` | The column to sort by and whether it runs ascending. |
| `on_sort` | `Fn(usize, &mut Window, &mut App)` | none | Runs with the column whose heading was pressed; headings become focusable. |
| `selected` | `Vec<SharedString>` | empty | The ids of the selected rows. |
| `on_select` | `Fn(Vec<SharedString>, &mut Window, &mut App)` | none | Adds the checkbox column and runs with the new selection. |
| `empty` | `impl Into<SharedString>` | `"Nothing to show."` | The words for a table without rows. |
| Styled methods | `Styled` | none | Width, height and margins of the table. |

## More props

### TableColumn and TableRow

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `TableColumn::text` | `impl Into<SharedString>` | none | A text column that shares the free width. |
| `TableColumn::number` | `impl Into<SharedString>` | 110 px wide | A number column, aligned on the right. |
| `totalled` | none | off | Adds the column's sum to a footer row, over the selection when there is one. |
| `width` | `f32` | shared | A fixed width in pixels. |
| `TableRow::new` | `(impl Into<SharedString>, Vec<&str>)` | none | A row with its id and the text of each cell; cells that read as numbers get values. |

The module also exports `read_number`, `sorted_order`, `row_matches`,
`page_slice`, `to_csv` and `range_words`, so other views can sort, filter,
page and export the same way.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the select-all box, the headings that sort, each row's box and the buttons |
| `Enter` or `Space` | On a heading, sorts by it; on a checkbox, ticks or unticks it |

## Accessibility

- Each heading is a column header whose name says how it is sorted: sorted
  up, sorted down or not sorted
- Selected rows are marked as selected
- Every checkbox has a name: "Select every row" in the header, and
  "Select" with the first cell on each row
- The line under a paged table, such as "Rows 1–8 of 24", is a status
  region, so changes to it are read out

## Motion

- The table is still: rows change order at once when it is sorted

## Responsive behavior

- Text columns share the width that fixed columns leave, so the table
  narrows with its container
- Colours come from the active theme and follow it between light and dark

## Layout

- The table sits in a card with the kit's soft resting shadow, and the
  totals row is drawn under the last row

## Performance

- Sized for a few hundred rows or fewer: every render sorts and filters the
  rows it is given

## Related

- [`MetricTrendCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/metric_trend_card.rs):
  a metric card with a trend chart
- [`MetricChangeList`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/metric_change_list.rs):
  the metrics that changed in the latest period, each on its own row

## Overview

The same table can show results as an answer: sortable columns, a filter
over the rows, pages and Copy as CSV, along with row selection.

## Usage with your data

Show rows a tool returned, with a filter, pages of six and Copy as CSV. The
copy takes the selected rows, or every row the filter leaves, with their
headings.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::sortable_table::{SortableTable, TableColumn, TableRow};

struct Customer {
    id: String,
    name: String,
    plan: String,
    monthly: f64,
}

fn customers_answer(customers: &[Customer]) -> impl IntoElement {
    let rows = customers
        .iter()
        .map(|customer| {
            let monthly = format!("${:.2}", customer.monthly);
            TableRow::new(
                customer.id.clone(),
                vec![
                    customer.name.as_str(),
                    customer.plan.as_str(),
                    monthly.as_str(),
                ],
            )
        })
        .collect();
    SortableTable::new(
        "top-customers",
        vec![
            TableColumn::text("Customer"),
            TableColumn::text("Plan"),
            TableColumn::number("Monthly").totalled(),
        ],
        rows,
    )
    .filterable("Filter customers")
    .page_size(6)
    .on_copy(|csv, _window, _cx| println!("copied {} bytes", csv.len()))
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `SortableTable::new` rows | `Vec<TableRow>` | none | The rows, each with a unique id and its cells as text. |
| `SortableTable::new` columns | `Vec<TableColumn>` | none | Column order, headings, number alignment and widths. |
| `page_size` | `usize` | all rows | Rows per page, with a pager underneath. |
| `filterable` | `impl Into<SharedString>` | none | Shows a filter field with this placeholder; a row matches when its cells hold every word. |
| `selected` / `on_select` | `Vec<SharedString>` / closure | empty | The selection by row id, and the handler for changes. |
| `copyable` | none | off | Shows Copy as CSV. |
| `on_copy` | `Fn(&str, &mut Window, &mut App)` | none | Shows Copy as CSV and runs with the text that was copied. |
| `writing` | `bool` | `false` | Draws the card while its input is still arriving: cells and headers not known yet (empty) are bars the height of their line, so rows already have their final size. Sorting, filtering, selecting and copying are off until it is written. |

The row and column types:

```rust
use isonomic_ui::*;
use isonomic_ui_extra::sortable_table::{TableColumn, TableRow, read_number};

fn parts() -> (TableColumn, TableRow) {
    let column = TableColumn::number("Change").width(90.);
    let row = TableRow::new("q3", vec!["Q3", "-4.5%"]);
    assert_eq!(read_number("-4.5%"), Some(-4.5));
    (column, row)
}
```
