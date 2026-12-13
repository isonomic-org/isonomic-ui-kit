# Step trail

`StepTrail` draws the path an agent follows through a task as a single,
low-key line. Finished steps carry a check and their time, the step in progress says what
it is doing with a live timer and opens into its sub-steps, a step that
needs a person waits with "Needs you", and what is still to come is faded.

## When to use

- Showing where an agent stands in a task while it runs: what is finished,
  what it is on now and what follows
- Inside a chat reply, a side panel or a task card, when the steps matter
  but a full trace would be too much
- Plans that include a step needing sign-off, such as sending, merging or
  paying, so people see the stop before it arrives

## When not to use

- Reviewing or reordering a plan before it starts: use the plan editor
- Per-call durations and spend across a run: use the trace timeline or the
  cost breakdown waterfall
- When the decision itself is the point: use the approval card

## Usage

Add the steps in the order the agent takes them. `title` adds a header
with the task and a "2/4" count, `agent` names who is doing it.

```rust
use std::time::{Duration, Instant};

use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::step_trail::{StepTrail, SubstepState, TrailStep, TrailSubstep};

fn release_trail(build_started: Instant) -> impl IntoElement {
    StepTrail::new("release")
        .title("Ship version 3.2")
        .agent("Release bot")
        .step(
            TrailStep::new("notes", "Collect the changelog")
                .icon(IconName::FileText)
                .done(Duration::from_secs(14)),
        )
        .step(
            TrailStep::new("build", "Build the installers")
                .icon(IconName::Settings)
                .running("Packaging", build_started)
                .substep(TrailSubstep::new("Linux bundle signed").detail("x86_64"))
                .substep(
                    TrailSubstep::new("macOS bundle")
                        .state(SubstepState::Running)
                        .detail("aarch64"),
                )
                .substep(TrailSubstep::new("Windows bundle").state(SubstepState::Pending)),
        )
        .step(TrailStep::new("announce", "Post the announcement"))
}
```

## Examples

### Steps streamed from the agent

Keep the steps in your view, update their state as events arrive and
render again. A step marked with `gate(true)` says "Approval" before it is
reached; when it waits, `on_approve` and `on_decline` turn "Needs you" into
a button that opens Approve and Decline with the `ask` text above them.

```rust
use std::time::{Duration, Instant};

use isonomic_ui::*;
use isonomic_ui_extra::step_trail::{StepTrail, TrailState, TrailStep};

enum Progress {
    Queued,
    Working(&'static str, Instant),
    Finished(Duration),
    NeedsSignOff,
    Refused,
}

struct Stage {
    id: &'static str,
    title: &'static str,
    gated: bool,
    progress: Progress,
}

struct Refunds {
    stages: Vec<Stage>,
}

impl Refunds {
    fn answer(&mut self, id: &str, approved: bool, cx: &mut Context<Self>) {
        if let Some(stage) = self.stages.iter_mut().find(|stage| stage.id == id) {
            stage.progress = if approved {
                Progress::Working("Paying", Instant::now())
            } else {
                Progress::Refused
            };
        }
        cx.notify();
    }
}

impl Render for Refunds {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (yes, no) = (cx.entity(), cx.entity());
        let trail = self
            .stages
            .iter()
            .fold(StepTrail::new("refunds"), |trail, stage| {
                let step = TrailStep::new(stage.id, stage.title).gate(stage.gated);
                let step = match stage.progress {
                    Progress::Queued => step,
                    Progress::Working(status, since) => step.running(status, since),
                    Progress::Finished(took) => step.done(took),
                    Progress::NeedsSignOff => step
                        .state(TrailState::Waiting)
                        .ask("Refund 4 orders, 312.50 in total, to the original cards"),
                    Progress::Refused => step.state(TrailState::Declined),
                };
                trail.step(step)
            });
        trail
            .title("Process refund requests")
            .on_approve(move |id, _window, cx| {
                yes.update(cx, |this, cx| this.answer(id, true, cx));
            })
            .on_decline(move |id, _window, cx| {
                no.update(cx, |this, cx| this.answer(id, false, cx));
            })
    }
}
```

### Without the header

Leave out `title` and the trail is just the list of steps, for a spot
where the task is already named, such as under a chat message.

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::step_trail::{StepTrail, TrailState, TrailStep, TrailSubstep};

