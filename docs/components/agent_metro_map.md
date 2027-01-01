# Agent metro map

A run shared by several agents, drawn like a transit map. Each agent is a
coloured line, each step a station, and lines that meet at a station form an
interchange where one agent hands work to another. A train rides every line
to show where its agent is right now.

## When to use

- Several agents share a run at the same time, and you want to show where
  each one is, where their paths cross and which steps remain
- Releases, launches or onboarding flows that people should take in at a
  glance, the way they read a transit map
- A run that pauses for a person's sign-off, so the approval can happen on
  the map itself

## When not to use

- For a single agent's states and the transitions between them, the agent
  state machine fits better
- For one lane per participant showing who acts when, pick the handoff
  swimlanes
- For the full ordered log of messages and tool calls, choose the sequence
  diagram

## Usage

Place each station on a small grid by column and row, then list each line's
stations in order. `at` puts the line's train on a station.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_metro_map::{AgentMetroMap, MetroLine, MetroStation};

fn launch_map() -> impl IntoElement {
    let stations = [
        MetroStation::new("intake", "Intake", 0, 1),
        MetroStation::new("copy", "Copy", 1, 0),
        MetroStation::new("art", "Artwork", 1, 2),
        MetroStation::new("proof", "Proof", 2, 1),
    ];
    let lines = [
        MetroLine::new("writer", "Writer", ["intake", "copy", "proof"]).at("copy"),
        MetroLine::new("designer", "Designer", ["intake", "art", "proof"]).at("intake"),
    ];
    AgentMetroMap::new("launch", stations, lines).title("Campaign launch")
}
```

## Examples

### Live

Rebuild the map from your run's events. A line's `status` says whether it
is running, has arrived (the whole line in full colour) or has not started
(no train yet).

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_metro_map::{AgentMetroMap, LineStatus, MetroLine, MetroStation};

struct Progress {
    tester_at: SharedString,
    tester_done: bool,
}

impl Render for Progress {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let tester = MetroLine::new("tester", "Tester", ["setup", "unit", "e2e"])
            .model("Small model")
            .at(self.tester_at.clone())
            .status(if self.tester_done {
                LineStatus::Done
            } else {
                LineStatus::Running
            });
        let docs = MetroLine::new("docs", "Docs", ["setup", "guide"]).status(LineStatus::Idle);
        AgentMetroMap::new(
            "ci",
            [
                MetroStation::new("setup", "Setup", 0, 0),
                MetroStation::new("unit", "Unit tests", 1, 0).duration("48s"),
                MetroStation::new("e2e", "End to end", 2, 0).tools(["Browser"]),
                MetroStation::new("guide", "Guide", 1, 1),
            ],
            [tester, docs],
        )
        .title("Checks")
    }
}
```

### Where agents hand work over

When two lines list the same station it becomes an interchange. Put the
step's longer story in `detail`, and use `label_side` to move a name off a
line, for example above a station on the top row.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_metro_map::{AgentMetroMap, LabelSide, MetroLine, MetroStation};

fn handover() -> impl IntoElement {
    let stations = [
        MetroStation::new("collect", "Collect", 0, 1),
        MetroStation::new("clean", "Clean data", 1, 0).label_side(LabelSide::Above),
        MetroStation::new("chart", "Charts", 1, 2),
        MetroStation::new("report", "Report", 2, 1)
            .detail("The analyst passes cleaned numbers to the writer here."),
    ];
    let lines = [
        MetroLine::new("analyst", "Analyst", ["collect", "clean", "report"]),
        MetroLine::new("writer", "Writer", ["collect", "chart", "report"]),
    ];
    AgentMetroMap::new("handover", stations, lines)
}
```

### Approve on the map

Mark a station `StationStatus::Waiting` while a person must act. With
`on_approve` and `on_reject` set, its card shows both buttons and closes
after either is pressed.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_metro_map::{AgentMetroMap, MetroLine, MetroStation, StationStatus};

struct Release {
    approved: bool,
}

impl Render for Release {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut publish = MetroStation::new("publish", "Publish", 2, 0);
        if !self.approved {
            publish = publish.status(StationStatus::Waiting);
        }
        let me = cx.entity().downgrade();
        AgentMetroMap::new(
            "release",
            [
                MetroStation::new("build", "Build", 0, 0),
                MetroStation::new("sign", "Sign", 1, 0),
                publish,
            ],
            [MetroLine::new("shipper", "Shipper", ["build", "sign", "publish"]).at("publish")],
        )
        .on_approve(move |_station, _window, cx| {
            let _ = me.update(cx, |this, cx| {
                this.approved = true;
                cx.notify();
            });
        })
        .on_reject(|station, _window, _cx| println!("held at {station}"))
    }
}
```

