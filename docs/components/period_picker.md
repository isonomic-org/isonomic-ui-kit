# Period picker

Picks a span of days on two months shown side by side, or one of the
reporting periods people reach for most. The first click sets the start and
the second the end; in between, the span follows the pointer as a preview.
Presets cover the periods bookkeeping runs on, and the length of the span is
written out underneath.

## When to use

- Reports, analytics and dashboards where people move between periods such
  as this month, last quarter or the year so far
- Filters for invoices, bookings or logs that need a first and a last day

## When not to use

- One date on its own, such as a due date: a date field or a single
  calendar is quicker
- Spans of many years: two months at a time is slow to page through, so let
  people type the dates

## Usage

Days are plain `Ymd` tuples, `(year, month, day)`, and the picker needs
today's date to place the presets and mark today. Your view keeps the span,
the day under the pointer and the first month shown, and updates them from
the three callbacks.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::period_picker::{PeriodPicker, Ymd};

struct ReportPeriod {
    today: Ymd,
    start: Option<Ymd>,
    end: Option<Ymd>,
    hover: Option<Ymd>,
    first: (i32, u32),
}

impl Render for ReportPeriod {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (on_span, on_hover, on_month) = (cx.entity(), cx.entity(), cx.entity());
        PeriodPicker::new("report-period", self.today)
            .first_month(self.first.0, self.first.1)
            .span(self.start, self.end)
            .hover(self.hover)
            .on_span(move |start, end, _, cx| {
                on_span.update(cx, |this, cx| {
                    this.start = start;
                    this.end = end;
                    cx.notify();
                })
            })
            .on_hover(move |day, _, cx| {
                on_hover.update(cx, |this, cx| {
                    this.hover = day;
                    cx.notify();
                })
            })
            .on_month(move |step, _, cx| {
                on_month.update(cx, |this, cx| {
                    let months = this.first.0 * 12 + this.first.1 as i32 - 1 + step;
                    this.first = (months.div_euclid(12), months.rem_euclid(12) as u32 + 1);
                    cx.notify();
                })
            })
    }
}
```

`on_span` runs with the start alone after the first click and with both
ends after the second, and also when a preset is pressed. `on_month` runs
with `-1` or `1` from the arrows.

## Examples

### Starting on a chosen period

Without `first_month` the picker shows last month and this month. Open it on
the period being edited, and seed the span from it:

```rust
use isonomic_ui::*;
use isonomic_ui_extra::period_picker::{PeriodPicker, Ymd};

fn first_quarter(today: Ymd) -> impl IntoElement {
    PeriodPicker::new("q1-period", today)
        .first_month(2026, 2)
        .span(Some((2026, 1, 1)), Some((2026, 3, 31)))
}
```

### Using the presets elsewhere

The presets are public, so a toolbar or a summary can offer the same
periods. `span_words` writes a span the way the picker does.

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::period_picker::{Ymd, presets, span_words};

fn preset_list(today: Ymd) -> impl IntoElement {
    v_flex().gap_1().children(
        presets(today)
            .into_iter()
            .map(|(label, start, end)| format!("{label}: {}", span_words(start, end))),
    )
}
```

For 14 April 2026, "Last month" reads "1 Mar – 31 Mar 2026, 31 days".

## API reference

### PeriodPicker

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, Ymd)` | last month and this month | Creates the picker for a given today. |
| `span` | `(Option<Ymd>, Option<Ymd>)` | none | The picked span; an end without a start is ignored. |
| `hover` | `Option<Ymd>` | none | The day under the pointer, previewed as the end while it is open. |
| `first_month` | `(i32, u32)` | last month | The year and month shown on the left. |
| `on_span` | `Fn(Option<Ymd>, Option<Ymd>, &mut Window, &mut App)` | none | Called with the new start, and the end once there is one. |
| `on_hover` | `Fn(Option<Ymd>, &mut Window, &mut App)` | none | Called as the pointer moves over days. |
| `on_month` | `Fn(i32, &mut Window, &mut App)` | none | Called with `-1` or `1` from the month arrows. |
| `on_skip` | `Fn(&mut Window, &mut App)` | none | Offers Skip under the months, run when it or Escape is pressed. |
| `unanswered` | `Option<Unanswered>` | `None` | `Skipped` or `MovedOn` (the person sent a new message instead): the picker says so and takes no input. |
| `Styled` methods | GPUI styles | none | Margin and other styles of the panel. |
| `answered` | `bool` | `false` | Freezes the picker on its span as the answer given: the span in words, marked answered, with no months to press. Needs both ends of the span. |

### Helpers

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `presets` | `fn(Ymd) -> Vec<(&str, Ymd, Ymd)>` | none | This month, last month, this quarter, last quarter, year to date, last 30 days. |
| `span_words` | `fn(Ymd, Ymd) -> String` | none | A span in short words with its length in days. |
| `day_number` / `from_day_number` | `Ymd` / `i64` | none | Days since 1 January 1970, and back. |

## Keyboard interactions

| Key | What it does |
| --- | --- |
| `Tab` | Moves between the presets and the month arrows. |
| `Enter` or `Space` | Presses the preset or arrow in focus. |
| `Escape` | With `on_skip`, skips. |

Days are picked with the pointer.

## Accessibility

- Each day is a grid cell named by its full date, such as "14 April 2026",
  and the days inside the span are marked as selected
- The month arrows are named "Earlier months" and "Later months"
- The line under the months says what to do next, "Pick the first day, or a
  period", and then the span and its length

## Motion

- Days fade a light fill in and out as the pointer passes over them
- After the first click the band stretches to whichever day the pointer
  is on, until the second click
- The two ends are solid chips in the primary colour with a light band
  between them, and today is outlined

## Responsive behavior

- The panel wraps: when there is not room for the presets and both months
  in one row, they move onto the next line
- Weeks start on Monday
- Colours come from the active theme, so light and dark themes need no extra
  work

## Related

- [Calendar](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/time/calendar.rs):
  the kit's general month grid, for single days and ranges
- [Source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/period_picker.rs)
  of the period picker
