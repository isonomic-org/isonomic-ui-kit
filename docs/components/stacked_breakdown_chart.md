# Stacked breakdown chart

A stacked bar chart over one set of records, with pickers for what to
measure, which field runs along the bars and which one stacks them, a
breakdown beside the bar under the pointer, and a table underneath that
repeats every number.

## When to use

- Showing how a set of records divides up, such as invoices by state and
  customer group, or support requests split across teams
- Reports whose readers like to regroup the figures on their own, right
  where they are

## When not to use

- Values over time: use
  [`MetricTrendCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/metric_trend_card.rs)
  or the kit's
  [`chart`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/chart)
  module
- More than roughly twelve bars or eight stacked values: the bars and the
  legend become hard to tell apart

## Usage

Hand over flat records, one per ticket or order, with a field for each
dimension and any numbers to add up. Each dimension lists its values in the
order to show them; a measure either counts records or sums one of their
numbers.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::stacked_breakdown_chart::{
    BreakdownDimension, BreakdownMeasure, BreakdownRecord, StackedBreakdownChart,
};

const TICKETS: [(&str, &str, f64); 6] = [
    ("Billing", "Open", 1.5),
    ("Billing", "Closed", 0.5),
    ("Shipping", "Open", 3.0),
    ("Shipping", "Waiting", 2.0),
    ("Accounts", "Closed", 1.0),
    ("Accounts", "Open", 0.5),
];

fn support_load() -> impl IntoElement {
    let records = TICKETS.iter().map(|&(team, status, hours)| {
        BreakdownRecord::new()
            .field("team", team)
            .field("status", status)
            .number("hours", hours)
    });
    StackedBreakdownChart::new("support-load", "Support load")
        .records(records)
        .dimension(
            BreakdownDimension::new("team", "Team")
                .value("Billing")
                .value("Shipping")
                .value("Accounts"),
        )
        .dimension(
            BreakdownDimension::new("status", "Status")
                .value("Open")
                .value("Waiting")
                .value("Closed"),
        )
        .measure(BreakdownMeasure::count("Tickets", "tickets"))
        .measure(BreakdownMeasure::sum("Time", "hours", "hours"))
}
```

## API reference

### StackedBreakdownChart

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `StackedBreakdownChart::new` | `(impl Into<ElementId>, impl Into<SharedString>)` | none | The id that keeps the reader's choices, and the heading of the card. |
| `records` | `impl IntoIterator<Item = BreakdownRecord>` | none | Flat records with a field per dimension. |
| `dimension` | `BreakdownDimension` | none | A way to group the records, with its values in order and optional colours. |
| `measure` | `BreakdownMeasure` | count | Something to add up per group; with none, records are counted. |
| `default_measure` | `usize` | `0` | The measure shown first, by position. |
| `default_slice` | `usize` | `0` | The dimension along the bars, by position. |
| `default_segment` | `Option<usize>` | `Some(1)` | The dimension that stacks the bars, or `None` for plain bars. |
| Styled methods | `Styled` | none | Width and margins of the card. |

## More props

### Records, dimensions and measures

| Method | Type | Description |
| --- | --- | --- |
| `BreakdownRecord::new` | none | A record with no fields yet. |
| `field` | `(key, value)` | The record's value for the dimension with this key. A value the dimension does not list leaves the record out. |
| `number` | `(key, f64)` | A number a measure can add up, such as hours or an amount. |
| `BreakdownDimension::new` | `(key, label)` | A dimension; records point at it by its key. |
| `value` | `impl Into<SharedString>` | Adds a value that takes the next theme chart colour. |
| `colored_value` | `(name, impl Into<Hsla>)` | Adds a value with a colour of its own. |
| `BreakdownMeasure::count` | `(label, unit)` | Counts the records. |
| `BreakdownMeasure::sum` | `(label, unit, field)` | Adds up the records' numbers under `field`. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the three pickers, the bars and the legend entries |
| `Enter` or `Space` | Opens a picker, or picks the highlighted choice; on a bar, pins its breakdown or lets it go |
| `Up` or `Down` | Moves through an open picker |
| `Left`, `Right`, `Home` or `End` | Moves between the bars |
| `Escape` | Closes a picker; otherwise puts the breakdown away, and with nothing shown lets go of focus |

## Accessibility

- The table under the bars repeats every number, so nothing depends on
  colour or on pointing at a bar
- Each legend entry switches its value off and on when pressed, and a
  switched-off entry is struck through as well as faded
- Every picker marks its current choice with a check
- Each bar segment is a button named with its bar, its segment value and
  its figure with the unit

## Motion

- Pointing at a bar or at its table row dims the other bars, lights the
  matching row and opens the breakdown beside the bar, on the side with
  more room
- Pointing at one segment of a bar also fades the bar's other segments and
  marks that segment's line in the breakdown, so its value reads at a glance

## Notes

- The stacking picker ends with "Nothing", which shows plain bars
- Picking for the stack the dimension that already runs along the bars
  swaps the two

## Responsive behavior

- Colours come from the active theme and its chart palette, and follow it
  between light and dark

## Related

- [`MetricTrendCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/metric_trend_card.rs):
  a metric card with a trend chart
- [`SortableTable`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/sortable_table.rs):
  rows that sort, select and total
- [`MetricChangeList`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/metric_change_list.rs):
  the metrics that changed in the latest period, each on its own row
