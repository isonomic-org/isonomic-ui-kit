# Critical path

An agent run laid out on a timeline with one lane per agent. The chain of
spans that sets the moment the run finishes is drawn in full colour and
the rest stays faint. Stretch a span, by dragging its end or with Shift and
an arrow key, to try a what-if: everything waiting on it moves along, and
the finish and the chain update with it.

## When to use

- Explaining what decided when an agent run finished: the chain of spans,
  across agents, that the run had to wait for
- Testing an idea: how much earlier would everything finish with a
  quicker step here?
- Deciding where to spend effort: spans with slack can slow down at no
  cost, while every span on the chain counts

## When not to use

- A tree of calls inside calls, with token counts and spend: use
  [`TraceTimeline`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs)
- Watching hand-offs between agents as they happen: use
  [`HandoffSwimlanes`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/handoff_swimlanes.rs)
- How the run went against its plan: use
  [`PlannedVsActualTimeline`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/planned_vs_actual_timeline.rs)

## Usage

Pass an id, the lanes from top to bottom and the spans. Each span names its
lane, its kind and how long it took in milliseconds; `after` lists the spans
it had to wait for. Spans in one lane also run one after another, in the
order given.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::critical_path::{CriticalLane, CriticalPath, CriticalSpan, SpanKind};

fn triage_run() -> impl IntoElement {
    let lanes = [
        CriticalLane::new("lead", "Triage lead").model("Large"),
        CriticalLane::new("logs", "Log reader").model("Small"),
    ];
    let spans = [
        CriticalSpan::new("read", "Read the ticket", "lead", SpanKind::Llm, 1_800.),
        CriticalSpan::new("pull", "Pull logs", "logs", SpanKind::Tool, 4_200.).after(["read"]),
        CriticalSpan::new("scan", "Scan for errors", "logs", SpanKind::Llm, 2_600.),
        CriticalSpan::new("reply", "Write the reply", "lead", SpanKind::Agent, 2_100.)
            .after(["scan"]),
    ];
    CriticalPath::new("triage-run", lanes, spans).title("Ticket triage")
}
```

## Examples

### Keep what was tried

`on_change` runs after every edit and on reset with a `WhatIf`: the edited
durations, the new end, the end before any edit, and the ids on the new
critical path. Keep the latest one in your view to act on it.

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::critical_path::{CriticalLane, CriticalPath, CriticalSpan, SpanKind};

struct Planner {
    summary: SharedString,
}

impl Render for Planner {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let path = CriticalPath::new(
            "planner-path",
            [
                CriticalLane::new("bot", "Agent"),
                CriticalLane::new("api", "Tools"),
            ],
            [
                CriticalSpan::new("ask", "Ask the model", "bot", SpanKind::Llm, 1_200.),
                CriticalSpan::new("lookup", "Look up stock", "api", SpanKind::Tool, 2_000.)
                    .after(["ask"]),
            ],
        )
        .on_change(move |what_if, _, cx| {
            let saved = what_if.base_end - what_if.end;
            view.update(cx, |this, cx| {
                this.summary = format!("Saves {saved:.0} ms via {:?}", what_if.critical).into();
                cx.notify();
            })
        });
        v_flex().gap_2().child(path).child(self.summary.clone())
    }
}
```

### Waits between spans

When a span really started later than it could have, pass its `start`. The
gap before it is kept in every what-if, so a slow queue or a rate limit
stays visible.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::critical_path::{CriticalLane, CriticalPath, CriticalSpan, SpanKind};

fn queued_run() -> impl IntoElement {
    CriticalPath::new(
        "queued-run",
        [CriticalLane::new("worker", "Worker")],
        [
            CriticalSpan::new("fetch", "Fetch page", "worker", SpanKind::Tool, 900.),
            CriticalSpan::new("sum", "Summarise", "worker", SpanKind::Llm, 1_700.)
                .start(2_400.)
                .detail("Waited for a free slot"),
        ],
    )
}
```

### Hint, step and format

`hint` swaps the faint helper text below the lanes, or hides it with `None`;
`step` sets how much Shift and an arrow change a span; `format_duration`
writes every duration your way.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::critical_path::{CriticalLane, CriticalPath, CriticalSpan, SpanKind};

fn tuned_run() -> impl IntoElement {
    CriticalPath::new(
        "tuned-run",
        [CriticalLane::new("agent", "Agent")],
        [CriticalSpan::new(
            "draft",
            "Draft",
            "agent",
            SpanKind::Llm,
            6_500.,
        )],
    )
    .hint(Some(
        "Shift and an arrow make a step a second longer or shorter".into(),
    ))
    .step(1_000.)
    .format_duration(|ms| format!("{:.1} s", ms / 1_000.))
}
```

