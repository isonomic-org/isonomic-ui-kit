# Total breakdown card

One total and the parts it is made of, in a small card for a dashboard: the
total with its change against the last period, a single bar split by part,
and the parts ranked by size with their share. Pointing at a part puts its
own figure in place of the total. An optional period switch lets people
flip between periods; the bar keeps every part in the order you gave it, so
a part holds its place and colour from one period to the next while the
list re-ranks.

## When to use

- A figure and what makes it up: sales split by channel, use split by
  feature, tokens split by model, support load split by topic
- Dashboards with little room per card, where a complete chart would be
  more than the question needs
- When people switch between periods and should see which parts moved

## When not to use

- Change over time: a line chart shows that, while this card compares the
  parts of a single total
- More than about seven parts: merge the minor ones into a single "Other"
  part before passing them in
- Several measures and ways of slicing them: use a full chart with its own
  controls

## Usage

Add the parts of the period on show with raw values, and offer the periods
by id and label. When another period is picked, `on_period_change` reports
its id: render the card again with that period's parts and change.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::total_breakdown_card::{BreakdownPart, TotalBreakdownCard};

struct TokenUse {
    period: SharedString,
}

impl TokenUse {
    fn parts(&self) -> (Vec<BreakdownPart>, f32) {
        if self.period.as_ref() == "week" {
            let parts = vec![
                BreakdownPart::new("Planner", 412_000.),
                BreakdownPart::new("Coder", 958_000.),
                BreakdownPart::new("Reviewer", 233_000.),
            ];
            (parts, 8.5)
        } else {
            let parts = vec![
                BreakdownPart::new("Planner", 1_610_000.),
                BreakdownPart::new("Coder", 3_870_000.),
                BreakdownPart::new("Reviewer", 1_020_000.),
            ];
            (parts, -2.0)
        }
    }
}

impl Render for TokenUse {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let (parts, change) = self.parts();
        parts
            .into_iter()
            .fold(
                TotalBreakdownCard::new("token-use", "Tokens by agent"),
                TotalBreakdownCard::part,
            )
            .period("week", "7 days")
            .period("month", "30 days")
            .selected_period(self.period.clone())
            .change(change)
            .on_period_change(move |id, _, cx| {
                let id = id.clone();
                view.update(cx, |this, cx| {
                    this.period = id;
                    cx.notify();
                })
            })
    }
}
```

Keep the parts in the same order in every period. The list ranks them by
value on its own; the bar and the colours follow the order you gave.

## Examples

### Without a period switch

Leave out `period` and the card shows one total with no switch.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::total_breakdown_card::{BreakdownPart, TotalBreakdownCard};

fn open_tickets() -> impl IntoElement {
    TotalBreakdownCard::new("open-tickets", "Open tickets")
        .part(BreakdownPart::new("Billing", 48.))
        .part(BreakdownPart::new("Login", 31.))
        .part(BreakdownPart::new("Shipping", 22.))
        .part(BreakdownPart::new("Other", 9.))
        .total_label("Open now")
}
```

### Own colors and last row

Without colours, parts take the accent at falling strengths and then grey.
Give a part its own colour with `color`, write the figures with `format`
and replace the last line, which names the biggest part by default, with
`footer`, or drop it with `without_footer`.

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::*;
use isonomic_ui_extra::total_breakdown_card::{BreakdownPart, TotalBreakdownCard};

fn revenue_by_channel(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    TotalBreakdownCard::new("revenue-channels", "Revenue by channel")
        .part(BreakdownPart::new("Web shop", 48_200.).color(theme.blue))
        .part(BreakdownPart::new("Marketplaces", 21_750.).color(theme.yellow))
        .part(BreakdownPart::new("Wholesale", 9_400.).color(theme.green))
        .format(|value| format!("€{:.1}k", value / 1000.))
        .change(12.4)
        .footer("Wholesale invoices arrive on the 5th")
}
```

## API reference

### TotalBreakdownCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, impl Into<SharedString>)` | no parts | Creates the card with its heading. |
| `part` | `BreakdownPart` | none | Adds a part; up to seven read well. |
| `period` | `(impl Into<SharedString>, impl Into<SharedString>)` | no switch | Offers a period by id and label. |
| `selected_period` | `impl Into<SharedString>` | the first period | The period the numbers belong to. |
| `on_period_change` | `Fn(&SharedString, &mut Window, &mut App)` | none | Called with the id of a newly picked period. |
| `change` | `f32` | none | The change against the period before, in percent, as a green or red tag. |
| `format` | `Fn(f64) -> String` | whole numbers, grouped thousands | Writes the total, the rows and the part pointed at. |
| `total_label` | `impl Into<SharedString>` | `"Total"` | The line under the big number while no part is pointed at. |
| `footer` | `impl Into<SharedString>` | "Biggest share:" and the part | Replaces the card's last line. |
| `without_footer` | none | footer shown | Leaves the last line out. |
| `Styled` methods | GPUI styles | none | Width, margin and other styles of the card. |

### BreakdownPart

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<SharedString>, f64)` | none | A part's label and raw value. |
| `color` | `impl Into<Hsla>` | accent tints, then grey | The part's colour in the bar and its row. |

## Keyboard interactions

| Key | What it does |
| --- | --- |
| `Tab` | Moves through the period options and the parts' rows |
| Arrow keys | On the period switch, move to the next or previous period and pick it |
| `Up` / `Down` | On the rows, move between the parts, which show in the headline |
| `Home` / `End` | Go to the first or last period or row |
| `Enter` or `Space` | On a row, keep that part in the headline, or let it go |

## Accessibility

- The card is a group named in one sentence with the title, the total and
  the change, such as "Tokens by agent: Total 1,603,000, up 8.5%"
- The periods are radio buttons, with the chosen one marked as selected
- The parts are a list, and each row is read with its value and share, such
  as "Coder: 958,000, 60% of the total"
- The bar only repeats what the list says

## Motion

- Pointing at a part, in its row or in the bar, tints its row and puts its figure and name in place of
  the total; moving away brings the total back
- Changes of period, figures and ranking happen at once, without animation

## Responsive behavior

- The card fills its container up to 360 px wide
- Long part names end in an ellipsis, while values and shares stay whole
- Colours come from the active theme, so light and dark themes need no extra
  work

## Implementation notes

- Keep the same parts in the same order across periods, so each keeps its
  place in the bar and its colour
- Pass raw numbers and do all the writing in `format`, so the total, rows
  and pointed-at figure match

## Related

- [Stat grid](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/stat_grid.rs):
  several headline figures side by side
- [Source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/total_breakdown_card.rs)
  of the total breakdown card

## Guides

- Show what a run or an agent costs where people decide, for example the
  token use per agent beside the run it belongs to
- Pair a total with its parts so a rise can be traced to the part behind it
- Use the same parts and colours on every card that shows the same total,
  so people learn them once
