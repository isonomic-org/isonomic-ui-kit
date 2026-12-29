# Background tasks pill

A small pill for an app header that says what is running behind the scenes.
Closed, it counts the running tasks, with a spinner while any are going, and
turns amber when one waits on someone or red when one has failed. Open, a
panel lists every task with its note, its progress and a pause or resume
button.

## When to use

- A header that keeps people informed about unattended agent work at all
  times, including anything that cannot go on without them.
- Pausing, resuming or jumping to a task from anywhere in the app, without
  a trip to the full task list.

## When not to use

- The complete task list with filters and details: use the task inbox
  board.
- Following one run step by step: use the run monitor card or the trace
  timeline.
- A decision that needs its context on screen: use an approval card or the
  quick decision list.

## Usage

[`BackgroundTasksPill`] holds no state: keep the tasks and whether the panel
is open in your view. `on_toggle` runs when the pill is pressed or Escape
closes the panel, `on_pause` when a task's pause or resume button is
pressed, and `on_open_task` when a row is clicked.

```rust
use isonomic_ui::component::h_flex;
use isonomic_ui::*;
use isonomic_ui_extra::background_tasks_pill::{
    BackgroundState, BackgroundTask, BackgroundTasksPill,
};

struct Header {
    tasks: Vec<BackgroundTask>,
    open: bool,
}

impl Render for Header {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (toggle, pause) = (cx.entity(), cx.entity());
        let pill = BackgroundTasksPill::new("bg-tasks", self.tasks.clone())
            .open(self.open)
            .on_toggle(move |_, cx| {
                toggle.update(cx, |this, cx| {
                    this.open = !this.open;
                    cx.notify();
                })
            })
            .on_pause(move |id, _, cx| {
                pause.update(cx, |this, cx| {
                    if let Some(task) = this.tasks.iter_mut().find(|task| &task.id == id) {
                        task.state = if task.state == BackgroundState::Paused {
                            BackgroundState::Running
                        } else {
                            BackgroundState::Paused
                        };
                    }
                    cx.notify();
                })
            })
            .on_open_task(|id, _, _| println!("go to task {id}"));
        h_flex()
            .w_full()
            .justify_between()
            .child("Projects")
            .child(pill)
    }
}
```

## Examples

### Waiting and failed tasks

A task's state sets its colour and the pill's: `Waiting` is amber,
`Failed` red, `Done` green. Write the note for what the task is on, or for
what it waits for.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::background_tasks_pill::{
    BackgroundState, BackgroundTask, BackgroundTasksPill,
};

fn mixed() -> impl IntoElement {
    let tasks = vec![
        BackgroundTask::new("index", "Index the help centre")
            .state(BackgroundState::Running, "Reading article 140 of 310")
            .progress(0.45),
        BackgroundTask::new("refund", "Return checks").state(
            BackgroundState::Waiting,
            "Needs your approval for 3 refunds",
        ),
        BackgroundTask::new("export", "Export to the warehouse")
            .state(BackgroundState::Failed, "Login expired"),
        BackgroundTask::new("tags", "Tag last week's tickets").state(BackgroundState::Done, "Done"),
    ];
    BackgroundTasksPill::new("mixed-tasks", tasks).open(true)
}
```

### The summary in your own words

`pill_summary` returns the words and the tone the pill would use, such as
"2 running, 1 waiting". Use it to label a sidebar entry or a window title
with the same summary.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::background_tasks_pill::{BackgroundTask, pill_summary};

fn sidebar_entry(tasks: &[BackgroundTask]) -> impl IntoElement {
    let (words, _tone) = pill_summary(tasks);
    div().text_sm().child(format!("Background: {words}"))
}
```

## API reference

### BackgroundTasksPill

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `BackgroundTasksPill::new` | `(id, Vec<BackgroundTask>)` | required | The pill and its tasks, listed in the order given. |
| `open` | `bool` | `false` | Shows the panel under the pill, lined up with its right edge. |
| `on_toggle` | `Fn(&mut Window, &mut App)` | none | Runs when the pill is pressed, or Escape closes the panel. |
| `on_pause` | `Fn(&SharedString, &mut Window, &mut App)` | no buttons | Runs when a running task's pause or a paused task's resume button is pressed. |
| `on_open_task` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs when a task's row is clicked. |
| `BackgroundTask::new` | `(id, label)` | running | A task with no note and no progress. |
| `BackgroundTask::state` | `(BackgroundState, note)` | | `Running`, `Paused`, `Waiting`, `Failed` or `Done`, with a short note. |
| `BackgroundTask::progress` | `f32` | none | How far along, 0 to 1, drawn as a thin bar under the row. |

The pill also takes `Styled` methods for its outer box.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Enter` or `Space` | On the pill: runs `on_toggle` to open or close the panel. |
| `Tab` | Moves through the rows and their pause and resume buttons. |
| `Escape` | Closes the open panel through `on_toggle`. |
| `Down` | On the pill: opens the panel through `on_toggle`, or with it open moves to the first row; on a row, moves to the next. |
| `Up` | On a row: moves to the row before, or from the first row back to the pill. |

## Accessibility

- The pill is a button announced with the whole summary, such as
  "Background tasks, 3 running, 1 waiting", and whether its panel is open.
- Each row is a button that reads the task and its note.
- Every pause and resume button names its task, as in "Pause Index the
  help centre".

## Motion

- The pill's spinner turns while any task is running. Everything else
  changes in place when you pass new tasks.

## Responsive behavior

- The panel is 320 px wide and opens below the pill, aligned to its right
  edge, which suits the right side of a header.
- An empty list says "Nothing is running." in words.

## Theming

- Colours come from the active theme's tones (info, warning, danger,
  success), so light and dark themes need no extra setup.

## Implementation notes

- Give every task a stable id; the callbacks report it.
- Keep notes short and in the present, such as "Reading article 140",
  and for a waiting task say what it is waiting for.
- `progress` runs from 0 to 1; leave it out when the share is unknown.
- Paused tasks are not counted as running in the pill.

## More notes

- Close the panel yourself when the person opens a task, by setting your
  open flag to `false` in `on_open_task`.

## Related

- [Run monitor card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/run_monitor_card.rs):
  one agent at work, its current step and what it has cost.
- [Approval stack](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_stack.rs):
  the approvals of a run as a stack, decided one at a time.
- [Agent fleet](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_fleet.rs):
  several agents side by side, each with its helpers.
- [Job queue view](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/job_queue_view.rs):
  the work waiting for the agents and how fast it moves.
- [Source of the pill](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/background_tasks_pill.rs).
