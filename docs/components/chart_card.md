# Chart card

`ChartCard` draws one set of named series over shared categories, such as
months, and lets the reader switch the same data between stacked bars,
lines, filled areas and a donut. A tooltip follows the pointer, the legend
hides and restores series, and the values glide to their new heights when
the data changes.

## When to use

- A chart that an assistant answers with, or any chart that sits on its own
  in a layout and brings its own header
- Values over a handful of categories: months, weekdays or regions, as bars,
  lines or an area
- Parts of a whole from the same data, by switching to the donut
- Data that changes while people watch, where the motion should show what
  moved

## When not to use

- More than about six series: past that the chart, the legend and the
  tooltip become crowded
- Hundreds of points over a long period: use the kit's plot primitives
  with a zoomable axis
- A single headline number with a small trend under it: use the metric
  trend card

## Usage

Create the card with an id, a title and the categories, then add one
`ChartSeries` per row of values, one value per category. Series take the
theme's chart colours in the order you add them.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::chart_card::{ChartCard, ChartSeries};

fn tickets() -> impl IntoElement {
    ChartCard::new("tickets", "Support tickets", ["Q1", "Q2", "Q3", "Q4"])
        .subtitle("Opened per quarter, by channel")
        .series(ChartSeries::new("Email", vec![340., 310., 295., 270.]))
        .series(ChartSeries::new("Chat", vec![120., 180., 240., 310.]))
        .series(ChartSeries::new("Phone", vec![90., 85., 70., 60.]))
}
```

## Examples

### Bars per day

Bars are the default type. With one series, every category gets a single
column; with several, the columns stack. Set the plot's height with
`height`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::chart_card::{ChartCard, ChartKind, ChartSeries};

fn deploys_per_day() -> impl IntoElement {
    let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    ChartCard::new("deploys", "Deploys", days)
        .kind(ChartKind::Bar)
        .height(px(160.))
        .series(ChartSeries::new(
            "Production",
            vec![6., 9., 4., 11., 7., 1., 0.],
        ))
}
```

### Lines with a choice of types

Start on another type with `kind`, and limit what the switch offers with
`kinds`. With a single kind the switch is left out of the header.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::chart_card::{ChartCard, ChartKind, ChartSeries};

fn latency() -> impl IntoElement {
    ChartCard::new(
        "latency",
        "Median response time",
        ["Jun", "Jul", "Aug", "Sep"],
    )
    .kind(ChartKind::Line)
    .kinds([ChartKind::Line, ChartKind::Area])
    .format(|ms| format!("{ms:.0} ms"))
    .series(ChartSeries::new("Search", vec![180., 172., 150., 141.]))
    .series(ChartSeries::new("Checkout", vec![320., 305., 330., 290.]))
}

fn only_a_donut() -> impl IntoElement {
    ChartCard::new("share", "Traffic share", ["Week"])
        .kind(ChartKind::Donut)
        .kinds([ChartKind::Donut])
        .series(ChartSeries::new("Desktop", vec![5_400.]))
        .series(ChartSeries::new("Mobile", vec![7_900.]))
}
```

### A series hidden at first

`hidden` takes the index of a series to start with it switched off; the
reader can bring it back from the legend.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::chart_card::{ChartCard, ChartSeries};

fn with_forecast() -> impl IntoElement {
    ChartCard::new("orders", "Orders", ["Jan", "Feb", "Mar"])
        .series(ChartSeries::new("Actual", vec![820., 910., 1_040.]))
        .series(ChartSeries::new("Forecast", vec![800., 950., 1_000.]))
        .hidden(1)
}
```

## API reference

### ChartCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, title, impl IntoIterator<Item = impl Into<SharedString>>)` | none | A card over these categories, with no series yet. The title also names the card. |
| `subtitle` | `impl Into<SharedString>` | none | A quieter line under the title. |
| `series` | `ChartSeries` | none | Adds a series; call once per series, in order. |
| `kind` | `ChartKind` | `Bar` | The type to show. Changing it later switches the card over. |
| `kinds` | `impl IntoIterator<Item = ChartKind>` | all four | The types the switch offers, in order; with one the switch is hidden. |
| `hidden` | `usize` | none | Starts the series at this index hidden. |
| `height` | `impl Into<Pixels>` | `200` px | The height of the plot. |
| `format` | `Fn(f64) -> String` | `compact` | Writes values on the axis, in the tooltip and in the donut's centre; "1.2k" and "3.4M" by default. |
| `on_kind_change` | `Fn(ChartKind, &mut Window, &mut App)` | none | Runs when the reader picks another type. |
| `on_series_toggle` | `Fn(usize, bool, &mut Window, &mut App)` | none | Runs when a series is hidden or shown, with its index and whether it now shows. |
| `writing` | `bool` | `false` | Draws the card while its input is still arriving: the plot is a placeholder of its final height, and the title, subtitle and series names not known yet are bars. The type switch and legend take no input until it is written. |
| `Styled` methods | `StyleRefinement` | none | Size and place the card like any other element. |

### ChartKind

| Variant | Description |
| --- | --- |
| `Bar` | Stacked columns, one per category |
| `Line` | One line per series |
| `Area` | One filled area per series |
| `Donut` | One slice per series, sized by its total, with the total in the middle |

[`ChartCard`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/chart_card.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Focuses the type switch, the legend entries and then the plot |
| `Left` / `Right` | Moves to the previous or next category, or slice of the donut; `Up` and `Down` do the same |
| `Home` / `End` | Jumps to the first or last category |
| `Escape` | Clears the picked point |

## Accessibility

- The plot is one focusable stop that is read with the arrow keys
- A line under the chart says the picked category and its values in words,
  and the plot's label follows it
- Each type in the switch is named "Bar chart", "Line chart" and so on,
  though only an icon shows
- Every legend entry is a button that says its series, whether it is shown
  and its total

## Motion

- Bars and lines grow up from zero when the card first appears or the type
  changes
- New data glides: each value eases from its old height to its new one,
  and a hidden series sinks to zero before it goes
- With reduced motion turned on in the system, every change is instant

## Responsive behavior

- The card fills its container up to 640 pixels wide; the plot scales with
  it
- The legend wraps onto more rows when the series do not fit on one
- Colors come from the active theme's chart palette, so light and dark
  themes work without extra setup

## Related

- [Metric trend card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/metric_trend_card.rs):
  a headline number over a multi-line chart with a tooltip that follows the
  pointer
- [Chart](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/chart/mod.rs):
  the kit's bar, line, area and pie charts to build your own card around

## Overview

A chart for an assistant to answer with: bars, lines, an area or a donut
over the same series, with a tooltip, legend toggles and values that move
when the data does.

## Usage with your data

Build the card from what a tool returned. Keep the series in your view and
listen to the callbacks to remember the reader's choices.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::chart_card::{ChartCard, ChartKind, ChartSeries};

struct SignupResult {
    weeks: Vec<SharedString>,
    self_serve: Vec<f64>,
    from_sales: Vec<f64>,
}

struct SignupAnswer {
    result: SignupResult,
    kind: ChartKind,
}

impl Render for SignupAnswer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let total: f64 = self
            .result
            .self_serve
            .iter()
            .chain(&self.result.from_sales)
            .sum();
        ChartCard::new("signups", "Weekly signups", self.result.weeks.clone())
            .subtitle(format!("{total:.0} in total"))
            .kind(self.kind)
            .series(ChartSeries::new(
                "Self-serve",
                self.result.self_serve.clone(),
            ))
            .series(ChartSeries::new("Sales", self.result.from_sales.clone()))
            .on_kind_change(move |kind, _window, cx| {
                view.update(cx, |this, cx| {
                    this.kind = kind;
                    cx.notify();
                })
            })
            .on_series_toggle(|ix, shown, _window, _cx| {
                println!("series {ix} shown: {shown}");
            })
    }
}
```

## More props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ChartSeries::new` | `(name, impl Into<Vec<f64>>)` | none | A named series with one value per category, all zero or more. |
| `ChartSeries::name` / `values` | `SharedString` / `Vec<f64>` | none | The public fields, for reading a series back. |
| `ChartKind::label` | `fn(self) -> &'static str` | none | The type's name, as the switch and a screen reader say it. |
| `ChartKind::ALL` | `[ChartKind; 4]` | none | Every type, in switch order. |
| `compact` | `fn(f64) -> String` | none | The default number format, for your own text beside the card. |
