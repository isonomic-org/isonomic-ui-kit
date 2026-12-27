# Rate limit scheduler

A forecast of token use against a per-minute limit, over the day's planned
agent runs. The chart shows what has been used so far, the forecast for
every run from now on, the picked run on its own and the limit, with a
callout at the peak. Under the chart each run is a row with a bar for when
it goes, and Spread out moves the runs that haven't started so their peaks
don't stack up. The component works the timing out; it never runs anything.

## When to use

- A day of agent runs, batch jobs or reports that share one tokens per
  minute limit, where it matters when each one starts
- Explaining why the afternoon is tight: which runs overlap, how high the
  combined peak climbs and when
- A planning page where people move runs by half an hour, or let Spread
  out place them, and watch the peak fall under the limit

## When not to use

- Watching every request as it happens; a metrics chart suits that better,
  while this shows the day ahead
- Only reporting what is left of each limit; use the compact
  `RateLimitCard` described further down
- Hundreds of runs; the rows get long, so group runs per agent or per job
  first

## Usage

Give the limit in thousands of tokens a minute and the day's runs, each
with its start and length in minutes and its busiest rate. Keep the runs
and the pick in your own view so the callbacks can change them.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::rate_limit_scheduler::{RateLimitScheduler, ScheduledRun};

struct Planner {
    runs: Vec<ScheduledRun>,
    picked: Option<SharedString>,
}

impl Planner {
    fn new() -> Self {
        Self {
            runs: vec![
                ScheduledRun::new("triage", "Inbox triage", 9 * 60, 120, 46).running(true),
                ScheduledRun::new("research", "Lead research", 11 * 60 + 30, 420, 82),
                ScheduledRun::new("report", "Report writer", 15 * 60 + 30, 300, 74),
            ],
            picked: None,
        }
    }
}

impl Render for Planner {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pick = cx.entity();
        let shift = cx.entity();
        RateLimitScheduler::new("planner", 120, self.runs.clone())
            .title("Today's runs")
            .now(10 * 60 + 30)
            .picked(self.picked.clone())
            .on_pick(move |id, _window, cx| {
                pick.update(cx, |this, cx| {
                    this.picked = id.cloned();
                    cx.notify();
                })
            })
            .on_shift(move |id, start, _window, cx| {
                shift.update(cx, |this, cx| {
                    if let Some(run) = this.runs.iter_mut().find(|run| &run.id == id) {
                        run.start = start;
                    }
                    cx.notify();
                })
            })
    }
}
```

## Examples

### History, markers and pace

`history` draws what was used before now, as points of minutes and
thousands of tokens a minute. `marker` labels a time on the chart, such as
a nightly batch, and `pace` says how far today runs above or below plan, so
a line under the chart forecasts the peak at that pace.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::rate_limit_scheduler::{RateLimitScheduler, ScheduledRun};

fn busy_day(runs: Vec<ScheduledRun>) -> impl IntoElement {
    RateLimitScheduler::new("busy-day", 120, runs)
        .span(8 * 60, 26 * 60)
        .now(10 * 60 + 30)
        .history(vec![(480, 0), (540, 30), (570, 32), (600, 22), (630, 14)])
        .marker(23 * 60, "Nightly batch")
        .pace(12)
}
```

### Spreading runs out and adding one

`on_spread` shows Spread out and hands you the runs already moved apart;
keep them as they are. `on_add` shows Add run under the rows; plan the new
run in your own state.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::rate_limit_scheduler::{RateLimitScheduler, ScheduledRun};

struct Planner {
    runs: Vec<ScheduledRun>,
    added: u32,
}

