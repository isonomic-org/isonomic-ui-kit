# Run schedule board

A week of hour slots for agent sessions that may only run so many hours a
day. Days run across and hours down; a placed session is a block in its
slot, and sessions still to place wait in a "To schedule" column to the
left of the week. Drag a session onto a slot to book it, or press the Auto
and Manual switch in the header to fit the rest in automatically.

## When to use

- Agent work that is limited per day, by a usage quota, a rate-limited tool
  or a budget of hours, with a week of sessions to arrange.
- Letting people see, before anything starts, where each waiting session
  will run and which days are already full.
- A backlog that is fitted into the week automatically, next to sessions
  someone booked manually.

## When not to use

- Work passed from one agent to the next: use the handoff relay.
- A queue that runs whenever a worker is free, with no time slots: use the
  job queue view.
- How long and how much one run took: use the trace timeline.

## Usage

The board draws what you give it and keeps no state of its own. Hold the
[`ScheduledSession`]s in your view, pass them to a [`RunScheduleBoard`]
with the day names, the first and last hour shown and the daily cap in
hours, and write the new slot back in `on_place`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::run_schedule_board::{RunScheduleBoard, ScheduledSession};

struct Planner {
    sessions: Vec<ScheduledSession>,
}

impl Planner {
    fn new() -> Self {
        Self {
            sessions: vec![
                ScheduledSession::new("triage", "Triage new issues", 1).at(0, 9),
                ScheduledSession::new("tests", "Fix flaky tests", 3).at(1, 13),
                ScheduledSession::new("deps", "Update dependencies", 2),
                ScheduledSession::new("docs", "Rewrite the setup guide", 2),
            ],
        }
    }
}

impl Render for Planner {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let days = ["Mon", "Tue", "Wed"].map(SharedString::from).to_vec();
        RunScheduleBoard::new("sprint", days, (9, 17), 4)
            .sessions(self.sessions.clone())
            .on_place(move |id, slot, _window, cx| {
                view.update(cx, |this, cx| {
                    if let Some(session) = this.sessions.iter_mut().find(|s| &s.id == id) {
                        session.slot = slot;
                    }
                    cx.notify();
                })
            })
    }
}
```

Dropping a session back on the "To schedule" column calls `on_place` with `None`.

## Examples

### Placing the rest automatically

`on_auto` runs when the Auto and Manual switch is pressed. `auto_place` is a simple
plan you can use there: each waiting session goes into the first slot that
fits, day by day, under the cap and clear of other sessions.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::run_schedule_board::{RunScheduleBoard, ScheduledSession, auto_place};

const HOURS: (u32, u32) = (8, 18);
const CAP: u32 = 5;

struct AutoPlanner {
    days: Vec<SharedString>,
    sessions: Vec<ScheduledSession>,
}

impl Render for AutoPlanner {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        RunScheduleBoard::new("auto-week", self.days.clone(), HOURS, CAP)
            .sessions(self.sessions.clone())
            .on_auto(move |_window, cx| {
                view.update(cx, |this, cx| {
                    let days = this.days.len();
                    auto_place(&mut this.sessions, days, HOURS, CAP);
                    cx.notify();
                })
            })
    }
}
```

### A whole working week

Pass as many day names as you like; the week scrolls sideways when the
board is narrower than its columns.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::run_schedule_board::{RunScheduleBoard, ScheduledSession};

fn full_week(sessions: Vec<ScheduledSession>) -> impl IntoElement {
    let days = ["Mon 3", "Tue 4", "Wed 5", "Thu 6", "Fri 7"]
        .map(SharedString::from)
        .to_vec();
    RunScheduleBoard::new("week-of-3rd", days, (7, 19), 6).sessions(sessions)
}
```

### Five-hour sessions

`session_hours` lays each day out in sessions of that many hours rather
than single hours. A session is one slot that holds any number of tasks,
with a bar of how much of its allowance they take: their `share`s added
up, red past 100%. A task placed in a session sits at its first hour.
`auto_place_sessions` fills the first sessions with room.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::run_schedule_board::{
    RunScheduleBoard, ScheduledSession, auto_place_sessions,
};

struct Sessions {
    tasks: Vec<ScheduledSession>,
}

impl Render for Sessions {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let days = ["Tue 27", "Wed 28", "Thu 29"].map(SharedString::from).to_vec();
        RunScheduleBoard::new("sessions", days, (7, 22), 15)
            .session_hours(5)
            .sessions(self.tasks.clone())
            .on_auto(move |_window, cx| {
                view.update(cx, |this, cx| {
                    auto_place_sessions(&mut this.tasks, 3, &[7, 12, 17]);
                    cx.notify();
                })
            })
    }
}
```

### Saving the plan

Each placed session knows its slot as a day index and a start hour, ready
to store.

```rust
use isonomic_ui_extra::run_schedule_board::ScheduledSession;

fn booked(sessions: &[ScheduledSession]) -> Vec<(String, usize, u32)> {
    sessions
        .iter()
        .filter_map(|s| s.slot.map(|(day, hour)| (s.id.to_string(), day, hour)))
        .collect()
}
```

### The plan without the board

