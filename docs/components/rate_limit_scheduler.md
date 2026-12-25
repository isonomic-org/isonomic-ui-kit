# Rate limit scheduler

Calls your agents have queued, laid out against the rate limits they share.
Each limit is a budget per window; the queue spends it in order, and a call
that does not fit waits for the next window. A timeline and a list show when
every call will go, and the owner can pause a limit, reorder the queue or
drop a call. The component works the timing out; it never sends anything.

## When to use

- Agent work, batch jobs or scheduled calls that draw on one or more
  provider limits, such as requests per minute
- Explaining why a call is waiting: which limit is spent, when it resets and
  what is ahead of it in the queue
- An operations page where people hold a limit back or move urgent work to
  the front and watch the start times shift

## When not to use

- Watching every request as it happens; a metrics chart suits that better,
  while this shows the queue ahead
- Only reporting what is left of each limit; use the compact
  `RateLimitCard` described further down
- Hundreds of queued calls; the list gets long, so group calls per agent or
  per job first

## Usage

Describe each limit with what is spent and when it resets, list the queued
calls in order, and keep both in your own view so the callbacks can change
them.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::rate_limit_scheduler::{QueuedCall, RateLimit, RateLimitScheduler};

struct Outbox {
    limits: Vec<RateLimit>,
    calls: Vec<QueuedCall>,
}

impl Outbox {
    fn new() -> Self {
        Self {
            limits: vec![
                RateLimit::new("crm", "CRM", 5, 60).spent(3, 25),
                RateLimit::new("sms", "Text messages", 2, 120).spent(2, 70),
            ],
            calls: vec![
                QueuedCall::new("a1", "Update 40 contacts", "crm").cost(2),
                QueuedCall::new("a2", "Text the courier", "sms").source("Dispatch"),
                QueuedCall::new("a3", "Log the call notes", "crm").source("Support"),
            ],
        }
    }
}

impl Render for Outbox {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        RateLimitScheduler::new("outbox", self.limits.clone(), self.calls.clone())
            .title("Outgoing calls")
            .on_drop(move |id, _window, cx| {
                view.update(cx, |this, cx| {
                    this.calls.retain(|call| &call.id != id);
                    cx.notify();
                })
            })
    }
}
```

## Examples

### Refilling buckets and retries

`RateLimit::bucket` describes a limit that holds up to its capacity and
gains a little back every second, so a call only waits until enough has
come in. A call that the service turned away carries a retry countdown,
drawn as a draining bar, and `on_retry_now` adds a button to try at once.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::rate_limit_scheduler::{QueuedCall, RateLimit, RateLimitScheduler};

fn model_queue() -> impl IntoElement {
    let limits = vec![
        RateLimit::bucket("asks", "Model requests", 10, 0.25).spent(9, 0),
        RateLimit::bucket("ktok", "Tokens (thousands)", 60, 3.).spent(35, 0),
    ];
    let calls = vec![
        QueuedCall::new("m1", "Tag new tickets", "asks").retry(6, 20, 2),
        QueuedCall::new("m2", "Write the weekly digest", "ktok").cost(24),
        QueuedCall::new("m3", "Answer a return question", "asks").source("Inbox"),
    ];
    RateLimitScheduler::new("model-queue", limits, calls)
        .title("Model calls")
        .horizon(90)
        .on_retry_now(|id, _window, _cx| println!("retry {id} now"))
}
```

### Holding a limit back and reordering

`on_pause` reports a limit being paused or resumed, and `on_move` a call
going one place up (`true`) or down. Apply both to your own state; calls on
a paused limit read as held.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::rate_limit_scheduler::{QueuedCall, RateLimit, RateLimitScheduler};

struct Payouts {
    limits: Vec<RateLimit>,
    calls: Vec<QueuedCall>,
}

