# Task inbox board

`TaskInboxBoard` gathers every background task in one quiet place. Tasks
sit in three columns: what needs a person, because it waits for approval
or failed; what is running; and what is done. Running clocks tick, and a
card opens to its last few steps and the one thing that can be done now:
approve or reject, retry, or open. The same tasks can be read as a list
instead.

## When to use

- Products where agents work in the background and people return to see
  what finished, what broke and what is waiting on them
- A home screen that collects approvals from many runs on one board,
  instead of a dialog per agent
- Job queues of any kind, such as imports, syncs or evaluations, where every
  job comes with a line about it, a few recent steps and a single next
  action

## When not to use

- A single approval inside a chat: use the approval card
- The steps of one run in order: use the agent run tree, or the tool call
  card for one call
- Hundreds of jobs: the board suits a few dozen at most; put a larger queue
  in a table with the page navigator

## Usage

Add one `InboxTask` per job. Give running and waiting tasks the `Instant`
they started so their clock ticks, and finished ones the time they took.
Without handlers the board changes statuses itself: Approve sets a task
running, Reject marks it failed and Retry runs it again.

```rust
use std::time::{Duration, Instant};

use isonomic_ui::*;
use isonomic_ui_extra::task_inbox_board::{InboxStatus, InboxStep, InboxTask, TaskInboxBoard};

fn nightly_jobs(started: Instant) -> impl IntoElement {
    TaskInboxBoard::new("nightly")
        .title("Overnight jobs")
        .task(
            InboxTask::new("sync", "Sync the product catalogue", InboxStatus::Running)
                .description("Copying 2,300 items from the supplier feed.")
                .agent("sync-agent")
                .started(started)
                .usage(3, 1),
        )
        .task(
            InboxTask::new("prices", "Publish new prices", InboxStatus::Waiting)
                .description("41 prices change by more than 5%. Wants to publish them.")
                .agent("pricing-agent")
                .started(started)
                .step(InboxStep::new("Compared supplier lists", "12m ago"))
                .step(InboxStep::new("Waiting to publish", "now")),
        )
        .task(
            InboxTask::new("report", "Email the stock report", InboxStatus::Done)
                .elapsed(Duration::from_secs(95)),
        )
}
```

## Examples

### Wired to your task queue

Pass handlers to take over the decisions. With a handler the board no
longer changes the task by itself: record the new status in your own
state, and the next render shows it. `on_open` adds an Open button to
running and finished tasks.

```rust
use std::time::Instant;

use isonomic_ui::*;
use isonomic_ui_extra::task_inbox_board::{InboxStatus, InboxTask, TaskInboxBoard};

struct Job {
    id: SharedString,
    name: SharedString,
    status: InboxStatus,
    since: Instant,
}

struct Queue {
    jobs: Vec<Job>,
}

impl Queue {
    fn set(&mut self, id: &SharedString, status: InboxStatus, cx: &mut Context<Self>) {
        if let Some(job) = self.jobs.iter_mut().find(|job| &job.id == id) {
            job.status = status;
            job.since = Instant::now();
        }
        cx.notify();
    }
}

impl Render for Queue {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (yes, no, again) = (cx.entity(), cx.entity(), cx.entity());
        let board = self
            .jobs
            .iter()
            .fold(TaskInboxBoard::new("queue"), |board, job| {
                board.task(
                    InboxTask::new(job.id.clone(), job.name.clone(), job.status).started(job.since),
                )
            });
        board
            .on_approve(move |task, _window, cx| {
                yes.update(cx, |this, cx| this.set(task.id(), InboxStatus::Running, cx))
            })
            .on_reject(move |task, _window, cx| {
                no.update(cx, |this, cx| this.set(task.id(), InboxStatus::Failed, cx))
            })
            .on_retry(move |task, _window, cx| {
                again.update(cx, |this, cx| this.set(task.id(), InboxStatus::Running, cx))
            })
            .on_open(|task, _window, _cx| println!("open {}", task.title()))
    }
}
```

### As a list in a side panel

`layout(InboxLayout::List)` fixes the list form: one column with a heading
per section, compact cards and the description cut to one line. Without
`layout` the board keeps the reader's choice from its Board and List
switch, and reports it through `on_layout_change`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::task_inbox_board::{InboxLayout, InboxStatus, InboxTask, TaskInboxBoard};

