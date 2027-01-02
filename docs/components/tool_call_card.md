# Tool call card

One tool call made by an assistant, on a single line: the tool's name, a
short summary and where the call stands, with a live timer while it runs,
the time it took once done, or a failure. The line folds open to the
arguments and the result, each laid out, coloured and copyable, and to the
error with a Retry button. `ToolCallGroup` folds all the calls of one turn
into a single line that sums them up.

## When to use

- Tool and function calls in an assistant chat or a run log: what was
  called, with which arguments, and what came back
- Assistants that use several tools in one turn: put them in a
  `ToolCallGroup` so the answer is not lost under a pile of cards
- Views for developers, who copy the precise arguments or output when
  they debug

## When not to use

- Reasoning without any tool calls: use the thinking indicator or the
  reasoning summary
- People who never want to see JSON: show a one-line status and keep the
  details in a log
- Very large payloads: shorten them first, since the card lays out the
  whole text

## Usage

Turn each call your assistant makes into a card, and add the cards of one
turn to a group.

```rust
use std::time::{Duration, Instant};

use isonomic_ui::*;
use isonomic_ui_extra::tool_call_card::{ToolCallCard, ToolCallGroup, ToolCallStatus};

struct Call {
    id: usize,
    tool: &'static str,
    said: &'static str,
    status: ToolCallStatus,
    input: String,
    output: Option<String>,
    failure: Option<String>,
    began: Instant,
    took: Option<Duration>,
}

fn turn(calls: &[Call]) -> impl IntoElement {
    calls
        .iter()
        .fold(ToolCallGroup::new("turn-7"), |group, call| {
            let id = call.id;
            let mut card = ToolCallCard::new(("call", call.id), call.tool, call.status)
                .summary(call.said)
                .arguments(call.input.clone())
                .started_at(call.began)
                .on_retry(move |_window, _cx| println!("run call {id} again"));
            if let Some(output) = &call.output {
                card = card.result(output.clone());
            }
            if let Some(failure) = &call.failure {
                card = card.error(failure.clone());
            }
            if let Some(took) = call.took {
                card = card.duration(took);
            }
            group.call(card)
        })
}
```

## Examples

### A single call with your own icon

```rust
use std::time::Duration;

use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::tool_call_card::{ToolCallCard, ToolCallStatus};

fn weather_lookup() -> impl IntoElement {
    ToolCallCard::new("weather", "weather.forecast", ToolCallStatus::Success)
        .icon(IconName::Sun)
        .summary("Checked the forecast for Lisbon")
        .arguments(r#"{"city": "Lisbon", "days": 3}"#)
        .result(r#"{"high": 24, "low": 16, "rain": "none"}"#)
        .duration(Duration::from_millis(860))
}
```

### A failed call with retry, in a group that starts open

A failed call opens by itself to show its error; `on_retry` adds the
Retry button next to it.

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::tool_call_card::{ToolCallCard, ToolCallGroup, ToolCallStatus};

