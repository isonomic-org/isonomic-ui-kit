# Variant comparison card

An experiment summed up in two lines: its name, its status and the variant
that leads the control. Press it and the comparison unfolds below, with a
small chart of the variants, a switch between metrics, each variant's value
and change against the control, and a winner you choose with a click.

## When to use

- Split tests, prompt or model comparisons, pricing trials: a handful of
  variants scored on shared metrics
- A column of live experiments, each showing its outcome after a single
  press
- When people should act on the result as well as read it: choose the
  winner and roll it out

## When not to use

- Beyond roughly five variants the mini chart and the list become cramped;
  reach for a
  [`SortableTable`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/sortable_table.rs)
- Trends across days or weeks: plot them as lines to see when a variant
  took the lead; this card is a snapshot of today
- One number with no variants: use
  [`MetricTrendCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/metric_trend_card.rs)
  or
  [`TotalBreakdownCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/total_breakdown_card.rs)

## Usage

Create the card with an id and the experiment's name, add the metrics, then
the variants with one value per metric in the same order. The first variant
is the control unless another is marked with `control`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::variant_comparison_card::{
    ComparisonMetric, ComparisonVariant, VariantComparisonCard,
};

fn checkout_test() -> impl IntoElement {
    VariantComparisonCard::new("checkout-test", "One-page checkout")
        .status("Running", Tone::Info)
        .note("Day 6 of 14")
        .metric(ComparisonMetric::new("Orders").format(|v| format!("{v:.1}%")))
        .metric(ComparisonMetric::new("Basket").format(|v| format!("£{v:.2}")))
        .variant(
            ComparisonVariant::new("steps", "A", "Three steps")
                .values([4.2, 38.10])
                .sample(5_120),
        )
        .variant(
            ComparisonVariant::new("single", "B", "Single page")
                .values([4.9, 37.40])
                .sample(5_087)
                .certainty([94., 40.]),
        )
}
```

## Examples

### A metric where less is better

For a metric such as time to answer, mark it `lower_is_better`. A drop is
still written as a drop, but shown in the good colour and counted as the
lead.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::variant_comparison_card::{
    ComparisonMetric, ComparisonVariant, VariantComparisonCard,
};

fn faster_replies() -> impl IntoElement {
    VariantComparisonCard::new("reply-time", "Shorter support prompt")
        .metric(
            ComparisonMetric::new("Time to answer")
                .format(|secs| format!("{secs:.1} s"))
                .lower_is_better(true),
        )
        .variant(ComparisonVariant::new("long", "A", "Current prompt").values([8.4]))
        .variant(ComparisonVariant::new("short", "B", "Trimmed prompt").values([6.1]))
}
```

### Keeping the picked winner

Pass `picked` and handle `on_pick` to keep the choice in your state; the
card then shows exactly what you pass. `on_action` adds a button to the
last row once something is picked.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::variant_comparison_card::{
    ComparisonMetric, ComparisonVariant, VariantComparisonCard,
};

struct PricingTrial {
    winner: Option<SharedString>,
}

