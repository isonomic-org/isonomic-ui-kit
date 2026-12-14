# Handoff relay

A task that moves from worker to worker down a fixed chain. The workers
stand side by side, each with its model, what it is for and what it is
busy with, and the gap between two neighbours holds a card for every task
one passed to the next, listing what travelled with it and what fell away.

## Overview

The relay is a board for a pipeline of agents. Each worker card shows a
"Working" or "Idle" chip, its cost so far and the task in hand; the first
worker also shows what is up next. Below, a column between every pair of
workers stacks the handovers, newest on top. Opening a handover lists the
items it carried, crosses out the lost ones with the reason a click away,
and offers buttons to give the task to any later worker. A card can also be
dragged onto a later worker.

## When to use

- One piece of work goes through a sequence of agents, such as gather,
  prepare and check, and people should see who holds it now.
- Reviewing what each step handed on, and spotting what was dropped
  between two steps before it causes trouble later.
- A live board for a running pipeline, updated from your own state as
  work moves.

## When not to use

- Many lanes of people, agents and tools with approvals between them: use
  the handoff swimlanes.
- Agents working at the same time rather than one after another: use a
  timeline with a lane per agent.
- A single conversation passed to a person: use the handoff inbox screen.

## Usage

Add the workers in the order work flows through them, then the tasks and
the handovers. A `Handoff` names its task and the two workers by id, and
sits in the column right after the worker it came from.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::handoff_relay::{
    Handoff, HandoffItem, HandoffRelay, ItemKind, RelayTask, RelayTaskStatus, RelayWorker,
};

fn release_relay() -> impl IntoElement {
    HandoffRelay::new("release")
        .worker(
            RelayWorker::new("triage", "Triage")
                .model("fast-model")
                .cost(0.08),
        )
        .worker(
            RelayWorker::new("write", "Writer")
                .model("large-model")
                .about("Drafts the release notes from the merged changes."),
        )
        .worker(RelayWorker::new("review", "Reviewer").model("large-model"))
        .task(
            RelayTask::new("notes", "Release notes 4.2")
                .icon(IconName::FileText)
                .with("write", "Drafting"),
        )
        .task(RelayTask::new("faq", "Upgrade FAQ").status(RelayTaskStatus::Done))
        .task(RelayTask::new("blog", "Launch post"))
        .handoff(
            Handoff::new("t1", "triage", "write", "notes")
                .item(HandoffItem::new("prs", "38 merged changes").kind(ItemKind::Source))
                .item(HandoffItem::new("scope", "Skip internal fixes").kind(ItemKind::Decision))
                .item(HandoffItem::new("perf", "Benchmark table").lost("The run timed out")),
        )
}
```

## Examples

### Fed from your own pipeline

The relay draws whatever it is given and keeps only which card is open.
Keep tasks and handovers in your view and rebuild the relay on each render;
as your pipeline reports progress, update a task with `with` or `status` and
push the new `Handoff`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::handoff_relay::{
    Handoff, HandoffItem, HandoffRelay, ItemKind, RelayTask, RelayTaskStatus, RelayWorker,
};

struct Pipeline {
    tasks: Vec<RelayTask>,
    handoffs: Vec<Handoff>,
}

impl Pipeline {
    fn step_finished(&mut self, task: &str, from: &str, to: Option<&str>, cx: &mut Context<Self>) {
        if let Some(slot) = self
            .tasks
            .iter_mut()
            .find(|slot| slot.id().as_ref() == task)
        {
            *slot = match to {
                Some(next) => slot.clone().with(next.to_string(), "Starting"),
                None => slot.clone().status(RelayTaskStatus::Done),
            };
        }
        if let Some(next) = to {
            let id = format!("step-{}", self.handoffs.len());
            let handoff = Handoff::new(id, from.to_string(), next.to_string(), task.to_string())
                .item(HandoffItem::new("summary", "Step summary").kind(ItemKind::Note));
            self.handoffs.push(handoff);
        }
        cx.notify();
    }
}

impl Render for Pipeline {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let relay = HandoffRelay::new("pipeline")
            .worker(RelayWorker::new("fetch", "Fetcher"))
            .worker(RelayWorker::new("sum", "Summariser"))
            .worker(RelayWorker::new("qa", "Checker"));
        let relay = self.tasks.iter().cloned().fold(relay, HandoffRelay::task);
        self.handoffs
            .iter()
            .cloned()
            .fold(relay, HandoffRelay::handoff)
    }
}
```

