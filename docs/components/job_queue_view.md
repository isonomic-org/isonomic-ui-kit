# Job queue view

The work waiting for your workers and how fast it moves. A row of worker
slots on top shows each one busy with a job and its progress, free, or off.
Below, the waiting jobs sit in the order they will be taken, each with how
long it has waited, a rough start time and buttons to move it to the front
or cancel it. A small chart shows how deep the backlog has run, against a
dashed line at the number of workers online.

## When to use

- Showing the backlog of an agent product: the count of pending tasks,
  who is on each, and whether the pile grows or shrinks.
- Watching a backlog build up and drain, for example while a provider is
  limiting requests.
- An operations view where people can push a job to the front or cancel
  one before it starts.

## When not to use

- Comparing many agents along a shared time axis: the agent timeline
  lanes do that.
- Handing work to a chosen agent by hand: use the assignment board.
- Finished background work and what it produced: the task inbox board
  lists it.
- Breaking down a single run's duration and spend: the trace timeline
  covers it.

## Usage

Pass an id, the worker slots and the waiting jobs, front of the queue
first. A `WorkerSlot` starts free; `busy` puts it on a job with its
progress from 0 to 1, and `offline` takes it out of service. A
`WaitingJob` takes an id, a label and how many seconds it has waited.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::job_queue_view::{JobQueueView, WaitingJob, WorkerSlot};

fn render_farm() -> impl IntoElement {
    JobQueueView::new(
        "render-farm",
        vec![
            WorkerSlot::new("gpu-a", "GPU A").busy("Trailer, shot 12", 0.8),
            WorkerSlot::new("gpu-b", "GPU B"),
            WorkerSlot::new("gpu-c", "GPU C").offline(),
        ],
        vec![
            WaitingJob::new("r1", "Trailer, shot 13", 75),
            WaitingJob::new("r2", "Poster stills", 30),
        ],
    )
}
```

## Examples

### A backlog building up

`depth` takes the number of waiting jobs over time, oldest sample first.
The chart's header reads the latest value and whether it went up or down
since the sample before. While the line sits above the dashed worker line,
there is more work than hands.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::job_queue_view::{JobQueueView, WaitingJob, WorkerSlot};

fn throttled(jobs: Vec<WaitingJob>) -> impl IntoElement {
    JobQueueView::new(
        "throttled",
        vec![
            WorkerSlot::new("w1", "Worker 1").busy("Summarise ticket 881", 0.15),
            WorkerSlot::new("w2", "Worker 2").busy("Summarise ticket 882", 0.1),
        ],
        jobs,
    )
    .depth(vec![1, 1, 2, 4, 7, 9, 12, 14])
}
```

### Expected waits

`typical` sets how many seconds a job usually takes. Each waiting job then
shows "next up", about how long until it starts given the free workers, or
that no worker is online.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::job_queue_view::{JobQueueView, WaitingJob, WorkerSlot};

fn long_exports(workers: Vec<WorkerSlot>, jobs: Vec<WaitingJob>) -> impl IntoElement {
    JobQueueView::new("exports", workers, jobs).typical(600)
}
```

### Actions on a job

`on_front` and `on_cancel` add a button pair to every waiting job and run
with its id. The view does not reorder anything itself: change your list
and render again.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::job_queue_view::{JobQueueView, WaitingJob, WorkerSlot};

struct Backlog {
    workers: Vec<WorkerSlot>,
    jobs: Vec<WaitingJob>,
}

impl Render for Backlog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (front, cancel) = (cx.entity(), cx.entity());
        JobQueueView::new("backlog", self.workers.clone(), self.jobs.clone())
            .on_front(move |id, _, cx| {
                front.update(cx, |this, cx| {
                    if let Some(at) = this.jobs.iter().position(|job| &job.id == id) {
                        let job = this.jobs.remove(at);
                        this.jobs.insert(0, job.urgent());
                    }
                    cx.notify();
                })
            })
            .on_cancel(move |id, _, cx| {
                cancel.update(cx, |this, cx| {
                    this.jobs.retain(|job| &job.id != id);
                    cx.notify();
                })
            })
    }
}
```

### Urgent jobs