impl Render for Planner {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spread = cx.entity();
        let add = cx.entity();
        RateLimitScheduler::new("planner", 120, self.runs.clone())
            .on_spread(move |runs, _window, cx| {
                spread.update(cx, |this, cx| {
                    this.runs = runs;
                    cx.notify();
                })
            })
            .on_add(move |_window, cx| {
                add.update(cx, |this, cx| {
                    this.added += 1;
                    this.runs.push(ScheduledRun::new(
                        format!("added-{}", this.added),
                        format!("New run {}", this.added),
                        20 * 60,
                        180,
                        40,
                    ));
                    cx.notify();
                })
            })
    }
}
```

### Working out the timing yourself

`peak` and `spread_out` are the same planning the component draws with.
Call them from your own code to decide when to start runs, so the screen
and the runner agree. `schedule` does the same for a queue of calls under
`RateLimit` budgets, which the compact card below shows.

```rust
use isonomic_ui_extra::rate_limit_scheduler::{
    CallTiming, QueuedCall, RateLimit, ScheduledRun, clock, peak, schedule, spread_out,
    tokens_words, wait_words,
};

fn plan_the_day(runs: &[ScheduledRun]) -> Vec<String> {
    let moved = spread_out(runs, 120, 29 * 60);
    let (at, k) = peak(&moved, 6 * 60, 29 * 60);
    let mut lines = vec![format!("Peak {} at {}", tokens_words(k), clock(at))];
    lines.extend(
        moved
            .iter()
            .map(|run| format!("{} starts {}", run.name, clock(run.start))),
    );
    lines
}

fn next_to_send(limits: &[RateLimit], calls: &[QueuedCall]) -> Vec<String> {
    schedule(limits, calls)
        .iter()
        .zip(calls)
        .map(|(timing, call)| match timing {
            CallTiming::At(secs) => format!("{} goes {}", call.label, wait_words(*secs)),
            CallTiming::Held => format!("{} is held", call.label),
            CallTiming::Never => format!("{} can never fit", call.label),
        })
        .collect()
}
```

## API reference

### RateLimitScheduler

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, limit_k: u32, Vec<ScheduledRun>)` | none | An id, the limit in thousands of tokens a minute, and the day's runs. |
| `title` | `impl Into<SharedString>` | `"Rate limit"` | The heading of the card. |
| `span` | `(from: u32, to: u32)` | `06:00` to `05:00` the next day | The stretch of time shown, in minutes after midnight; `to` may pass midnight. |
| `now` | `u32` | the start of the span | The time now, in minutes after midnight. |
| `history` | `Vec<(u32, u32)>` | empty | What was used before now: minutes and thousands of tokens a minute. |
| `marker` | `(minute: u32, label)` | none | Marks a time on the chart; call it once per marker. |
| `picked` | `Option<impl Into<SharedString>>` | `None` | The picked run: its own curve on the chart and its row lit. |
| `pace` | `i32` | none | Percent above (or below) plan today, to forecast the peak at that pace. |
| `on_pick` | `Fn(Option<&SharedString>, &mut Window, &mut App)` | none | Called with a run's id when it is picked, or `None` when the pick is cleared. |
| `on_shift` | `Fn(&SharedString, u32, &mut Window, &mut App)` | none | Called with a run's id and its new start when it is moved. |
| `on_spread` | `Fn(Vec<ScheduledRun>, &mut Window, &mut App)` | none | Shows Spread out and passes the runs moved apart. |
| `on_add` | `Fn(&mut Window, &mut App)` | none | Shows Add run and reports a press. |
| `ScheduledRun::new` | `(id, name, start: u32, length: u32, peak_k: u32)` | not running | A run starting at a minute after midnight, lasting `length` minutes (at least 10), peaking at `peak_k` thousand tokens a minute. |
| `ScheduledRun::running` | `bool` | `false` | Marks the run as already going; it stays put. |

The scheduler implements `Styled`, so width and margins work as on any
element. The module also exports the planning it draws with: `rate_at`
and `ScheduledRun::rate_at` for the rate at a minute, `ScheduledRun::tokens_k`,
`peak`, `spread_out`, and the words `clock` and `tokens_words`. For the
call queue it keeps `RateLimit`, `QueuedCall`, `schedule`, `wait_words`,
`retry_words`, `refill_words` and `bucket_full_in`.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves to the chart, each run's row, Spread out and Add run |
| `Left` / `Right` | On the chart: moves a reading cursor by half an hour. On the picked run: moves it half an hour earlier or later |
| `Home` / `End` | On the chart: moves the cursor to the start or end of the span |
| `Enter` / `Space` | On a run: picks it, or clears the pick |
| `Escape` | Clears the chart's cursor, then the pick |

