# Stat grid

A few headline figures side by side, each on a card of its own: what the
number is, the figure itself, how it moved against the last period as a
pill coloured for good or bad news, and a small trend line. Each stat says
whether a rise is good, so falling latency reads as good news while falling
revenue reads as bad. Figures roll to their new value when they change, and
the cards can be made to open a detail view.

## When to use

- The row of key figures at the top of a dashboard: spend, signups, response
  time, error rate
- One figure with its change against the previous period, and a short trend
  beside it
- A set of figures where pressing one should lead to its own detail view

## When not to use

- A chart with axes, gridlines and hover details: give it a card of its own
- Many figures to compare side by side: a table is easier to scan than a
  wall of cards

## Usage

Write each figure out the way it should read, then add its change in
percent, a hint and recent values for the trend line.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::stat_grid::{Stat, StatGrid};

fn weekly_figures() -> impl IntoElement {
    StatGrid::new(
        "weekly-figures",
        vec![
            Stat::new("revenue", "Revenue", "31.4k")
                .delta(6.8)
                .hint("vs last week")
                .trend([24.0, 26.5, 25.1, 28.9, 31.4]),
            Stat::new("signups", "New signups", "1,092")
                .delta(-2.3)
                .hint("vs last week")
                .trend([1140.0, 1118.0, 1121.0, 1092.0]),
        ],
    )
}
```

A change smaller than 0.05% counts as flat and is drawn in a neutral
colour.

## Examples

### Lower is better – a rise shows red

For waiting times, returns or cost, call `lower_is_better`: a rise is then
drawn as bad news and a fall as good news.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::stat_grid::{Stat, StatGrid};

fn service_health() -> impl IntoElement {
    StatGrid::new(
        "service-health",
        vec![
            Stat::new("p50", "Median response", "212 ms")
                .delta(9.4)
                .lower_is_better()
                .hint("vs yesterday"),
            Stat::new("errors", "Error rate", "0.21%")
                .delta(-30.0)
                .lower_is_better()
                .hint("vs yesterday"),
        ],
    )
}
```

### Progress toward a goal

`goal` adds a striped bar showing how far the figure has come, as a share
where `1.0` is the whole target.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::stat_grid::{Stat, StatGrid};

fn quarter_targets() -> impl IntoElement {
    StatGrid::new(
        "quarter-targets",
        vec![
            Stat::new("bookings", "Bookings", "412").goal(0.82, "the quarter's target"),
            Stat::new("renewals", "Renewals", "96%").goal(1.04, "plan"),
        ],
    )
    .without_trends()
}
```

### A card that opens a page

With `on_select`, every card becomes a button that reports its stat's id.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::stat_grid::{Stat, StatGrid};

struct Overview {
    open_metric: Option<SharedString>,
}

impl Render for Overview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        StatGrid::new(
            "overview",
            vec![
                Stat::new("orders", "Orders", "8,310").delta(4.1),
                Stat::new("refunds", "Refunds", "122")
                    .delta(1.2)
                    .lower_is_better(),
                Stat::new("basket", "Average basket", "38.90").delta(0.0),
            ],
        )
        .columns(3)
        .on_select(move |id, _, cx| {
            let id = id.clone();
            view.update(cx, |this, cx| {
                this.open_metric = Some(id);
                cx.notify();
            })
        })
    }
}
```

## API reference