## API reference

### AgentMetroMap

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `AgentMetroMap::new` | `(impl Into<ElementId>, impl IntoIterator<Item = MetroStation>, impl IntoIterator<Item = MetroLine>)` | none | Id, the stations and one line per agent. |
| `title` | `impl Into<SharedString>` | none | The heading, also used for the map's accessible name. |
| `on_approve` / `on_reject` | `Fn(&SharedString, &mut Window, &mut App)` | none | Add Approve and Reject buttons to a waiting station's card; each gets the station id. |
| `on_select` | `Fn(Option<&MetroSelection>, &mut Window, &mut App)` | none | A station's or line's card opened, or `None` when it closed. |
| `Styled` | GPUI style methods | none | Size and place the map like any element. |

### MetroStation

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `MetroStation::new` | `(id, label, usize, usize)` | none | Id, name, column and row on the grid. |
| `label_side` | `LabelSide` | `Below` | `Below`, `Above`, `Left` or `Right`; the name moves to the next free spot if a line or another name is there. |
| `status` | `StationStatus` | none | `Waiting` turns it amber with Approve in its card; `Failed` turns it red. Done and current follow from the trains. |
| `detail` | `impl Into<SharedString>` | none | More about the step, in its card. |
| `tools` | `impl IntoIterator<Item = impl Into<SharedString>>` | none | Tools used at the step. |
| `duration` | `impl Into<SharedString>` | none | How long it took, as written. |

### MetroLine

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `MetroLine::new` | `(id, name, impl IntoIterator<Item = impl Into<SharedString>>)` | none | Id, the agent's name and its station ids in order. |
| `at` | `impl Into<SharedString>` | first station | Where the train is: the stretch behind it in full colour, the stretch ahead faint. |
| `status` | `LineStatus` | `Running` | `Running`, `Done` (arrived) or `Idle` (not started, no train). |
| `color` | `impl Into<Hsla>` | blue, then a palette | The line's colour. |
| `model` | `impl Into<SharedString>` | none | The model the agent runs on, shown in the legend and on the line's card. |

Source: [`AgentMetroMap`].

[`AgentMetroMap`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_metro_map.rs

## Accessibility

- Tab reaches the map as a single stop; from there the arrow keys hop to
  the nearest station in that direction, and Enter or Space opens the card
  of the focused one
- Each line in the legend is a button of its own that opens the line's card
- A station is described by its name, by whether lines cross there and
  which, and by its state, such as "Proof, interchange, Writer and
  Designer lines, a train is here"
- A line is described by its agent, its model and its progress, such as
  "Tester line, Small model, at Unit tests, 2 of 3 stations"
- Escape closes an open card from anywhere on the map
- The drawn tracks and trains are decoration; each line's card lists its
  stations in words

## Motion

- The first time the map appears, its lines draw in one after another
- A train that moves on slides to its next station and a short light runs
  over the stretch it covered
- Every train shows its agent's pixel mark, and a station waiting on a
  person gently pulses amber
- Hovering a line or a station highlights it while the rest of the map dims
- With reduced motion requested, trains jump straight to their station

## Responsive behavior

- The map fills its container's width, spreading the columns out to a
  comfortable distance
- Tracks run straight and turn at 45 degrees, always passing through the
  middle of a station
- Two lines that share a stretch are drawn next to each other; a line that
  passes a station without stopping is drawn through it, so lay out the
  grid to keep tracks apart
- Stations off the grid, stops that do not exist and duplicate ids are
  dropped; when a train's station is missing it begins at the first stop
- The grid reserves space for station names and scrolls horizontally on
  narrow screens. Keyboard focus brings the station and its name into view.
  Names that exceed the maximum column width end in an ellipsis.
- Colours come from the active theme, so light and dark follow the
  application

## Implementation notes

- Use a compact grid: give every step its own column and every agent its
  own row, and share a station wherever one agent passes work to another
- Name stations in a word or two, and move anything longer into `detail`
- A station placed over the top line reads better with `LabelSide::Above`
- Refresh `at` and `status` on each line as the run reports progress, and
  set a station to `Waiting` for as long as someone has to act

## Related

- [Agent state machine](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_state_machine.rs):
  one agent as states joined by counted transitions
- [Handoff swimlanes](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/handoff_swimlanes.rs):
  a lane per participant, with handoffs as arrows
- [Sequence diagram](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/sequence_diagram.rs):
  calls and replies between lifelines
- [Agent hierarchy cards](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_hierarchy_cards.rs):
  a lead agent and the helpers it handed work to
