# Relay run

One run passed from agent to agent, on a single card. The agents stand in
a lane joined by thin segments that fill as the baton passes; under the
lane, a log lists each step with its time, and a footer says what the
current agent is doing, with a button to pause or resume the run.

## When to use

- To follow a run that moves through a fixed line of agents, step by step.
- Beside a chat or a task, where a full board would take too much room.

## When not to use

- To move work between agents: use the handoff relay board.
- For runs that branch or run agents side by side: use a run tree or a
  flow diagram.

## Usage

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

`RelayEvent::new(icon, text, time)` takes an optional `note`.
`RelayAgent::new(name)` takes an optional `role`. The card implements
`Styled`.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the agents, each with a focus ring, then to Pause or Resume. |
| `Enter` or `Space` | On Pause or Resume: runs `on_pause`. |

## Accessibility

- Each agent is a group named by its name and where it stands: "done",
  "working" or "up next", so the baton is not shown by colour alone.
- The footer writes out who holds the baton and what it is doing.

## Motion

- The current agent's mark moves while the run is not paused.
- Upcoming agents come up from 45% to full when pointed at.

## Responsive behavior

- The card fills its container up to 400 pixels wide; agents share the lane
  evenly and long names are cut short.
- Colours come from the active theme, so light and dark follow the app.
