# Planned vs actual timeline

A run's plan set against what really happened, on one time axis. Each step
has a dashed bar for when it was meant to run and a solid bar for when it
did; time past the plan is drawn in the warning color, the steps that wait
on a late step move right, and the expected finish drifts away from the
planned one.

## When to use

- Telling at a glance whether a run is on schedule, and pointing at the step
  that put it behind
- Plans with steps that depend on one another, where a single overrun
  delays all that follows
- An expected finish people can trust, shown while work is under way

## When not to use

- A breakdown of how long and how costly each call was: use
  [`TraceTimeline`]
- Reviewing or changing the plan before it runs: use [`PlanEditor`]
- Several assistants working side by side: use [`AgentTimelineLanes`]

[`TraceTimeline`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs
[`PlanEditor`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/plan_editor.rs
[`AgentTimelineLanes`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_timeline_lanes.rs

## Usage

Add the steps in order, each after the steps it waits for, with how long it
was planned to take. Steps that ran get `started` and `ended`; a running
step has only `started`; a waiting step has neither. `now` says where the
run is, counted from its start.

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::planned_vs_actual_timeline::{PlanStep, PlannedVsActualTimeline};

fn release_run() -> impl IntoElement {
    let s = Duration::from_secs;
    PlannedVsActualTimeline::new("release")
        .task("Ship version 3.1")
        .now(s(95))
        .step(PlanStep::new("tests", "Run the test suite", s(40)).started(s(0)).ended(s(52)))
        .step(
            PlanStep::new("notes", "Write release notes", s(25))
                .started(s(0))
                .ended(s(18)),
        )
        .step(
            PlanStep::new("build", "Build installers", s(30))
                .waits_for("tests")
                .started(s(52)),
        )
        .step(
            PlanStep::new("publish", "Publish", s(10))
                .waits_for("build")
                .waits_for("notes"),
        )
}
```

## Examples

### Live: pass the elapsed time

Keep the run's start in your view and redraw once a second. Running bars
grow to `now`, and waiting steps cannot start before it.

```rust
use std::time::{Duration, Instant};

use isonomic_ui::*;
use isonomic_ui_extra::planned_vs_actual_timeline::{PlanStep, PlannedVsActualTimeline};

struct LiveRun {
    began: Instant,
    /// Each step's start and end, counted from `began`, as they happen.
    progress: Vec<(Option<Duration>, Option<Duration>)>,
    _ticker: Task<()>,
}

impl LiveRun {
    fn new(cx: &mut Context<Self>) -> Self {
        let _ticker = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self {
            began: Instant::now(),
            progress: vec![(Some(Duration::ZERO), None), (None, None)],
            _ticker,
        }
    }
}

impl Render for LiveRun {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let plan = [
            ("gather", "Gather sources", 45),
            ("summarise", "Summarise findings", 60),
        ];
        let mut timeline = PlannedVsActualTimeline::new("research").now(self.began.elapsed());
        for (ix, (id, title, secs)) in plan.into_iter().enumerate() {
            let mut step = PlanStep::new(id, title, Duration::from_secs(secs));
            if ix > 0 {
                step = step.waits_for(plan[ix - 1].0);
            }
            let (started, ended) = self.progress[ix];
            if let Some(at) = started {
                step = step.started(at);
            }
            if let Some(at) = ended {
                step = step.ended(at);
            }
            timeline = timeline.step(step);
        }
        timeline
    }
}
```

### Your own time format

`format` writes the axis, the numbers on the bars and the finish times. It
gets a `Duration`; minutes and seconds such as `0:42` by default.

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::planned_vs_actual_timeline::{PlanStep, PlannedVsActualTimeline};

fn in_minutes() -> impl IntoElement {
    let min = |m: u64| Duration::from_secs(m * 60);
    PlannedVsActualTimeline::new("migration")
        .title("Migration plan")
        .format(|time| format!("{} min", time.as_secs() / 60))
        .now(min(70))
        .step(PlanStep::new("copy", "Copy tables", min(40)).started(min(0)).ended(min(55)))
        .step(PlanStep::new("verify", "Verify counts", min(20)).waits_for("copy").started(min(55)))
}
```

## API reference

### PlannedVsActualTimeline

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `PlannedVsActualTimeline::new` | `impl Into<ElementId>` | none | A timeline with no steps. |
| `step` | `PlanStep` | none | Adds the next step; list it after the steps it waits for. |
| `now` | `Duration` | zero | Time since the run began. Bars still running reach to it, and nothing waiting is placed before it. |
| `task` | `impl Into<SharedString>` | none | What the run is for, beside the heading. |
| `title` | `impl Into<SharedString>` | `"Plan against run"` | The heading. |
| `format` | `Fn(Duration) -> String` | minutes and seconds | Writes every time on the chart. |
| `Styled` methods | `w`, `mt_4`, ... | full width | Size and place the chart. |

### PlanStep

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `PlanStep::new` | `(id, title, Duration)` | none | A step and how long it was planned to take. |
| `waits_for` | `impl Into<SharedString>` | none | The id of a step that must finish first; call once per step. The planned start follows from these. |
| `started` | `Duration` | none | When it really started, from the start of the run. |
| `ended` | `Duration` | none | When it really finished. Leave it out while the step runs. |

[`PlannedVsActualTimeline`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/planned_vs_actual_timeline.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the steps; the focused one comes forward with what it waits on, as under the pointer |

Screen readers read the timeline as a list, and everything it draws is also
in the words of each row.

## Accessibility

- The steps are a list named "Steps"; each row reads how long the step took
  against its plan, how long it has run, or when it is expected to start
- Late and early are written as well as colored: "+12s" on the bar, and
  "behind plan" or "ahead of plan" in the header
- The header gives the time so far, the expected finish and how far the
  run is from the plan

## Motion

- Pointing at a step lights it and the steps it waits for and that wait for
  it, and fades the rest
- Bars and markers move to their new place on each redraw, without gliding

## Responsive behavior

- Every row has a fixed height, so the chart stays still as steps begin and
  end
- The name column keeps its width and the axis takes the rest
- Light and dark follow the active theme

## Implementation notes

- `started`, `ended` and `now` are offsets into the run: take the run's
  beginning away from each timestamp you record
- List every step after the steps it waits for
- A step that waits for nothing is planned to start at zero
- Colors come from the theme's warning and success colors

## Related

- [`TraceTimeline`]: every call of a run as a bar on one timeline, with
  cost per step
- [`PlanEditor`]: an assistant's plan to review and reorder before it runs
- [`AgentTimelineLanes`]: one lane per assistant, with hand-offs between
  them
- [`AgentRunTree`]: who started whom, with status and cost on each node

[`AgentRunTree`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_run_tree.rs

## Guides

- [`AgentWorkbench`]: the views a dashboard for assistants needs, in one
  place
- [`CostBreakdownWaterfall`]: what a run cost, step by step
- [`AgentTiming`]: showing what an assistant is doing and how long each
  part takes

[`AgentWorkbench`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_workbench.rs
[`CostBreakdownWaterfall`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/cost_breakdown_waterfall.rs
[`AgentTiming`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_timing.rs