fn bare_trail() -> impl IntoElement {
    StepTrail::new("lookup")
        .step(
            TrailStep::new("search", "Search the order history")
                .done(Duration::from_millis(2600))
                .substep(TrailSubstep::new("Found 3 matching orders").detail("2026")),
        )
        .step(TrailStep::new("charge", "Check the card charge").state(TrailState::Failed))
}
```

## API Reference

### StepTrail

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `impl Into<ElementId>` | none | Creates an empty trail; the id keys which steps are open. |
| `title` | `impl Into<SharedString>` | none | Shows a header with the task and how many steps are done. Leave it out for no header. |
| `agent` | `impl Into<SharedString>` | none | Names who works on it, in a chip in the header. |
| `step` | `TrailStep` | none | Adds the next step. |
| `on_approve` | `Fn(&SharedString, &mut Window, &mut App)` | none | Called with the id of a waiting step that was approved. |
| `on_decline` | `Fn(&SharedString, &mut Window, &mut App)` | none | Called with the id of a waiting step that was declined; mark it `Declined` in your data. |
| `writing` | `bool` | `false` | Draws the card while its input is still arriving: titles not known yet (empty) are bars the height of their line. Gates can't be approved or declined until it is written. |
| `TrailStep::new` | `(id, title)` | pending | A step with a stable id and its title. |
| `TrailStep::state` | `TrailState` | `Pending` | `Done`, `Running`, `Pending`, `Waiting`, `Failed` or `Declined`. |
| `TrailStep::done` | `Duration` | none | Marks it done with its time, shown as "<1s", "8s", "1m 4s", "1h 2m". |
| `TrailStep::running` | `(impl Into<SharedString>, Instant)` | none | Marks it running, with a one-word status and its start for the live timer. |
| `TrailStep::status` | `impl Into<SharedString>` | none | A one-line status under the title, in any state, with no timer: a step set running with `state` and a status shows its marker and the line, and no elapsed time. |
| `TrailStep::gate` | `bool` | `false` | Needs approval before it runs; reads "Approval" until reached. |
| `TrailStep::ask` | `impl Into<SharedString>` | none | What a waiting step asks a person to approve. |
| `TrailStep::icon` | `IconName` | none | The tool or system it works in, before the title; faded while still to come. |
| `TrailStep::substep` | `TrailSubstep` | none | Adds a sub-step under the step. |
| `TrailSubstep::new` | `impl Into<SharedString>` | done | What happened inside the step. |
| `TrailSubstep::state` | `SubstepState` | `Done` | `Done`, `Running` or `Pending`. |
| `TrailSubstep::detail` | `impl Into<SharedString>` | none | A brief fact at the row's end; when too long, its beginning is cut so the tail stays. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves to "Needs you", then to Approve and Decline once they are open |
| `Enter` or `Space` | On "Needs you", opens Approve and Decline; on those buttons, answers the step |

Opening a step's sub-steps and the "+N earlier" and "+N more" rows are
pointer actions.

## Accessibility

- Every state has its own marker and a word beside it ("Needs you",
  "Failed", "Declined", "Approval"), so state never depends on color alone
- A declined step is faded along with steps still to come
- The header count reads as done over total, such as "3/5"

## Motion

- The running step's marker spins and its timer redraws twice a second
- Sub-steps appear and fold away when a step is opened or closed

## Responsive behavior

- The trail fills its container up to 420 px wide
- Step rows are 32 px tall, so a changing status or timer never moves
  another row
- Sub-step lists longer than six fold to five rows around the running one,
  with "+N earlier" and "+N more" to show the rest
- An empty trail shows the words "No steps yet" in place of the list
- Long titles and details are cut short with an ellipsis
- Colors come from the active theme, so light and dark themes work without
  extra setup

## Implementation notes

- Give each step a stable id: which steps are open is remembered by id
- Keep the running status to one present-tense word, such as "Packaging"
- Sub-step titles state what happened, and `detail` holds a short fact:
  a file, a count, a version
- Have only one step running at a time

## More implementation notes

- Keep the `Instant` passed to `running` the same between renders, or the
  timer starts over
- After `on_decline`, set the step to `TrailState::Declined`; after
  `on_approve`, move it to running

## Related

- [Plan editor](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/plan_editor.rs):
  a plan to review, reorder and edit before an agent runs it
- [Run monitor card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/run_monitor_card.rs):
  one agent at work, with its current step and its cost so far
- [Reasoning steps panel](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/reasoning_steps_panel.rs):
  a working panel with a timer, sources and steps
- [Approval card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_card.rs):
  an agent asks before it acts, with risk and a countdown