fn side_panel() -> impl IntoElement {
    div().w(px(320.)).child(
        TaskInboxBoard::new("side-tasks")
            .title("Your tasks")
            .layout(InboxLayout::List)
            .task(InboxTask::new(
                "review",
                "Review the draft contract",
                InboxStatus::Waiting,
            ))
            .task(InboxTask::new(
                "backup",
                "Back up the files",
                InboxStatus::Failed,
            )),
    )
}
```

## API reference

### TaskInboxBoard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id)` | none | An empty board. |
| `title` | `impl Into<SharedString>` | `"Tasks"` | The heading on the left of the bar. |
| `parent` | `impl Into<SharedString>` | none | The page the board sits under, shown before the heading as a breadcrumb. |
| `task` | `InboxTask` | none | Adds a task; inside a column tasks keep the order they were added. |
| `layout` | `InboxLayout` | the reader's choice, starting with `Board` | Fixes the layout. |
| `on_layout_change` | `Fn(InboxLayout, &mut Window, &mut App)` | none | Runs when Board or List is picked. |
| `on_approve` | `Fn(&InboxTask, &mut Window, &mut App)` | the task turns running | Approve on a waiting task. |
| `on_reject` | `Fn(&InboxTask, &mut Window, &mut App)` | the task turns failed | Reject on a waiting task. |
| `on_retry` | `Fn(&InboxTask, &mut Window, &mut App)` | the task runs again | Retry on a failed task. |
| `on_open` | `Fn(&InboxTask, &mut Window, &mut App)` | none | Shows Open on running and done tasks. |
| `Styled` methods | `StyleRefinement` | none | Size and place the board like any other element. |

## More props

### InboxTask

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, title, InboxStatus)` | none | A task and where it stands: `Running`, `Waiting`, `Done` or `Failed`. |
| `description` | `impl Into<SharedString>` | none | A sentence or two on what it is about, clamped to two lines. |
| `agent` | `impl Into<SharedString>` | none | The agent or model doing it. |
| `started` | `Instant` | none | When it started, so its clock ticks; keep the same instant between renders. |
| `elapsed` | `Duration` | none | How long a finished task took. |
| `usage` | `(tools: usize, sources: usize)` | none | How many tool calls and sources it used. |
| `step` | `InboxStep` | none | Adds a step to its history, oldest first. |
| `id` / `title` | `fn(&self) -> &SharedString` | none | Read back in the callbacks. |
| `InboxStep::new` | `(label, when)` | none | A step with when it happened in words, such as "2m ago" or "now". |

[`TaskInboxBoard`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/task_inbox_board.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the layout switch, the cards and their buttons |
| `Enter` / `Space` | Opens or closes the focused card, or presses the focused button: Board, List, Approve, Reject, Retry or Open |

## Accessibility

- Every action is a real button with its word on it
- Each column heading says the section and how many tasks it holds
- A line under the board sums up how many tasks need someone and how many
  are running, such as "1 needs you, 2 running"
- Status is spelled out in words, "Waiting for you" or "Failed", alongside
  its colour

## Motion

- Running tasks show a small spinner, and their clocks tick once a second
- Cards open in place to their last steps and the buttons for what can be
  done now
- The first task waiting for an answer is open until another card is pressed
- A status change moves the card to its new column on the next render,
  without a glide

## Responsive behavior

- The board shows three columns side by side; in a narrow container,
  choose the list form with `layout(InboxLayout::List)`
- Long titles and descriptions are clamped rather than overflowing
- Colors come from the active theme, so light and dark themes work without
  extra setup

## Implementation notes

- Give running and waiting tasks `started` so the clock ticks, and finished
  ones `elapsed`
- The first column holds waiting and failed tasks, then come Running and
  Done; within a column, tasks keep the order you add them in
- Write the description as a sentence or two on what the task covers or
  how far it has got
- With a handler set, the board leaves the status alone: store the new
  status yourself and the card shows it on the next render

## Related

- [Approval card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_card.rs):
  one request before an agent acts, with a risk badge and a countdown
- [Agent run tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_run_tree.rs):
  the helpers a lead agent started, with status, cost and time
- [Tool call card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/tool_call_card.rs):
  a single tool call that folds open to its arguments and result
- [Quick decision list](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/quick_decision_list.rs):
  open questions with two fast answers each

## Guides

- An agent dashboard needs a few views: what is running, who started what,
  what waits for a person and what it cost; the board covers what waits
  and what runs
- Give every delegated task a clear title, visible progress and one action
  a person can take, so the result is easy to check