impl Render for Payouts {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pause = cx.entity();
        let reorder = cx.entity();
        RateLimitScheduler::new("payouts", self.limits.clone(), self.calls.clone())
            .on_pause(move |id, paused, _window, cx| {
                pause.update(cx, |this, cx| {
                    for limit in this.limits.iter_mut().filter(|limit| &limit.id == id) {
                        limit.paused = paused;
                    }
                    cx.notify();
                })
            })
            .on_move(move |id, up, _window, cx| {
                reorder.update(cx, |this, cx| {
                    let Some(at) = this.calls.iter().position(|call| &call.id == id) else {
                        return;
                    };
                    let to = if up { at.checked_sub(1) } else { Some(at + 1) };
                    if let Some(to) = to.filter(|to| *to < this.calls.len()) {
                        this.calls.swap(at, to);
                    }
                    cx.notify();
                })
            })
    }
}
```

### Working out the timing yourself

`schedule` is the same planner the component draws with. Call it from your
own code to decide what to send next, so the screen and the sender agree.

```rust
use isonomic_ui_extra::rate_limit_scheduler::{
    CallTiming, QueuedCall, RateLimit, schedule, wait_words,
};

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
| `new` | `(impl Into<ElementId>, Vec<RateLimit>, Vec<QueuedCall>)` | none | An id, the limits, and the calls in queue order. |
| `title` | `impl Into<SharedString>` | `"Queued calls"` | The heading of the card. |
| `horizon` | `u32` | `180` | How many seconds ahead the timeline reaches; at least 30. |
| `on_pause` | `Fn(&SharedString, bool, &mut Window, &mut App)` | none | Called with a limit's id and `true` to pause it or `false` to resume. |
| `on_move` | `Fn(&SharedString, bool, &mut Window, &mut App)` | none | Called with a call's id and `true` for one place up, `false` for down. |
| `on_drop` | `Fn(&SharedString, &mut Window, &mut App)` | none | Called with the id of a call to take out of the queue. |
| `on_retry_now` | `Fn(&SharedString, &mut Window, &mut App)` | none | Shows Retry now on calls waiting to retry and reports which was pressed. |
| `RateLimit::new` | `(id, name, limit: u32, window_secs: u32)` | nothing spent | A fixed window that resets all at once. |
| `RateLimit::bucket` | `(id, name, capacity: u32, per_sec: f32)` | full | A bucket that refills a little every second. |
| `RateLimit::spent` | `(used: u32, resets_in: u32)` | `0`, a whole window | What is used so far and the seconds until the reset. |
| `RateLimit::paused` | `bool` | `false` | Holds every call on this limit back. |
| `QueuedCall::new` | `(id, label, limit id)` | costs one | A call waiting for room under the named limit. |
| `QueuedCall::cost` | `u32` | `1` | How much of the budget it uses. |
| `QueuedCall::source` | `impl Into<SharedString>` | none | Who asked for it, shown beside the limit name. |
| `QueuedCall::retry` | `(in_secs: u32, of_secs: u32, attempt: u32)` | none | It was turned away and tries again; `attempt` counts from 2. |

The scheduler implements `Styled`, so width and margins work as on any
element. The module also exports the helpers it writes its words with:
`wait_words`, `retry_words`, `refill_words` and `bucket_full_in`.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through each limit's pause button and each queued call with its buttons |
| `Alt` + `Up` / `Down` | On a call: moves it one place up or down the queue |
| `Delete` / `Backspace` | On a call: drops it |
| `R` | On a call waiting to retry: retries it now |

## Accessibility

- Each queued call is a row named with its label, its limit and when it
  goes, so a screen reader hears the whole line at once
- Every icon button says what it does to which call, such as "Move Update
  40 contacts up" or "Drop Text the courier"
- Pause and resume buttons name the limit they act on
- Status is never colour alone: each call also carries words such as Now,
  Held, Retrying or Won't fit

## Motion

- Bucket levels and retry bars ease to their new length as your view
  passes new numbers each second
- On the compact card, the throttled block opens and fades in when calls
  are turned away, and folds away when the limits are healthy again
- Under the system's reduced motion setting the bars jump to their value

## Responsive behavior

- Fills the width it is given; names and labels end in an ellipsis rather
  than wrapping
- Colours, type, radius and shadows come from the active theme, light or
  dark, and each limit keeps one colour so its calls match it on the
  timeline

## Notes

- The component holds no clock. Tick a timer in your view, lower
  `resets_in` and the retry countdowns, refill `used` for buckets, and
  pass the new values in
- Read the limits from your provider's rate limit headers after each
  response, and the queue from your own client
- A call naming a limit that is not in the list reads as one that can never
  fit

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
