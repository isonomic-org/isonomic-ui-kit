# Agent timeline lanes

A timeline with one row per assistant, so a team of agents working side by
side can be read at a glance: each task is a block on its agent's row,
arrows show where work passed from one agent to another, and square marks
show the decisions taken along the way.

## Overview

`AgentTimelineLanes` lays time out from left to right with minute ticks and
a line at the current moment. Every lane is named on the left. A task's
block is tinted by its `Tone`: success for finished work, info while it is
still running, warning when it waits on someone, danger when it failed. A
running task has no end yet, so its block reaches the "now" line. Pressing
a block or a decision selects it, and a screen reader hears it named.

## When to use

- Several agents work at once and people want to see who is busy with what,
  and since when.
- Pipelines where one agent hands its result to the next, such as planning,
  then matching, then paying.
- A control view for a run, where a failed or waiting task should stand out
  without opening each agent's log.

## When not to use

- A flat list of background jobs sorted by state: a list or table reads
  better.
- The steps of a single agent's run: use a plan or a trace view.
- Planning work ahead on a calendar: the lanes show what already happened,
  up to now.

## Usage

Give the lanes as `(id, name)` pairs and the current moment in seconds,
then the tasks. Each `LaneTask` names its lane by id. Keep the selection in
your view and pass it back through `selected`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_timeline_lanes::{AgentTimelineLanes, LaneTask};

struct ReleaseRun {
    picked: Option<SharedString>,
}

impl Render for ReleaseRun {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        AgentTimelineLanes::new(
            "release-run",
            vec![
                ("writer".into(), "Changelog writer".into()),
                ("tester".into(), "Test runner".into()),
            ],
            420,
        )
        .tasks(vec![
            LaneTask::new("notes", "writer", 0, 180, "Collect merged changes"),
            LaneTask::new("suite", "tester", 30, 0, "Run the full suite").running(),
        ])
        .selected(self.picked.clone())
        .on_select(move |id, _window, cx| {
            view.update(cx, |this, cx| {
                this.picked = Some(id.clone());
                cx.notify();
            })
        })
    }
}
```

## Examples

### A hand-off between agents

A `LaneHandoff` draws an arrow from one lane to another at the moment the
work moved. A `LaneDecision` puts a mark on the lane that took it.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_timeline_lanes::{
    AgentTimelineLanes, LaneDecision, LaneHandoff, LaneTask,
};
use isonomic_ui_extra::common::Tone;

fn support_queue() -> impl IntoElement {
    AgentTimelineLanes::new(
        "support-queue",
        vec![
            ("triage".into(), "Triage".into()),
            ("refunds".into(), "Refunds".into()),
        ],
        600,
    )
    .tasks(vec![
        LaneTask::new("read", "triage", 0, 120, "Read 40 new tickets"),
        LaneTask::new("issue", "refunds", 130, 0, "Issue refund for order 88")
            .running()
            .tone(Tone::Warning),
    ])
    .handoffs(vec![LaneHandoff {
        at: 125,
        from: "triage".into(),
        to: "refunds".into(),
    }])
    .decisions(vec![LaneDecision {
        id: "rule".into(),
        lane: "triage".into(),
        at: 60,
        label: "Refund anything under 50".into(),
    }])
}
```

### A longer window

The lanes stretch from the first task's start to the later of the last
event and `now`. `timeline_span` returns that range, so you can show it in
a heading of your own.

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::agent_timeline_lanes::{AgentTimelineLanes, LaneTask, timeline_span};
use isonomic_ui_extra::common::Tone;

fn overnight(now: u32) -> impl IntoElement {
    let tasks = vec![
        LaneTask::new("crawl", "indexer", 0, 1500, "Crawl the help centre"),
        LaneTask::new("embed", "indexer", 1500, 2700, "Embed 9,000 pages").tone(Tone::Danger),
        LaneTask::new("retry", "indexer", 2700, 0, "Retry failed pages").running(),
    ];
    let (from, to) = timeline_span(&tasks, &[], now);
    v_flex()
        .gap_2()
        .child(format!("Covering {} minutes", (to - from) / 60))
        .child(
            AgentTimelineLanes::new("overnight", vec![("indexer".into(), "Indexer".into())], now)
                .tasks(tasks),
        )
}
```

## API reference

### AgentTimelineLanes

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `AgentTimelineLanes::new` | `impl Into<ElementId>`, `Vec<(SharedString, SharedString)>`, `u32` | none | An id, the lanes as id and name, and the current moment in seconds. |
| `tasks` | `Vec<LaneTask>` | empty | The blocks, each placed on the lane its `lane` field names. |
| `handoffs` | `Vec<LaneHandoff>` | empty | Arrows between lanes. |
| `decisions` | `Vec<LaneDecision>` | empty | Square marks on a lane. |
| `title` | `impl Into<SharedString>` | none | A heading, with how many agents are running or need someone beside it. |
| `model` | `(lane id, model)` | none | The model a lane's agent runs on, under its name. |
| `selected` | `Option<SharedString>` | `None` | The id of the selected task or decision. |
| `on_select` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs with the id of the block or mark that was pressed. |
| `Styled` methods | | | Refine the outer frame, for example its width. |

### LaneTask

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `LaneTask::new` | id, lane id, `u32` start, `u32` end, label | none | A finished task, in seconds from the same origin as `now`. |
| `running` | | | Clears the end so the block reaches now, and tints it as info. |
| `tone` | `Tone` | `Tone::Success` | How the task went. |
| `icon` | `IconName` | none | An icon before the label. |

### LaneHandoff and LaneDecision

| Field | Type | Description |
| --- | --- | --- |
| `LaneHandoff::at` | `u32` | When the work changed hands. |
| `LaneHandoff::from` / `to` | `SharedString` | The lane ids at each end of the arrow. |
| `LaneDecision::id` | `SharedString` | Identifies the mark for selection. |
| `LaneDecision::lane` / `at` | `SharedString` / `u32` | Where and when it was taken. |
| `LaneDecision::label` | `SharedString` | What was decided. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the task blocks and the decision marks |
| `Enter` / `Space` | Selects the focused one |
| Click | Selects a task block or a decision mark, named in the timeline's description |

## Accessibility

- Each lane is a group named after its agent, and its description lists the
  hand-offs in words, so the arrows are not the only place they show.
- Each block is a button read as its label and its time range, such as
  "Run the full suite, 0:30 to now"; decisions are buttons too, and the
  selected one is marked as selected.
- The timeline's description repeats the selection in words, or counts the
  tasks, hand-offs and decisions when nothing is selected.

## Motion

- The lanes draw what they are given and do not animate. Pass a new `now`
  and new task ends from your agent events, and the blocks and the now line
  move on the next render.

## Responsive behavior

- Fills its container up to 900 pixels wide; times are spread over the
  width that is there.
- Long labels end in an ellipsis inside their block.
- Colors come from the active theme, light or dark.

## Notes

- Feed the lanes from your agent events: update a task's end and tone as it
  finishes and the blocks follow.
- Put the hand-off on the moment the next agent picks the work up, and give
  each decision a short sentence on what was settled.
- Use `Tone::Warning` for a task that waits on a person and `Tone::Danger`
  for one that failed.

## Related

- [Agent timeline lanes source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_timeline_lanes.rs)
- [Trace timeline](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs):
  the spans of a single run over time.
- [Approval card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_card.rs):
  asking a person before an agent acts.

## Guides

- Pair the lanes with a list of pending approvals so people can act on the
  warning blocks they spot.
- For a run with nested sub-agents, show who started whom with the
  [agent run tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_run_tree.rs).
