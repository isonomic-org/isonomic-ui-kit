# Agent fleet

Several agents shown together, each as one card that sums up its
sub-agents. Opening a card unfolds its sub-agents underneath it, joined by
a line, and folds away the tree that was open before; a bar on top adds up
the whole fleet.

## When to use

- A handful of agents busy at once, such as a month-end close, a support
  queue or a release, each one running sub-agents of its own.
- Telling at a glance which agent is waiting on the person, which one
  broke and what everything has cost so far, without opening every tree.
- An overview on a dashboard: one tree unfolded, every other agent folded
  down to one card.

## When not to use

- A single run led by one orchestrator: use the agent run tree.
- Showing when things happened, in order of time: use the agent timeline
  lanes.
- Handing tasks to agents by hand: use the assignment board.

## Usage

Describe each main agent as a [`FleetAgent`] with its sub-agents added
through `child`, then create an [`AgentFleet`] entity from the list. It
keeps which tree is open and the keyboard cursor itself; render the entity
as a child of your view.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_fleet::{AgentFleet, FleetAgent, FleetStatus};

fn agents() -> Vec<FleetAgent> {
    vec![
        FleetAgent::new("launch", "Rollout lead", "Prepare the spring launch page")
            .model("Large model")
            .status(FleetStatus::Running)
            .cost(0.41)
            .child(
                FleetAgent::new("copy", "Copywriter", "Draft the headline and body")
                    .status(FleetStatus::Done)
                    .cost(0.07),
            )
            .child(
                FleetAgent::new("images", "Illustrator", "Pick three hero images")
                    .status(FleetStatus::Running)
                    .cost(0.12),
            ),
        FleetAgent::new("inbox", "Inbox lead", "Reply to this week's partner emails")
            .status(FleetStatus::Done)
            .cost(0.22),
    ]
}

struct Dashboard {
    fleet: Entity<AgentFleet>,
}

impl Dashboard {
    fn new(cx: &mut Context<Self>) -> Self {
        let fleet = cx.new(|cx| AgentFleet::new(agents(), cx));
        Self { fleet }
    }
}

impl Render for Dashboard {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().max_w(px(560.)).child(self.fleet.clone())
    }
}
```

## Examples

### Opening the agent that needs the person

`open` picks the tree that starts unfolded. Point it at the agent with a
sub-agent waiting, and give that sub-agent an `ask` so its window shows the
question above Approve and Reject.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_fleet::{AgentFleet, FleetAgent, FleetStatus};

fn waiting_fleet(cx: &mut App) -> Entity<AgentFleet> {
    let agents = vec![
        FleetAgent::new("docs", "Docs lead", "Refresh the setup guide")
            .status(FleetStatus::Running),
        FleetAgent::new("billing", "Billing lead", "Send the October invoices")
            .status(FleetStatus::Running)
            .child(
                FleetAgent::new("credits", "Credits", "Apply goodwill credits")
                    .status(FleetStatus::Waiting)
                    .ask("Credit 45.00 to the customer with the outage?"),
            ),
    ];
    cx.new(|cx| AgentFleet::new(agents, cx).open(Some("billing")))
}
```

### Everything folded at first

Pass `None` to `open` and every main agent starts as a single card.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_fleet::{AgentFleet, FleetAgent};

fn folded_fleet(agents: Vec<FleetAgent>, cx: &mut App) -> Entity<AgentFleet> {
    cx.new(|cx| {
        AgentFleet::new(agents, cx)
            .title("Late shift")
            .open(None::<SharedString>)
    })
}
```

### Tasks and tools on a sub-agent

A sub-agent with `step`s opens a small window listing them when its card is
pressed. `tool` adds a mark from the kit's icon set, drawn as overlapping
tiles before the task.

```rust
use std::time::Duration;

use isonomic_ui::assets::IconName;
use isonomic_ui_extra::agent_fleet::{FleetAgent, FleetStatus, FleetStep};

fn reconciler() -> FleetAgent {
    FleetAgent::new("reconcile", "Reconciler", "Match card payments to orders")
        .model("Small model")
        .status(FleetStatus::Running)
        .tool(IconName::Document)
        .tool(IconName::Calculator)
        .cost(0.05)
        .took(Duration::from_secs(185))
        .step(FleetStep::new("Download the card report", FleetStatus::Done).took("22s"))
        .step(FleetStep::new(
            "Pair payments by reference",
            FleetStatus::Running,
        ))
        .step(FleetStep::new(
            "List what is left over",
            FleetStatus::Queued,
        ))
}
```

### Listening for answers

The fleet emits a [`FleetEvent`]: `Open` when a tree opens or everything
folds, and `Answer` with the sub-agent's id when the person approves,
rejects, retries or dismisses. Update your data and hand the whole fleet
back with `set_agents`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_fleet::{AgentFleet, FleetAgent, FleetAnswer, FleetEvent};

struct Operations {
    fleet: Entity<AgentFleet>,
    _answers: Subscription,
}

impl Operations {
    fn new(agents: Vec<FleetAgent>, cx: &mut Context<Self>) -> Self {
        let fleet = cx.new(|cx| AgentFleet::new(agents, cx));
        let answers = cx.subscribe(&fleet, |_this, _fleet, event: &FleetEvent, _cx| {
            if let FleetEvent::Answer(id, answer) = event {
                let verb = match answer {
                    FleetAnswer::Approve => "go ahead with",
                    FleetAnswer::Reject => "cancel",
                    FleetAnswer::Retry => "run again",
                    FleetAnswer::Dismiss => "leave failed",
                };
                println!("{verb} {id}");
            }
        });
        Self {
            fleet,
            _answers: answers,
        }
    }

    fn refresh(&mut self, agents: Vec<FleetAgent>, cx: &mut Context<Self>) {
        self.fleet
            .update(cx, |fleet, cx| fleet.set_agents(agents, cx));
    }
}

impl Render for Operations {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child(self.fleet.clone())
    }
}
```