### Knowing when a task is moved or an item comes back

`on_assign` runs with the task id and the worker id when someone drags a
card onto a later worker or presses one of its "Give to" buttons. Cards only
move forward. `on_restore` adds an "Add back" button next to the reason a
lost item gives; record the pair and call `restore` on that handover when
you next build it.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::handoff_relay::{Handoff, HandoffItem, HandoffRelay, RelayWorker};

struct Board {
    owner: Option<SharedString>,
    restored: bool,
}

impl Render for Board {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (assign, restore) = (cx.entity(), cx.entity());
        let mut handoff = Handoff::new("h1", "intake", "draft", "contract")
            .item(HandoffItem::new("clause", "Renewal clause").lost("Page 4 was not scanned"));
        if self.restored {
            handoff = handoff.restore("clause");
        }
        HandoffRelay::new("contracts")
            .worker(RelayWorker::new("intake", "Intake"))
            .worker(RelayWorker::new("draft", "Drafter"))
            .worker(RelayWorker::new("legal", "Legal check"))
            .handoff(handoff)
            .on_assign(move |_task, worker, _window, cx| {
                assign.update(cx, |board, cx| {
                    board.owner = Some(worker.clone());
                    cx.notify();
                })
            })
            .on_restore(move |_handoff, _item, _window, cx| {
                restore.update(cx, |board, cx| {
                    board.restored = true;
                    cx.notify();
                })
            })
    }
}
```

### Following a run on one card

When people only need to follow a run, not move its work, `RelayRun` shows
it on a single card instead: a lane of agents joined by segments that fill
as the baton passes, a log of steps with their times, and a footer saying
what the current agent is doing, with a button to pause or resume.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::relay_run::{RelayAgent, RelayEvent, RelayRun};

struct Brief {
    paused: bool,
}

impl Render for Brief {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        RelayRun::new("brief", "Research brief")
            .task("Battery recycling")
            .elapsed("2:14")
            .cost("$0.31")
            .agent(RelayAgent::new("Planner").role("Plans"))
            .agent(RelayAgent::new("Researcher").role("Reads"))
            .agent(RelayAgent::new("Writer").role("Drafts"))
            .current(1)
            .progress(0.3)
            .event(RelayEvent::new(IconName::Search, "Planned 4 questions", "0:12"))
            .doing("pulling 6 sources")
            .paused(self.paused)
            .on_pause(move |paused, _, cx| {
                view.update(cx, |this, cx| {
                    this.paused = paused;
                    cx.notify();
                })
            })
    }
}
```

## API reference

### HandoffRelay

[`HandoffRelay`] is a `RenderOnce` element that also implements `Styled`.

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `impl Into<ElementId>` | required | The relay's id; it also keys which card is open. |
| `worker` | `RelayWorker` | none | Adds the next worker, in the order work flows. |
| `task` | `RelayTask` | none | Adds a task the relay knows about. |
| `handoff` | `Handoff` | none | Adds a handover; later ones show above earlier ones in their column. |
| `on_assign` | `Fn(&SharedString, &SharedString, &mut Window, &mut App)` | none | Called with the task and the later worker it was moved to; also adds the "Give to" buttons. |
| `on_restore` | `Fn(&SharedString, &SharedString, &mut Window, &mut App)` | none | Called with the handover and the lost item to add back; adds the "Add back" button. |

