# Metric change list

A small card that sums up what moved over a period, one metric per row:
the metric's name, what happened to it in plain words, and an arrow coloured
by whether the change is good or bad.

## When to use

- A quick summary heading a dashboard, or inside a weekly report
- Putting into words what the charts next to it show

## When not to use

- Exact figures people compare over time: use a chart or a table
- A long list of metrics: beyond half a dozen rows, the summary stops
  being something people take in at a glance

## Usage

Build one `MetricChange` per metric with its label and a sentence about the
change, then give it a tone. The arrow points up for a good change and down
for a bad one unless you set `direction`, since a fall can be good news and
a rise bad news.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::metric_change_list::{MetricChange, MetricChangeList, TrendDirection};

fn monthly_recap() -> impl IntoElement {
    MetricChangeList::new("monthly-recap")
        .title("Since last month")
        .period("30 days")
        .change(MetricChange::new("Signups", "Up 12% to 3,480").tone(Tone::Success))
        .change(
            MetricChange::new("Page load time", "Down to 1.4 s from 2.0 s")
                .tone(Tone::Success)
                .direction(TrendDirection::Down),
        )
        .change(
            MetricChange::new("Failed payments", "Up 8% to 94")
                .tone(Tone::Danger)
                .direction(TrendDirection::Up),
        )
        .change(MetricChange::new("Plan upgrades", "Steady at 41"))
}
```

A change with the neutral tone, the default, shows a dash instead of an
arrow. `Tone::Warning` marks a change that needs a look without being bad.

### In a narrow column

`stacked(true)` puts each metric above its change, so long text wraps
instead of being cut off.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::metric_change_list::{MetricChange, MetricChangeList};

fn sidebar_recap(changes: Vec<MetricChange>) -> impl IntoElement {
    MetricChangeList::new("sidebar-recap")
        .w(px(240.))
        .stacked(true)
        .icon(IconName::ChartPie)
        .period("Today")
        .changes(changes)
        .change(MetricChange::new("Open incidents", "Two still open").tone(Tone::Warning))
}
```

## API reference

### MetricChangeList

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `impl Into<ElementId>` | none | Creates an empty list. |
| `change` | `MetricChange` | none | Adds one row. |
| `changes` | `impl IntoIterator<Item = MetricChange>` | none | Adds several rows. |
| `title` | `impl Into<SharedString>` | `"Changes"` | The card's heading, shown on its top row. |
| `period` | `impl Into<SharedString>` | none | Small text at the end of the heading. |
| `icon` | `impl Into<Icon>` | a swap icon | Swaps out the heading's leading icon. |
| `stacked` | `bool` | `false` | Forces the metric above its change even in a wide column. |
| `Styled` methods | GPUI styles | none | Width, margin and other styles of the card. |

### MetricChange

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<SharedString>, impl Into<SharedString>)` | none | The metric's label and the change in words. |
| `tone` | `Tone` | `Tone::Neutral` | Good (`Success`), bad (`Danger`), worth a look (`Warning`) or neither. |
| `direction` | `TrendDirection` | down when bad, up otherwise | `Up` or `Down`, the way the arrow points. |

`spoken_change(&MetricChange)` returns the sentence a screen reader hears
for a row, for tests or a summary of your own.

## Accessibility

- The card is a list labelled with its title and period, and each row a
  list item
- Each row is read as one sentence, such as "Churn: Down to 2.1%, falling,
  good", so the metric, the change and the verdict are heard together
- The arrow and its colour only repeat what the text and the spoken verdict
  already say

## Motion

- Rows fade and rise in one after another as the card appears; past the
  twelfth they come in together
- When the system asks for reduced motion, every row shows at once

## Responsive behavior

- Colours come from the active theme, so the card follows light and dark
  themes with no extra work
- At widths up to 400 px, each change sits below its metric. At wider
  sizes, the metric takes two fifths of the space between the insets and
  the change takes the rest. Long text wraps in either layout.
- Use `stacked(true)` to keep a single column as the list grows wider.

## Related

- [Source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/metric_change_list.rs)
  of the metric change list
- [Stat grid](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/stat_grid.rs):
  a grid of headline numbers when the values themselves matter
