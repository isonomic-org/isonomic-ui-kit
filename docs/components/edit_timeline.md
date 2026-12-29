# Edit timeline

Every change made to a set of files, laid out on one time axis. Each file
has a lane, each edit is a dot on it sized by the lines it touched and
coloured by who made it, and a playhead sweeps across so a finished run can
be replayed and watched as it builds up. Below the lanes sit a scrubber,
play and pause, and the edit at the playhead with its lines added and
removed.

## When to use

- To show what agents and people did to a change set, either live while
  they work or as a replay once they are done.
- On review screens, where readers want to see when the large edits landed
  and which files they hit.

## When not to use

- For hundreds of files: lanes stack up and the card grows tall; group the
  files by folder before passing them in.
- To read the changed lines themselves: use the file change review or the
  inline diff review.

## Usage

Pass an id, the files and the authors as `(id, name)` pairs, and the
edits. Each `FileEdit` names its file and author by id, says when it
happened in seconds from the start, and gets its line counts from `lines`.
With no playhead set, the timeline shows the whole run.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::edit_timeline::{EditTimeline, FileEdit};

fn docs_pass() -> impl IntoElement {
    EditTimeline::new(
        "docs-pass",
        vec![
            ("guide".into(), "getting-started.md".into()),
            ("api".into(), "reference.md".into()),
        ],
        vec![("writer".into(), "Writer".into()), ("ana".into(), "Ana".into())],
        vec![
            FileEdit::new("w1", "guide", 8, "writer", "Rewrite the intro").lines(30, 12),
            FileEdit::new("w2", "api", 31, "writer", "Document the new flags").lines(44, 0),
            FileEdit::new("w3", "guide", 57, "ana", "Fix two broken links").lines(2, 2),
        ],
    )
}
```

## Examples

### A finished run

Without a playhead every edit is drawn at full strength and the footer
shows the last one. Clicking a dot calls `on_select`; pass the chosen id
back through `selected` to ring it and show it in the footer.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::edit_timeline::{EditTimeline, FileEdit};

struct FinishedRun {
    picked: Option<SharedString>,
}

impl Render for FinishedRun {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        EditTimeline::new(
            "migration",
            vec![("schema".into(), "schema.sql".into())],
            vec![("db".into(), "Migrator".into())],
            vec![
                FileEdit::new("m1", "schema", 15, "db", "Add the invoices table").lines(22, 0),
                FileEdit::new("m2", "schema", 48, "db", "Index the due date").lines(3, 0),
            ],
        )
        .selected(self.picked.clone())
        .on_select(move |id, _, cx| {
            view.update(cx, |this, cx| {
                this.picked = Some(id.clone());
                cx.notify();
            })
        })
    }
}
```

### Replay at a moment

Set `playhead` to a time in seconds: edits after it fade and the totals in
the header count only what came before. `on_seek` reports clicks on the
scrubber and `on_play` the play button; your view moves the playhead,
here on a timer that ticks while `playing` is on.

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::edit_timeline::{EditTimeline, FileEdit};

struct Replay {
    at: u32,
    playing: bool,
    edits: Vec<FileEdit>,
    _ticker: Task<()>,
}

impl Replay {
    fn new(edits: Vec<FileEdit>, cx: &mut Context<Self>) -> Self {
        let ticker = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let step = this.update(cx, |this, cx| {
                    if this.playing {
                        this.at += 5;
                        cx.notify();
                    }
                });
                if step.is_err() {
                    break;
                }
            }
        });
        Self {
            at: 0,
            playing: true,
            edits,
            _ticker: ticker,
        }
    }
}

impl Render for Replay {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (seek, play) = (cx.entity(), cx.entity());
        EditTimeline::new(
            "replay",
            vec![("app".into(), "app.rs".into()), ("ui".into(), "view.rs".into())],
            vec![("bot".into(), "Builder".into())],
            self.edits.clone(),
        )
        .playhead(self.at)
        .playing(self.playing)
        .on_seek(move |at, _, cx| {
            seek.update(cx, |this, cx| {
                this.at = at;
                cx.notify();
            })
        })
        .on_play(move |playing, _, cx| {
            play.update(cx, |this, cx| {
                this.playing = playing;
                cx.notify();
            })
        })
    }
}
```

## API reference

### EditTimeline

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `EditTimeline::new` | `(impl Into<ElementId>, Vec<(SharedString, SharedString)>, Vec<(SharedString, SharedString)>, Vec<FileEdit>)` | none | Creates the timeline from its id, the files and the authors as id and name, and the edits. The axis runs to the last edit. |
| `playhead` | `u32` | the last edit | Seconds from the start; edits after it fade. Held to the length of the axis. |
| `playing` | `bool` | `false` | Shows the pause button instead of play. |
| `selected` | `Option<SharedString>` | `None` | The edit to ring and show in the footer, by id. |
| `on_seek` | `Fn(u32, &mut Window, &mut App)` | none | Runs with the time under the pointer when the scrubber is pressed. |
| `on_play` | `Fn(bool, &mut Window, &mut App)` | none | Runs with whether to play when the play button is pressed. |
| `on_select` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs with the edit's id when its dot is pressed. |
| `FileEdit::new` | `(id, file, u32, by, summary)` | none | One edit: its id, its file's id, its time in seconds, its author's id and a few words on what it did. |
| `FileEdit::lines` | `(u32, u32)` | `(0, 0)` | Lines added and removed. |

The timeline implements `Styled`. The module also exports `edit_at`, the
last edit at or before a time, and `totals_until`, the lines added and
removed up to a time.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves to the play button. |
| `Enter` or `Space` | On the play button: plays or pauses the replay. |
| `Left` / `Right` | On the chart: moves the playhead back or on. |
| `Home` / `End` | On the chart: moves the playhead to the start or the end. |
| `Escape` | On the chart: goes back to the latest edit, at the end. |

## Accessibility

- Each dot is a button read as its author, time, summary and line counts,
  such as "Ana at 0:57: Fix two broken links, +2 -2", and marked selected
  when it is the chosen edit.
- The scrubber is a slider named with the playhead and the length, such as
  "Playhead at 1:20 of 3:10".
- The play button is labelled "Replay edits" or "Pause replay".
- Lines added and removed are written as numbers with a sign, not only in
  green and red.

## Motion

- The timeline itself does not animate: the playhead and the fading of
  later edits follow the time you pass in, so the pace of a replay is
  yours to set.

## Responsive behavior

- The card fills its container up to 800 pixels wide; file names keep a
  140-pixel column and the lanes take the rest.
- The header wraps when the totals and the author legend run out of room.
- Authors take the theme's primary, success, warning and info colours in
  turn, so light and dark modes follow the rest of the app.

## Related

- [File change review](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/file_change_review.rs):
  the changed files of a run, to read and approve.
- [Inline diff review](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/inline_diff_review.rs):
  suggested edits to text, kept or dropped one at a time.
- [Trace timeline](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs):
  every step of a run as a bar on a timeline.
- [Source of the timeline](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/edit_timeline.rs).