## API reference

### CriticalPath

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `CriticalPath::new` | `(impl Into<ElementId>, lanes, spans)` | none | The card, its lanes top to bottom and every span of the run. |
| `title` | `impl Into<SharedString>` | `"Agent run"` | The run's name in the head. |
| `step` | `f64` | `500.` | How many milliseconds Shift and an arrow add or take away. |
| `hint` | `Option<SharedString>` | a line on dragging | Faint helper text below the lanes, shown until something is edited; `None` hides it. |
| `on_change` | `Fn(&WhatIf, &mut Window, &mut App)` | none | Called after every edit and on reset. |
| `format_duration` | `Fn(f64) -> String` | "3.4 s", "1m 42s" | Formats every duration shown. |
| `CriticalLane::new` / `model` | `(id, name)` / text | none | One agent's lane, with an optional model line under its name. |
| `CriticalLane::icon` | `isonomic_ui::assets::IconName` | none | The mark of the model or provider behind the lane, at the end of its name. |
| `CriticalSpan::new` | `(id, name, lane, SpanKind, f64)` | none | One step and its duration in milliseconds. |
| `SpanKind` | `Llm`, `Tool`, `Agent` | none | The bar's tint: model call, tool call or agent step. |
| `CriticalSpan::after` | `IntoIterator<Item = impl Into<SharedString>>` | none | Ids this span depends on; it begins once every one of them is done. |
| `CriticalSpan::start` | `f64` | as soon as possible | When it really started, in milliseconds from the start of the run. |
| `CriticalSpan::detail` | `impl Into<SharedString>` | none | A line on the span's card. |
| `CriticalSpan::failed` | `bool` | `false` | Tints the bar red. |
| `CriticalSpan::icon` | `isonomic_ui::assets::IconName` | none | The mark of a tool or app the span used, shown small at its start; call again for more. |

## Accessibility

- Tab reaches the timeline once. Inside it, Left and Right step between
  spans of one lane, Up and Down jump to the closest span in the lane above
  or below, and Home and End go to a lane's ends
- Enter or Space shows or hides the details card of the current span;
  Escape hides it without moving focus away
- Shift with Left or Right shortens or lengthens the focused span by one
  step, the keyboard's way of dragging its end
- R puts every duration back; so does the Reset button, after which focus
  returns to the timeline. The button always sits in the header, dimmed
  until a span has been stretched, so the header never shifts
- The keyboard's current span gets a ring outside its edge; spans off the
  critical path rest at half strength and come up when pointed at
- The timeline's name carries the result of the latest edit, and the
  focused span is described by its name, agent, duration, earlier duration
  and slack
- A focus highlight shows only when the keyboard moved focus

## Motion

- On first show the bars stretch out from their left edges in turn
- The connectors between spans and the end line are redrawn with the bars
  on every frame while a span is dragged

## Responsive behavior

- The card takes its container's full width and scales time to fit, so
  there is no horizontal scrolling
- Names that do not fit end in an ellipsis; the span's card shows them in
  full
- Colours come from the active theme, so light and dark follow the app

## Implementation notes

- Give each agent a lane and each step its own span, using measured
  durations and, when it sat idle first, the measured start
- List in `after` only real dependencies, the inputs a span could not begin
  without. Order within one lane needs no listing
- Cycles and unknown ids are skipped rather than reported; check `after` if
  a connector is missing
- Use `on_change` to suggest a concrete fix: only spans on the critical path
  are worth speeding up
- `schedule` and `format_duration` are public functions, so the same layout
  can be worked out without the card

## Related

- [`CriticalPath`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/critical_path.rs):
  the source of this component
- [`TraceTimeline`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs):
  every call of a run on a timeline, with its timing and spend
- [`HandoffSwimlanes`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/handoff_swimlanes.rs):
  who does what in a run, and where work changes hands
- [`PlannedVsActualTimeline`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/planned_vs_actual_timeline.rs):
  a plan against what really happened