### RelayWorker

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<SharedString>, impl Into<SharedString>)` | required | The worker's id and display name. |
| `model` | `impl Into<SharedString>` | none | The model behind it, under the name. |
| `about` | `impl Into<SharedString>` | none | A sentence on what the worker is for. |
| `cost` | `f64` | none | What it has cost so far, shown in dollars. |

### RelayTask

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<SharedString>, impl Into<SharedString>)` | required | The task's id and title; it starts as `Todo`. |
| `icon` | `IconName` | none | A mark before the title. |
| `status` | `RelayTaskStatus` | `Todo` | `Todo`, `Working`, `Done` or `Warning`. |
| `with` | `(impl Into<SharedString>, impl Into<SharedString>)` | none | The worker on it and a word on what it is doing; sets `Working`. |

### Handoff and HandoffItem

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Handoff::new` | `(id, from, to, task)`, each `impl Into<SharedString>` | required | One handover of a task between two workers. |
| `Handoff::item` | `HandoffItem` | none | Something that went along, or was lost. |
| `Handoff::restore` | `&str` | none | Marks a lost item as passed on after all. |
| `HandoffItem::new` | `(impl Into<SharedString>, impl Into<SharedString>)` | required | The item's id and label. |
| `HandoffItem::kind` | `ItemKind` | `Note` | `File`, `Source`, `Fact`, `Decision` or `Note`; picks its icon. |
| `HandoffItem::lost` | `impl Into<SharedString>` | carried | Marks it lost on the way, with the reason. |

### RelayRun

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `RelayRun::new` | `(impl Into<ElementId>, impl Into<SharedString>)` | required | A run card with its title. |
| `task` | `impl Into<SharedString>` | none | What the run is working on, under the title. |
| `elapsed`, `cost` | `impl Into<SharedString>` | none | Time and cost so far, already formatted, at the end of the head. |
| `agent` | `RelayAgent` | none | An agent in the lane; `RelayAgent::new(name).role(role)`. |
| `current` | `usize` | finished | The agent holding the baton. Earlier agents read as done, later ones rest dimmed until pointed at. |
| `progress` | `f32` | `0.0` | How far the baton is towards the next agent, from 0 to 1. |
| `event` | `RelayEvent` | none | A log row: `RelayEvent::new(icon, text, time)`, with an optional `note`. |
| `doing` | `impl Into<SharedString>` | none | What the current agent is doing, in the footer. |
| `paused` | `bool` | `false` | Turns the footer button into Resume. |
| `on_pause` | `Fn(bool, &mut Window, &mut App)` | no button | Shows Pause or Resume; called with the state the run should take. |

[`HandoffRelay`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/handoff_relay.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the handover cards, then the lost items and buttons of an open card; on a run card, through the agents, each with a focus ring, then the Pause button |
| `Enter` or `Space` | On a card, opens or closes it; on a lost item, shows or hides why it was lost |

## Accessibility

- The relay is a group labelled "Handoff relay", and each worker is a
  group whose label gives its name, model and what it is working on.
- Every handover card is a button whose label reads the task, who passed
  it to whom, its state and how many items were lost, and it reports
  whether it is expanded.
- Carried items are list items; lost ones are buttons whose label says
  the item was lost and offers to show why.
- Moving a task never depends on dragging: the "Give to" buttons do the
  same from the open card.

## Motion

- Cards open and close in place, and the lost reason appears under the
  items without a transition.
- While a card is dragged, a copy of its title follows the pointer;
  workers that can take it are outlined in the accent colour and the rest
  fade.

## Responsive behavior

- Workers share the width equally and the columns line up under the gaps
  between them; long names and titles are cut short with an ellipsis.
- A column with nothing in it says "Nothing handed over yet".
- Colours come from the active theme, so light and dark themes follow.

## Notes

- Ids tie everything together: a handover's `from`, `to` and `task` must
  match a worker id and a task id. Keep ids stable between renders.
- A handover is placed after its sender, whatever its receiver; one that
  skipped a worker says "To" and the name of the worker it went to.
- The first worker shows the first waiting task as "Up next", with a count
  of the others.
- The relay changes nothing itself: moves and restores reach you through
  the callbacks, and you rebuild it from your state.

## Related

- Handoff swimlanes: who does what across lanes, with handovers as arrows.
- Handoff inbox screen: conversations an assistant passed to a person.
- Agent run tree: the steps of one run as a tree.
- Assignment board: work spread across owners, with load per lane.