### StatGrid

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, Vec<Stat>)` | two columns | Creates the grid with its stats. |
| `title` | `impl Into<SharedString>` | none | A title above the cards. |
| `subtitle` | `impl Into<SharedString>` | none | A quieter line under the title. |
| `columns` | `u16` | `2` | From one to four; use one below about 320 px. |
| `without_trends` | none | trends shown | Leaves the trend lines out. |
| `on_select` | `Fn(&SharedString, &mut Window, &mut App)` | none | Makes each card a button that reports its stat's id. |
| `Styled` methods | GPUI styles | none | Width, margin and other styles of the grid. |

### Stat

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, label, value)` | none | A figure, already written out, such as `"48.2k"` or `"312 ms"`. |
| `delta` | `f32` | none | The change against the last period, in percent, shown as a pill. |
| `lower_is_better` | none | higher is better | A rise counts as bad news for this stat. |
| `trend` | `impl IntoIterator<Item = f32>` | none | Recent values, oldest first, for the trend line. |
| `goal` | `(f32, impl Into<SharedString>)` | none | Progress toward a goal as a share, with what the goal is. |
| `hint` | `impl Into<SharedString>` | none | A short note beside the change, such as "vs last week". |
| `spoken` | returns `String` | none | What a screen reader hears for the card. |

The helpers `movement`, `delta_label` and `trend_points` are public too:
they decide whether a change is better, worse or flat, write it as the pill
does, such as `"+4.2%"`, and place the trend line's points.

## Keyboard interactions

| Key | What it does |
| --- | --- |
| `Tab` | Moves to each card when the cards are buttons. |
| `Enter` or `Space` | Presses the card in focus. |

## Accessibility

- Each card is read as one sentence with its final figures, such as
  "Revenue: 31.4k, +6.8%, better vs last week", and not the in-between
  numbers of the roll
- Cards are buttons when `on_select` is set, and groups otherwise
- Better and worse are said in words, so colour never carries the meaning
  alone

## Motion

- Cards rise and fade in one after another when the grid appears
- The figure and the change pill roll to their new values when they change,
  and the trend line draws itself from the oldest point
- With reduced motion turned on in the system settings, everything appears
  at once

## Responsive behavior

- The cards fill their grid columns, and the grid grows to at most 672 px
  wide
- Long hints end in an ellipsis
- Colours come from the active theme, so light and dark themes need no extra
  work

## Related

- [Metric change list](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/metric_change_list.rs):
  what moved, in words, one metric per row
- [Source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/stat_grid.rs)
  of the stat grid

## Overview

The grid is built for a short summary answer: two to four cards, each with a
rolling figure, its change and a trend line, under an optional title and
subtitle.

## Usage with your data

Map your own metrics onto `Stat`s. Format the values yourself, so units and
separators read the way your product writes them.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::stat_grid::{Stat, StatGrid};

struct Metric {
    key: &'static str,
    name: &'static str,
    now: f64,
    change: f32,
    history: Vec<f32>,
    falling_is_good: bool,
}

fn summary(month: &str, metrics: &[Metric]) -> impl IntoElement {
    let stats = metrics
        .iter()
        .map(|metric| {
            let stat = Stat::new(metric.key, metric.name, format!("{:.1}", metric.now))
                .delta(metric.change)
                .trend(metric.history.clone())
                .hint("vs last month");
            if metric.falling_is_good {
                stat.lower_is_better()
            } else {
                stat
            }
        })
        .collect();
    StatGrid::new("month-summary", stats)
        .title(format!("{month} at a glance"))
        .subtitle("All teams")
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `StatGrid::new` | `Vec<Stat>` | none | Two to four stats read best; values roll when they change. |
| `StatGrid::title` / `subtitle` | `impl Into<SharedString>` | none | A header and a quieter line above the cards. |
| `StatGrid::without_trends` | none | trends shown | Hides the trend lines of stats that have them. |
| `StatGrid::on_select` | `Fn(&SharedString, &mut Window, &mut App)` | none | Turns each card into a button, for example to open a chart of it. |
| `StatGrid::writing` | `bool` | `false` | Draws the card while its input is still arriving: text not known yet (empty) is a bar the height of its line, so each card already has its final size. Cards can't be picked until it is written. |
| `Stat::lower_is_better` | none | higher is better | For latency, churn, cost. |
| `Stat::trend` | values | none | Oldest first. |
| `Stat::goal` | `(f32, label)` | none | A striped progress bar toward a target. |
| `Stat::hint` | `impl Into<SharedString>` | none | Such as "vs last week". |
