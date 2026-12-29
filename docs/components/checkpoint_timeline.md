# Checkpoint timeline

`CheckpointTimeline` shows an agent's run as a column of saved points.
People can rewind to any of them; the agent then tries again on a fresh
lane that bends out of the chosen point, while the attempt it abandoned
stays in the list, faded but intact.

## When to use

- Long runs where one wrong turn should not throw away everything: rewind
  to the last good point and try again from there
- Making it clear that nothing is lost, since an abandoned attempt remains
  visible and can be returned to
- Tasks that save state as they run

## When not to use

- Steps of a plan that have not run yet: use the plan editor
- Time taken per step compared with the plan: use the planned vs actual
  timeline
- Many agents at the same time: use the agent fleet

## Usage

Add the checkpoints in the order they were taken. `after` names the one a
checkpoint follows; the last one added is where the agent stands unless you
pass `head`.

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::checkpoint_timeline::{Checkpoint, CheckpointTimeline};

fn migration_run() -> impl IntoElement {
    CheckpointTimeline::new("migration")
        .task("Move users to the new schema")
        .checkpoint(Checkpoint::new("plan", "Listed the tables to move").at(Duration::from_secs(9)))
        .checkpoint(
            Checkpoint::new("copy", "Copied the user rows")
                .after("plan")
                .at(Duration::from_secs(47))
                .files(3)
                .cost(0.08),
        )
}
```

## Examples

### Read-only history

Without `on_rewind` the timeline only shows what happened. Statuses mark
failed and stopped points, and an icon can name the tool used.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::checkpoint_timeline::{Checkpoint, CheckpointStatus, CheckpointTimeline};

fn audit_history() -> impl IntoElement {
    let points = [
        Checkpoint::new("read", "Read the access logs").icon(IconName::FileText),
        Checkpoint::new("flag", "Flagged two odd logins").after("read"),
        Checkpoint::new("lock", "Locking the accounts")
            .after("flag")
            .icon(IconName::SquareTerminal)
            .status(CheckpointStatus::Failed),
    ];
    points.into_iter().fold(
        CheckpointTimeline::new("audit").title("Audit trail"),
        CheckpointTimeline::checkpoint,
    )
}
```

### Rewind in your data

Keep the checkpoints in your view. When `on_rewind` fires, mark anything
still running as stopped, push a new checkpoint whose parent is the one
picked, and make it the head.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::checkpoint_timeline::{Checkpoint, CheckpointStatus, CheckpointTimeline};

struct Session {
    points: Vec<Checkpoint>,
    head: SharedString,
    retries: usize,
}

impl Session {
    fn rewind_to(&mut self, target: &Checkpoint, cx: &mut Context<Self>) {
        for point in &mut self.points {
            if point.current_status() == CheckpointStatus::Running {
                *point = point.clone().status(CheckpointStatus::Stopped);
            }
        }
        self.retries += 1;
        let id: SharedString = format!("retry-{}", self.retries).into();
        let retry = Checkpoint::new(id.clone(), "Trying a different approach")
            .after(target.id().clone())
            .status(CheckpointStatus::Running);
        self.points.push(retry);
        self.head = id;
        cx.notify();
    }
}

impl Render for Session {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = cx.entity();
        self.points
            .iter()
            .cloned()
            .fold(
                CheckpointTimeline::new("session"),
                CheckpointTimeline::checkpoint,
            )
            .head(self.head.clone())
            .on_rewind(move |target, _window, cx| {
                session.update(cx, |this, cx| this.rewind_to(target, cx))
            })
    }
}
```

## API Reference

### CheckpointTimeline

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `CheckpointTimeline::new` | `impl Into<ElementId>` | none | Creates an empty timeline. |
| `checkpoint` | `Checkpoint` | none | Adds the next checkpoint, oldest first. Build the timeline again whenever one is added or changes. |
| `head` | `impl Into<SharedString>` | last checkpoint | The id the agent stands on. The path to it is highlighted and everything off it fades. |
| `on_rewind` | `Fn(&Checkpoint, &mut Window, &mut App)` | none | Rewind was chosen: add a checkpoint following this one and make it the head. |
| `task` | `impl Into<SharedString>` | none | What the run is for, beside the heading. |
| `title` | `impl Into<SharedString>` | `"Checkpoints"` | The heading. |
| `format_cost` | `Fn(f64) -> String` | dollars and cents | Writes the total cost in the header. |
| `scrubber` | `bool` | `false` | A strip above the list with one tick per checkpoint to drag through. |
| `show_changes` | `bool` | `false` | A panel below the list with the files changed at the picked checkpoint and a restore button. |
| `Checkpoint::new` | `(id, title)` | none | A saved checkpoint. |
| `Checkpoint::after` | `impl Into<SharedString>` | none | The checkpoint it follows. A parent that already has a later child starts a new lane. |
| `Checkpoint::status` | `CheckpointStatus` | `Done` | `Running` while in progress, `Failed` with a badge, or `Stopped` once rewound away from. |
| `Checkpoint::icon` | `IconName` | none | A small mark before the title. |
| `Checkpoint::at` | `Duration` | none | How far into the run it was taken. |
| `Checkpoint::files` / `cost` | `usize` / `f64` | none | Files changed and what the work cost; costs add up in the header. |

[`CheckpointTimeline`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/checkpoint_timeline.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Up` / `Down` | Moves between checkpoints |
| `Left` / `Right` | Moves along the scrubber, when it is shown |
| `Home` / `End` | Goes to the first or last checkpoint |
| `Enter` / `Space` | Rewinds to the focused checkpoint |