impl Render for PricingTrial {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        VariantComparisonCard::new("annual-price", "Annual plan price")
            .metric(ComparisonMetric::new("Upgrades").format(|v| format!("{v:.1}%")))
            .variant(ComparisonVariant::new("p90", "A", "£90 a year").values([3.1]))
            .variant(ComparisonVariant::new("p84", "B", "£84 a year").values([3.8]))
            .picked(self.winner.clone())
            .on_pick(move |id, _, cx| {
                let id = id.cloned();
                view.update(cx, |this, cx| {
                    this.winner = id;
                    cx.notify();
                })
            })
            .action_label("Roll out")
            .on_action(|id, _, _| println!("ship price {id}"))
    }
}
```

## API reference

### VariantComparisonCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `VariantComparisonCard::new` | `(impl Into<ElementId>, impl Into<SharedString>)` | closed | A card for an experiment. |
| `variant` | `ComparisonVariant` | none | Adds a variant; up to five read well. |
| `metric` | `ComparisonMetric` | none | Adds a metric; with more than one, a switch shows over the variants. |
| `selected_metric` | `usize` | none | The metric shown, by position, when you keep track. |
| `default_metric` | `usize` | `0` | The metric shown first when the card keeps track. |
| `on_metric_change` | `Fn(usize, &mut Window, &mut App)` | none | Called with the new metric's position. |
| `picked` | `Option<SharedString>` | none | The picked variant, by id, when you keep track. |
| `default_picked` | `impl Into<SharedString>` | none | The variant picked first when the card keeps track. |
| `on_pick` | `Fn(Option<&SharedString>, &mut Window, &mut App)` | none | Called with the picked id, or `None` when the pick is taken back. |
| `status` | `(impl Into<SharedString>, Tone)` | none | The tag under the title, in a `Tone` from `common`. |
| `note` | `impl Into<SharedString>` | none | A short line beside the status, such as "Day 9 of 14". |
| `hint` | `impl Into<SharedString>` | a prompt to pick | The last line while nothing is pointed at or picked. |
| `on_action` | `Fn(&SharedString, &mut Window, &mut App)` | none | Shows a button once a variant is picked, called with its id. |
| `action_label` | `impl Into<SharedString>` | "Go with" and the key | The button's label. |
| `default_open` | `bool` | `false` | Starts with the comparison open. |

## More API reference

### ComparisonVariant and ComparisonMetric

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ComparisonVariant::new` | `(id, key, name)` | none | A variant; `key` is the short letter on its badge. |
| `values` | `IntoIterator<Item = f64>` | none | One value per metric, in the metrics' order. |
| `control` | `bool` | the first variant | The one the others are measured against. |
| `sample` | `u64` | none | How many were in its sample. |
| `certainty` | `IntoIterator<Item = f32>` | none | How sure the result is per metric, in percent; shown as given. |
| `color` | `impl Into<Hsla>` | grey control, chart colours | The variant's colour. |
| `ComparisonMetric::new` | `impl Into<SharedString>` | one decimal | A metric where more is better. |
| `format` | `Fn(f64) -> String` | one decimal | How its values are written. |
| `lower_is_better` | `bool` | `false` | Counts a drop as the better result. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Enter` or `Space` | On the card's head: opens or closes it |
| `Tab` | Visits the metric tabs first, then every variant, then the button |
| `Enter` or `Space` | On a variant: picks it, or takes the pick back |
| `Escape` | Closes an open card and puts focus on its head |

## Accessibility

- The head is one button that reports whether the comparison is open
- The metric switch is a tab list named "Measure", with the shown metric
  selected
- Each variant reports whether it is picked, and is described by its key,
  name, value and change against the control
- The small chart in the head is decoration; everything it shows is in the
  rows

## Motion

- The head stays put and the comparison unfolds below it
- Pointing at a variant brings its column forward in the chart and fades
  the others, and the last line describes it
- Once chosen, the winner's letter becomes a check mark and the action
  button appears at the bottom

## Responsive behavior

- The card fills its container up to 360 pixels
- Colours come from the active theme, so light and dark follow the app

## Implementation notes

- Every change is relative to the baseline, which is the variant flagged
  `control` or else the first one. A metric with `lower_is_better` still
  prints a fall as negative, yet colours it green and treats it as winning
- Give plain numbers and leave their wording to the metric's `format`
- The card works out no statistics: pass the certainty your analysis gives

## Related

- [`VariantComparisonCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/variant_comparison_card.rs):
  the source of this component
- [`ProjectSummaryCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/project_summary_card.rs):
  a project in two lines that unfolds into its details
- [`TotalBreakdownCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/total_breakdown_card.rs):
  a total split into its parts
- [`MetricTrendCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/metric_trend_card.rs):
  one figure with its trend