## API reference

### AgentFleet

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `AgentFleet::new` | `(Vec<FleetAgent>, &mut Context<AgentFleet>)` | required | Every top-level agent together with its sub-agents. The first one starts open. |
| `title` | `impl Into<SharedString>` | `"Agents"` | Heading of the bar on top. |
| `open` | `Option<impl Into<SharedString>>` | first | Which agent starts unfolded, by id; `None` folds them all. |
| `set_agents` | `(Vec<FleetAgent>, &mut Context<AgentFleet>)` | | Replaces the fleet, keeping the open tree if its agent is still there. |
| `opened` | `-> Option<&SharedString>` | | The main agent whose tree is open now. |
| `FleetEvent::Open` | `Option<SharedString>` | | A tree was opened, or everything was folded with `None`. |
| `FleetEvent::Answer` | `(SharedString, FleetAnswer)` | | The person answered a sub-agent that needs them or failed. |

### FleetAgent

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `FleetAgent::new` | `(id, name, task)` | required | An agent, queued until you set its status. |
| `status` | `FleetStatus` | `Queued` | `Queued`, `Running`, `Waiting`, `Done`, `Failed` or `Stopped`. A waiting agent shows "Needs you"; queued or stopped sub-agents look dimmed. |
| `model` | `impl Into<SharedString>` | none | The model it runs on, shown beside its name. |
| `cost` | `f64` | `0.0` | Its own spend in dollars; a main card shows its whole branch and the bar the whole fleet. |
| `took` | `Duration` | none | How long it has run. |
| `tool` | `IconName` | none | Adds one tool mark. |
| `step` | `FleetStep` | none | Adds a task; `FleetStep::new(title, status).took("40s")`. |
| `ask` / `error` | `impl Into<SharedString>` | none | What a waiting agent needs decided, or what went wrong for a failed one. |
| `child` | `FleetAgent` | none | Adds a sub-agent. |

The module also exports `totals`, `summary`, `format_cost` and
`format_took`, the helpers the bar and the cards use.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Up` or `Down` | Steps through the top-level agents. |
| `Home` or `End` | Goes straight to the top or the bottom agent. |
| `Enter` or `Space` | Opens the focused agent's tree, or folds it when it is open. |
| `Tab` | Continues to the buttons inside the open tree. |
| `Escape` | Closes a sub-agent's window. |

## Accessibility

- Every main agent is a button announced with its name, its status and the
  phrase under it, and it reports whether its tree is expanded.
- The open tree is labelled "Sub-agents of" followed by the agent's name;
  each sub-agent is a tree item named with its name and status.
- The bar's totals sit in a status region, so changes are announced.
- Status never rests on colour alone: each card writes it out in words.
- A sub-agent's window is a dialog labelled "Tasks of" and its name.

## Motion

- Opening one agent keeps it fully visible while the others fade back;
  pointing at a faded card brings it partly forward again.
- The tree opens with a height reveal, and the sub-agent cards slide in
  one after another.
- A sub-agent's window fades in under its card.

## Responsive behavior

- The tree always unfolds beneath its card, moving later agents down, so
  the fleet fits a narrow column.
- Cards keep a set height, with a task line and a numbers line, so a change
  of status never shifts the layout.
- Colours come from the active theme, so light and dark themes need no
  extra setup.

## Implementation notes

- Hand over the whole fleet with `set_agents` whenever something changes;
  ids keep the open tree in place.
- `cost` is each agent's own spend: the fleet adds up the branches, so do
  not sum them beforehand.
- The line beneath each main card states the most pressing fact: waiting
  first, then failed, then all done, then how many are running.
- The ring beside that phrase fills with the share of sub-agents that are
  done.

## More notes

- Costs are written in dollars by `format_cost`; there is no other
  currency or unit.
- Steps show how long they took when `took` is set, and their status
  otherwise.

## Related

- [Agent run tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_run_tree.rs):
  one orchestrator and the sub-agents it started, as a live tree.
- [Agent timeline lanes](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_timeline_lanes.rs):
  a lane per agent along a timeline.
- [Assignment board](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/assignment_board.rs):
  hand tasks to agents yourself.
- [Source of the fleet](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_fleet.rs).

[`AgentFleet`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_fleet.rs
[`FleetAgent`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_fleet.rs
[`FleetEvent`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_fleet.rs