`auto_place`, `day_load` and `clashes` are plain functions, so the same
plan can be worked out on a server or in a test.

```rust
use isonomic_ui_extra::run_schedule_board::{ScheduledSession, auto_place, clashes, day_load};

fn plan(mut sessions: Vec<ScheduledSession>) -> Vec<ScheduledSession> {
    auto_place(&mut sessions, 5, (9, 17), 4);
    sessions
}

fn monday_hours(sessions: &[ScheduledSession]) -> u32 {
    day_load(sessions, 0)
}

fn fits_at_ten(sessions: &[ScheduledSession], id: &str, hours: u32) -> bool {
    !clashes(sessions, id, hours, (0, 10))
}
```

## API reference

### RunScheduleBoard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `RunScheduleBoard::new` | `(id, Vec<SharedString>, (u32, u32), u32)` | required | The day names across the top, the first and last hour down the side, and the most hours of sessions a day may hold. |
| `sessions` | `Vec<ScheduledSession>` | empty | Every session, placed or still waiting in the "To schedule" column. |
| `title` | `impl Into<SharedString>` | "This week" | The heading. |
| `auto` | `bool` | `false` | Shows the Auto side of the switch as chosen. |
| `now` | `(day: usize, hour: f32)` | none | Draws a red line with a dot across that day at the current time, such as 13.5 for half past one. |
| `on_place` | `Fn(&SharedString, Option<(usize, u32)>, &mut Window, &mut App)` | none | A session was dropped on a slot, as day index and hour, or back in the "To schedule" column with `None`. |
| `on_auto` | `Fn(&mut Window, &mut App)` | none | The Auto and Manual switch was pressed. |
| `session_hours` | `u32` | single hours | Lays the days out in sessions of this many hours, each a slot for any number of tasks with a bar of their shares. |
| `ScheduledSession::new` | `(id, label, hours: u32)` | required | A session still to place, and how many hours it takes. |
| `ScheduledSession::at` | `(day: usize, hour: u32)` | unplaced | Places it on a day at a start hour. |
| `ScheduledSession::icon` | `IconName` | none | An icon before its name. |
| `ScheduledSession::agent` / `detail` | `impl Into<SharedString>` | none | Who runs it and what it does, on the line under its name. |
| `ScheduledSession::count` | `(IconName, count)` | none | Something it covers, such as 38 receipts; call once for each. |
| `ScheduledSession::share` | `u32` | none | How much of the allowance it takes, in percent. |
| `auto_place` | `fn(&mut [ScheduledSession], usize, (u32, u32), u32)` | | Fits every waiting session into the first free slot under the cap. |
| `day_load` / `clashes` | `fn` | | Hours booked on a day; whether a slot would overlap another session. |
| `auto_place_sessions` | `fn(&mut [ScheduledSession], usize, &[u32])` | | In session mode, puts every waiting task in the first session whose shares stay within 100%. |
| `session_key_move` | `fn` | | Where a key moves a task in session mode. |

The header shows a mark for each agent with work this week. The board also takes `Styled` methods for its outer box.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves to the Auto and Manual switch. |
| `Enter` or `Space` | Presses it, so `on_auto` runs. |

Sessions are moved with the pointer.

## Accessibility

- Every session block is a group named with its label and its length, such
  as "Fix flaky tests, 3 hours".
- Each day's header writes its load in words, such as "3 of 4h", beside a
  usage bar, so a full day is not shown by colour alone.
- The line under the heading says how many of the hours are placed, and
  the switch is named "Place for me" until Auto is chosen.

## Motion

- Dragging a session lifts a copy under the pointer. The slot under it
  tints in the accent colour where it fits, and red where it would overlap
  another session or push the day over its cap.
- A drop that would overlap is refused; the session stays where it was.
- Nothing else animates.

## Responsive behavior

- Every hour row keeps the same height, and a session block spans as many
  rows as it has hours. A one hour block shows its name, two hours add the
  line under it and three hours add its counts.
- The "To schedule" column keeps 220 pixels and grows down with the
  waiting sessions; the week keeps a minimum width and scrolls sideways
  inside the board when space runs short.
- Colours come from the active theme, so light and dark themes need no
  extra setup.

## Implementation notes

- Give every session a unique id; `on_place` reports it.
- `hours` is whole hours; the cap is in the same unit.
- A day over its cap turns its load and usage bar red, but the drop is still allowed:
  decide in `on_place` whether to accept it.
- `auto_place` never splits a session; one that fits nowhere stays in the
  "To schedule" column.
- Sessions placed outside the hours shown are not drawn.

## More notes

- Store the slot as day index and start hour, and map the index to a date
  yourself.
- Colours come from the theme's accent and danger tones.

## Related

- [Handoff relay](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/handoff_relay.rs):
  a task passed from agent to agent, and what went with it.
- [Job queue view](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/job_queue_view.rs):
  the work waiting for the agents and how fast it moves.
- [Usage meter](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/usage_meter.rs):
  plan usage and credits against their limits.
- [Trace timeline](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs):
  every call of one run, with its time and cost.
- [Source of the board](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/run_schedule_board.rs).

[`RunScheduleBoard`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/run_schedule_board.rs
[`ScheduledSession`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/run_schedule_board.rs