`urgent` marks a job with an "Urgent" tag. Put urgent jobs where they
belong in the list yourself; the view shows them in the order given.

```rust
use isonomic_ui_extra::job_queue_view::WaitingJob;

fn incoming() -> Vec<WaitingJob> {
    let mut jobs = vec![
        WaitingJob::new("q1", "Weekly digest", 900),
        WaitingJob::new("q2", "Refund for order 5521", 20).urgent(),
    ];
    jobs.sort_by_key(|job| !job.urgent);
    jobs
}
```

## API reference

### JobQueueView

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `JobQueueView::new` | `(impl Into<ElementId>, Vec<WorkerSlot>, Vec<WaitingJob>)` | none | Creates the view from its id, the worker slots and the waiting jobs, front first. |
| `depth` | `Vec<u32>` | no chart | The backlog's depth over time, oldest first; draws the chart. |
| `typical` | `u32` | `60` | How many seconds a job usually takes, for the expected waits. |
| `on_front` | `Fn(&SharedString, &mut Window, &mut App)` | no button | Adds "Move to the front" to each job behind the first and runs with its id. |
| `on_cancel` | `Fn(&SharedString, &mut Window, &mut App)` | no button | Adds "Cancel" to each job and runs with its id. |
| `WorkerSlot::new` | `(id, name)` | free | A worker slot that is online and free. |
| `WorkerSlot::busy` | `(impl Into<SharedString>, f32)` | none | Puts the slot on a job, with its progress from 0 to 1. |
| `WorkerSlot::offline` | none | online | Takes the slot out of service. |
| `WaitingJob::new` | `(id, label, u32)` | none | A waiting job and how many seconds it has waited. |
| `WaitingJob::urgent` | none | `false` | Tags the job "Urgent". |

The view implements `Styled`. The module also exports `waited_words`,
which writes a wait short ("40s", "3m", "1h 5m"), and `expected_wait`, the
rough wait for a place in the queue.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through Pause, the worker stepper, then each job's "Move to the front" and "Cancel" buttons, front of the queue first. |
| `Enter` or `Space` | Runs the focused button. |
| `Down` / `Up` | On a job's buttons: moves to the Cancel button of the job below or above, showing its buttons. From Pause or the worker stepper, `Down` goes to the first job's Cancel. |
| `Escape` | Lets go of focus, so a job's buttons fade away again. |

## Accessibility

- Each worker slot is a group named by the worker, its state and its job.
- Each waiting job is a group named by its label and how long it has
  waited, such as "Poster stills, waited 30s".
- The buttons name the job they act on: "Move to the front: Poster stills",
  "Cancel: Poster stills". The job already at the front has no "Move to the
  front" button.
- The chart is read as one picture, named with the sample count, the peak
  and the number waiting now.
- States are written in words, "Busy", "Free" and "Off", never colour
  alone.

## Motion

- The view does not animate: slots, jobs and the chart redraw in place
  when you pass new data.

## Responsive behavior

- The view fills its container up to 720 pixels wide.
- Worker slots are 150 pixels wide and wrap onto more rows when there is
  not room for all of them.
- Colours come from the active theme, so light and dark modes follow the
  rest of the app.

## Implementation notes

A short list of what matters when wiring the view up.

- Pass the whole list of workers and jobs every time something changes;
  ids keep each row in its place.
- Give waits in whole seconds; `waited_words` writes them short.
- Push a depth sample on a steady clock, such as every few seconds, and
  keep a fixed number of the latest ones.
- Set `typical` from the jobs you have finished, so the expected waits are
  honest.

## Related

- [Agent timeline lanes](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_timeline_lanes.rs):
  where every agent is over time, one lane each.
- [Assignment board](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/assignment_board.rs):
  hand work to agents by hand.
- [Task inbox board](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/task_inbox_board.rs):
  background tasks and their results in one list.
- [Trace timeline](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs):
  every step of one run as a bar on a timeline.
- [Source of the view](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/job_queue_view.rs).

## Guides

- [Agent hierarchy cards](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_hierarchy_cards.rs):
  how to show several agents working together, who started whom and who
  is busy, alongside the queue they draw from.