## Accessibility

- The chart is an image named with the limit and the callout's reading,
  such as "Peak 91k · 16:24", so a screen reader hears the peak or the
  cursor's value
- Each run is a button named with its name, when it starts or that it is
  running, and its peak, and it reads as selected while picked
- The status chip says Under limit or Over limit in words with the peak's
  share, so status is never colour alone

## Motion

- The chart, the callout and the bars redraw at once when runs move;
  nothing animates, so reduced motion needs no special case
- On the compact card, the throttled block opens and fades in when calls
  are turned away, and folds away when the limits are healthy again

## Responsive behavior

- Fills the width it is given; run names end in an ellipsis rather than
  wrapping, and the chart stretches beside a fixed names column
- Colours, type, radius and shadows come from the active theme, light or
  dark, and each run keeps one colour so its row matches it

## Notes

- The component holds no clock. Move `now` forward from a timer in your
  view and add the new readings to `history`
- Runs that are already going are never moved, by Spread out or the keys
- Spread out places each planned run, in start order, at the first half
  hour from its start where the peak so far stays under four fifths of the
  limit, or else wherever the peak is lowest

## Related

- Run schedule board: planned agent runs on a week of sessions, each with
  its own allowance
- Cost breakdown waterfall: where the money and tokens of one run went
- Usage meter: plan usage against its limits

## Overview

Two ways to show the same limits. The scheduler lays the queue against them
in time; `RateLimitCard` is a compact card with one striped level per limit,
what is left and when it resets, and a throttled block with a retry
countdown and the calls held back.

## Usage with your data

Fill the card from the limits your provider reports. While it is turning
calls away, pass the seconds left with `retry_after` on every tick; Retry
now unlocks when the wait is over.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::rate_limit_scheduler::{QueuedCall, RateLimit, RateLimitCard};

struct Headers {
    requests_left: u32,
    tokens_left: u32,
    resets_in: u32,
}

fn limits_card(
    headers: &Headers,
    waiting: Vec<QueuedCall>,
    retry_in: Option<u32>,
) -> RateLimitCard {
    let card = RateLimitCard::new(
        "limits",
        vec![
            RateLimit::new("req", "Requests", 60, 60)
                .spent(60 - headers.requests_left.min(60), headers.resets_in),
            RateLimit::new("tok", "Tokens", 200_000, 60).spent(
                200_000 - headers.tokens_left.min(200_000),
                headers.resets_in,
            ),
        ],
    )
    .model("writer-medium \u{b7} Team plan")
    .queued(waiting)
    .on_retry(|_window, _cx| println!("flush the queue"));
    match retry_in {
        Some(secs) => card.retry_after(secs, 10),
        None => card,
    }
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `RateLimitCard::new` | `(impl Into<ElementId>, Vec<RateLimit>)` | none | One level per limit; each limit's `used` and `resets_in` say what is spent and when it is back. |
| `title` | `impl Into<SharedString>` | `"Rate limits"` | The heading of the card. |
| `model` | `impl Into<SharedString>` | none | The model and plan, in a monospaced line under the heading. |
| `queued` | `Vec<QueuedCall>` | empty | Calls your client is holding back, oldest first. |
| `retry_after` | `(in_secs: u32, of_secs: u32)` | none | The service turned calls away; pass it again as it counts down. |
| `on_retry` | `Fn(&mut Window, &mut App)` | none | Called by Retry now, which is enabled once the wait has run out. |

A limit with nothing left also opens the throttled block. The card
implements `Styled`, and its helpers are exported too: `bucket_count`
writes counts in a few characters (`"4,000"`, `"12k"`, `"1.2M"`),
`per_window` writes the unit (`"/ min"`), `bucket_level` returns a
`BucketLevel` of `Fine`, `Low` or `Empty`, and `bucket_words` is what a
level says to a screen reader.

Source: [`rate_limit_scheduler.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/rate_limit_scheduler.rs)