## Accessibility

- The timeline is a single tab stop; inside it, use the arrows
- Each row is labelled with its title and where it stands, and the picked
  row is reported as selected
- Rewind on a row is a pointer shortcut; Enter on the focused row does the
  same from the keyboard
- Status never relies on color: failed rows carry a badge and stopped rows
  say so

## Motion

- Rewinding bends a new lane out of the picked checkpoint, while the
  abandoned attempt turns gray
- While the agent works toward a checkpoint its title shimmers

## Responsive behavior

- Rows have a fixed height, so the list does not jump when a checkpoint
  finishes or fails
- Colors come from the active theme, so light and dark themes work without
  extra setup

## Implementation notes

- Never delete checkpoints when rewinding; push a new one with the chosen
  checkpoint as its parent and the old attempt fades on its own
- Mark whatever the agent was doing at the moment of the rewind as
  `Stopped`

## Implementation notes on lanes

- Lanes come only from `after` links: the first child stays on its parent's
  lane and each later child opens a new attempt
- The highlight and fade come from the theme, so there are no colors to
  pass in

## Related

- [Plan editor](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/plan_editor.rs):
  a plan of steps people can edit ahead of the run
- [Planned vs actual timeline](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/planned_vs_actual_timeline.rs):
  each step's real duration over its planned one
- [Agent run tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_run_tree.rs):
  an orchestrator and the sub-agents it started
- [Change ledger](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/change_ledger.rs):
  every change an agent made, each with an undo

## Overview

The checkpoints an agent saved along the way, which people can step
through turn by turn to see what changed and restore the run to any of
them. Turn on `scrubber` and `show_changes` for that view: a strip with a
tick per checkpoint, and a panel listing the files touched at the one
picked.

## Usage with your data

Map your session's saved points onto checkpoints, with a turn number, a
sentence about the work, and each changed file with its line counts.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::checkpoint_timeline::{Checkpoint, CheckpointTimeline};

struct SavedTurn {
    id: SharedString,
    title: SharedString,
    note: SharedString,
    diff: Vec<(SharedString, usize, usize)>,
}

fn turn_history(turns: &[SavedTurn]) -> impl IntoElement {
    let mut parent: Option<SharedString> = None;
    let mut timeline = CheckpointTimeline::new("turns")
        .title("Turns")
        .scrubber(true)
        .show_changes(true);
    for (ix, turn) in turns.iter().enumerate() {
        let mut point = Checkpoint::new(turn.id.clone(), turn.title.clone())
            .turn(ix + 1)
            .summary(turn.note.clone());
        for (path, plus, minus) in &turn.diff {
            point = point.change(path.clone(), *plus, *minus);
        }
        if let Some(previous) = parent.replace(turn.id.clone()) {
            point = point.after(previous);
        }
        timeline = timeline.checkpoint(point);
    }
    timeline
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `scrubber` | `bool` | `false` | Shows the strip of ticks; drag along it or use Left and Right to pick. |
| `show_changes` | `bool` | `false` | Shows the changes at the picked checkpoint with a "Restore to here" button that calls `on_rewind`. |
| `Checkpoint::turn` | `usize` | none | The conversation turn it was taken in, from 1. |
| `Checkpoint::summary` | `impl Into<SharedString>` | none | One sentence on what the work did. |
| `Checkpoint::change` | `(path, usize, usize)` | none | A changed file with lines added and removed; also gives the file count. |
| `Checkpoint::changes` | `&[FileChange]` | empty | Reads back the files listed. |

A `FileChange` has public fields, so you can read it directly:

```rust
use isonomic_ui_extra::checkpoint_timeline::FileChange;

fn churn(changes: &[FileChange]) -> usize {
    changes
        .iter()
        .map(|change| change.added + change.removed)
        .sum()
}
```