fn calendar_turn() -> impl IntoElement {
    ToolCallGroup::new("calendar-turn")
        .default_open(true)
        .label("Looked at the team calendar")
        .call(
            ToolCallCard::new("cal-list", "calendar.list", ToolCallStatus::Success)
                .arguments(r#"{"week": "2026-W50"}"#)
                .result(r#"[{"title": "Planning", "day": "Tue"}]"#)
                .duration(Duration::from_millis(240)),
        )
        .call(
            ToolCallCard::new("cal-book", "calendar.book", ToolCallStatus::Failed)
                .arguments(r#"{"room": "Harbour", "day": "Wed"}"#)
                .error("The room is already booked at that time")
                .on_retry(|_window, _cx| println!("try the booking again")),
        )
}
```

## API reference

### ToolCallCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ToolCallCard::new` | `(impl Into<ElementId>, name, ToolCallStatus)` | none | The tool name uses medium body text. The state is `Running` with a spinner and live timer, `Success` with a check and elapsed time, or `Failed`. |
| `summary` | `impl Into<SharedString>` | none | A muted caption beside the name. Long summaries end in an ellipsis. |
| `icon` | `IconName` | `SquareTerminal` | The icon on the left. |
| `arguments` | `impl Into<SharedString>` | none | What the tool was called with. JSON is laid out and coloured, anything else shown as it is; with no arguments the section is left out. |
| `result` | `impl Into<SharedString>` | none | What the tool returned, treated like the arguments. |
| `error` | `impl Into<SharedString>` | none | The error message, shown when the call failed. |
| `started_at` | `Instant` | when the card first ran | Where the live timer counts from. |
| `duration` | `Duration` | the time measured | How long the call took. |
| `default_open` | `bool` | `false` | Starts folded open. |
| `open` | `bool` | none | Controls whether the card is open; pair it with `on_open_change`. |
| `on_open_change` | `Fn(bool, &mut Window, &mut App)` | none | Runs when the line is pressed, with the state it asks for. |
| `open_on_error` | `bool` | `true` | Opens a failed call by itself and shuts it again when the call reruns, as long as nobody opened or closed it manually. |
| `on_retry` | `Fn(&mut Window, &mut App)` | none | Adds a Retry button beside the error message. |
| `result_preview` | `bool` | `false` | Shows the start of the result, and how much came back, on one line under the folded card. |
| `question` | `impl Into<SharedString>` | none | Draws the line as a question the person answered: the question in the body face, wrapping as it needs, with the `summary` under it as the answer in the muted colour. The name gives way; status, time and fold stay. |
| `detail` | `impl IntoElement` | none | An element shown above the result while the card is open, such as a read-only `InlineDiffReview` for a file change or a `TerminalOutput` for a command. |
| `foldable_arguments` | `bool` | off | Lets the arguments fold on their own inside the open card, down to the names of their fields; the value is how they start. |
| `Styled` methods | `StyleRefinement` | | Size and spacing of the card. |

Arguments and results longer than twelve lines are capped, with a Show
all button to see the rest.

### ToolCallGroup

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ToolCallGroup::new` | `impl Into<ElementId>` | none | An empty group, folded shut. Its line shows the calls' icons, their state and the total time. |
| `in_reply` | `bool` | `false` | Uses one 46 px summary across the reply. The leading tool icon, completion mark and elapsed time share the same button that opens the calls. |
| `call` | `ToolCallCard` | none | Adds a call after the others. |
| `label` | `impl Into<SharedString>` | the calls' summaries, else `"Used N tools"` | The line once nothing is running: "Read plans.pdf, searched the web" when each of up to three calls has a summary. |
| `running_label` | `impl Into<SharedString>` | `"Using tools…"` | The shimmering line while any call runs. |
| `duration` | `Duration` | the sum of the calls | The total time. |
| `default_open` | `bool` | `false` | Starts folded open. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the lines, the copy buttons, Show all and Retry |
| `Enter` or `Space` | On a card's or group's line, folds it open or shut |

## Accessibility

- Each line is a button that says whether it is expanded, and is named
  after the tool, its summary, its state and its time
- The arguments' own fold says whether it is open and how many fields it
  holds
- Copy buttons sit beside the arguments and the result
- A failure is shown with an icon and words, not by colour alone

## Motion

- The body folds open and fades in, and the chevron turns
- The status disc fades in when the state changes, and the spinner turns
  while the call runs
- The timer updates ten times a second while running. Folding the group
  preserves each call’s elapsed time, including calls that finish while folded.
- In a group, the line shimmers while any call is running

## Responsive behavior

- The card fills its container; the name and summary end in an ellipsis
  and the status stays on one line
- Each call is one card with a soft shadow
- Colours come from the active theme, so light and dark follow the
  application

## Implementation notes

- Map tool events one to one: `Running` when the call starts, `Success` or
  `Failed` when the result arrives; take `started_at` from the event so the
  timer is exact
- Write the summary in the past tense once done ("Searched the ledger")
  and in the present while running ("Searching the ledger")
- Pass arguments and results as the JSON text you received, and remove
  secrets before they reach the card
- Put every call of one turn in a single `ToolCallGroup`

## Related

- [Thinking indicator](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/thinking_indicator.rs):
  a small working state for a reply that is still being written
- [Reasoning summary](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/reasoning_summary.rs):
  what the assistant thought about, folded into a line
- [Sourced answer](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/sourced_answer.rs):
  an answer with the sources it cites

## Guides

- [Prompt composer](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/prompt_composer.rs)
  and [streamed answer](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/streamed_answer.rs):
  the rest of a chat with an assistant, from writing to reading the reply
- [Tool activity](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/tool_activity.rs):
  a compact running list of what an assistant is doing with its tools
- [Trace timeline](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs):
  when a run grows past a few calls, where its time went
- [Permission prompt](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/permission_prompt.rs):
  asking a person before a tool runs
- [Agent run tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_run_tree.rs):
  a whole run of delegated work, step by step

## Overview

Two ways to show a call ship in the crate: the single `ToolCallCard`, with
its arguments that can fold and an optional preview of the result, and the
`ToolCallGroup` that gathers the calls of one turn.

## Usage with your data

Map your assistant's tool events onto cards and render again as they
change. Here each event carries its state as text.

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::tool_call_card::{ToolCallCard, ToolCallStatus};

struct ToolEvent {
    id: SharedString,
    tool: SharedString,
    input: SharedString,
    phase: &'static str,
    millis: Option<u64>,
    output: Option<SharedString>,
    problem: Option<SharedString>,
}

fn status_of(phase: &str) -> ToolCallStatus {
    match phase {
        "done" => ToolCallStatus::Success,
        "error" => ToolCallStatus::Failed,
        _ => ToolCallStatus::Running,
    }
}

fn card_for(event: &ToolEvent) -> ToolCallCard {
    let mut card = ToolCallCard::new(
        ElementId::Name(event.id.clone()),
        event.tool.clone(),
        status_of(event.phase),
    )
    .arguments(event.input.clone())
    .result_preview(true)
    .foldable_arguments(false);
    if let Some(output) = event.output.clone() {
        card = card.result(output);
    }
    if let Some(problem) = event.problem.clone() {
        let id = event.id.clone();
        card = card
            .error(problem)
            .on_retry(move |_window, _cx| println!("retry {id}"));
    }
    if let Some(ms) = event.millis {
        card = card.duration(Duration::from_millis(ms));
    }
    card
}

fn calls(events: &[ToolEvent]) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .children(events.iter().map(card_for))
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ToolCallCard::new` | `(id, name, ToolCallStatus)` | none | The call. While it is `Running` the timer counts up on its own; pass `duration` once it settles. |
| `default_open` | `bool` | `false` | Starts with the arguments and result showing. |
| `on_retry` | `Fn(&mut Window, &mut App)` | none | Offers Retry beside the error of a failed call. |
| `result_preview` | `bool` | `false` | Shows the start of the result under the folded line. |
| `foldable_arguments` | `bool` | off | Lets the arguments fold to their field names. |
| `Styled` methods | `StyleRefinement` | | Size and spacing of the card. |

`ToolCallStatus` is `Running`, `Success` or `Failed`.
