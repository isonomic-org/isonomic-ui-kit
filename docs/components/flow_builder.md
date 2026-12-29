# Flow builder

An automation laid out from top to bottom and edited where it stands. The
flow opens with its trigger; a plus on every line between steps adds a new
one there, a branch splits the flow into a Yes and a No lane, and a test run
marks each step as waiting, running, passed or failed.

## When to use

- Automation and agent products where people decide what happens after a
  trigger, such as onboarding, routing or follow-ups.
- Logic that forks on a condition, put together and tested right where it
  lives: in settings, beside the main content, or in a modal.

## When not to use

- A free graph where any node may connect to any other: this is a
  top-to-bottom flow with forks only.
- Checking an agent's own plan before it starts: use the plan editor.
- Looking back at runs that already happened: use the trace timeline.

## Usage

[`FlowBuilder`] only draws the steps it is given and reports what the
person asks for. Keep the steps in your view and apply each request with
the helpers `insert_step`, `remove_step` and `move_step`, which find the
step wherever it sits, branch lanes included.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::flow_builder::{
    FlowBuilder, FlowStep, FlowStepKind, insert_step, move_step, remove_step,
};

struct Onboarding {
    steps: Vec<FlowStep>,
    selected: Option<SharedString>,
    added: usize,
}

impl Onboarding {
    fn new() -> Self {
        let steps = vec![
            FlowStep::new("signup", FlowStepKind::Trigger, "Someone signs up"),
            FlowStep::new("welcome", FlowStepKind::Action, "Send the welcome mail"),
            FlowStep::new("pause", FlowStepKind::Delay, "Wait two days"),
        ];
        Self {
            steps,
            selected: None,
            added: 0,
        }
    }
}

impl Render for Onboarding {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (add, remove, select, moved) = (cx.entity(), cx.entity(), cx.entity(), cx.entity());
        FlowBuilder::new("onboarding", self.steps.clone())
            .title("New customer onboarding")
            .selected(self.selected.clone())
            .on_add(move |at, kind, _, cx| {
                add.update(cx, |this, cx| {
                    this.added += 1;
                    let id: SharedString = format!("step-{}", this.added).into();
                    insert_step(
                        &mut this.steps,
                        at,
                        FlowStep::new(id.clone(), kind, "New step"),
                    );
                    this.selected = Some(id);
                    cx.notify();
                })
            })
            .on_remove(move |id, _, cx| {
                remove.update(cx, |this, cx| {
                    remove_step(&mut this.steps, id);
                    this.selected = None;
                    cx.notify();
                })
            })
            .on_select(move |id, _, cx| {
                select.update(cx, |this, cx| {
                    this.selected = Some(id.clone());
                    cx.notify();
                })
            })
            .on_move(move |id, up, _, cx| {
                moved.update(cx, |this, cx| {
                    move_step(&mut this.steps, id, up);
                    cx.notify();
                })
            })
    }
}
```

## Examples

### A branch with two lanes

A `Branch` step asks a question; `lanes` gives it the steps for Yes and for
No. Each lane gets its own plus at the top, reported as
`InsertAt::LaneStart`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::flow_builder::{FlowBuilder, FlowStep, FlowStepKind};

fn routing() -> impl IntoElement {
    let large = vec![FlowStep::new(
        "sales",
        FlowStepKind::Action,
        "Assign to a sales rep",
    )];
    let small = vec![
        FlowStep::new("guide", FlowStepKind::Action, "Send the setup guide"),
        FlowStep::new("later", FlowStepKind::Delay, "Wait a week"),
    ];
    let steps = vec![
        FlowStep::new("form", FlowStepKind::Trigger, "Contact form sent")
            .source("Website form"),
        FlowStep::new("size", FlowStepKind::Branch, "Team of 50 or more?")
            .source("team size >= 50")
            .detail("Reads the team size field")
            .lanes(large, small),
    ];
    FlowBuilder::new("routing", steps).title("Route new leads")
}
```

### Showing a test run

Pressing Test calls `on_test`. Set `testing(true)` while your run goes,
which holds editing, and give every step its `StepRun` as results come in.
A lane the branch did not take is marked `Skipped`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::flow_builder::{FlowBuilder, FlowStep, FlowStepKind, StepRun};

fn mid_run() -> impl IntoElement {
    let yes =
        vec![FlowStep::new("call", FlowStepKind::Action, "Book a call").run(StepRun::Running)];
    let no =
        vec![FlowStep::new("mail", FlowStepKind::Action, "Mail a coupon").run(StepRun::Skipped)];
    let steps = vec![
        FlowStep::new("cart", FlowStepKind::Trigger, "Cart left for an hour")
            .run(StepRun::Passed("Cart 2291, 3 items".into())),
        FlowStep::new("value", FlowStepKind::Branch, "Worth more than 500?")
            .run(StepRun::Passed("Yes, 742".into()))
            .lanes(yes, no),
    ];
    FlowBuilder::new("cart-flow", steps)
        .title("Abandoned carts")
        .testing(true)
        .on_test(|_, _| println!("start a test run"))
}
```

## API reference

### FlowBuilder

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `FlowBuilder::new` | `(id, Vec<FlowStep>)` | required | The flow; the first step is the trigger. |
| `title` | `impl Into<SharedString>` | `"Flow"` | The heading. |
| `selected` | `Option<SharedString>` | `None` | The selected step, which shows move and remove buttons. |
| `testing` | `bool` | `false` | A test run is going: Test reads "Testing" and editing is held. |
| `on_add` | `Fn(&InsertAt, FlowStepKind, &mut Window, &mut App)` | no plus buttons | Runs when a plus asks for a step of a kind at a place. The plus offers Action, Branch and Delay; inside a lane, Action and Delay. |
| `on_remove` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs when a step is removed. The trigger cannot be removed. |
| `on_select` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs when a step is selected; open your own inspector from here. |
| `on_move` | `Fn(&SharedString, bool, &mut Window, &mut App)` | none | Runs when a step moves within its lane, `true` for up. |
| `on_test` | `Fn(&mut Window, &mut App)` | Test disabled | Runs when Test is pressed. |

The builder also takes `Styled` methods for its outer box.

### FlowStep

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `FlowStep::new` | `(id, FlowStepKind, title)` | required | `Trigger`, `Action`, `Branch` or `Delay`; each kind has its own icon and leading word. |
| `source` | `impl Into<SharedString>` | none | A short quiet line under the name, such as the form a trigger watches. |
| `detail` | `impl Into<SharedString>` | none | A line about the step, such as a branch's condition. |
| `lanes` | `(yes: Vec<FlowStep>, no: Vec<FlowStep>)` | empty | A branch's two lanes. |
| `run` | `StepRun` | `Idle` | `Waiting`, `Running`, `Passed(output)`, `Failed(error)` or `Skipped` in a test run. |

`InsertAt::After(id)` and `InsertAt::LaneStart { branch, yes }` say where a
new step goes; `reading_order` lists every id in the order the keyboard
walks them.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves focus to the flow, then on through its buttons. |
| `Up` / `Down` | Select the previous or next step in reading order, into lanes too. |
| `Alt` + `Up` / `Down` | Move the selected step up or down in its lane. |
| `Delete` or `Backspace` | Remove the selected step. |
| `Enter` | Start a test run. |
| `Escape` | Let go of the selected step; with none selected, let go of focus. |

## Accessibility

- Each step is a button announced with its name and whether it is selected;
  its run status is written beside it in words and with an icon.
- The move and remove buttons name their step, such as "Move Wait two days
  up" or "Remove Send the welcome mail".
- Every plus is named "Add a step here" and opens a menu of step kinds that
  works with the arrow keys and Escape.

## Motion

- A running step's status icon spins. Everything else changes in place
  when you pass new steps.

## Responsive behavior

- The builder grows to at most 640 px wide and sits straight on the page with no frame;
  the two lanes of a branch share its width side by side.
- Long step names are cut short with an ellipsis.
- Colours come from the active theme, so light and dark themes need no
  extra setup.

## Related

- [Plan editor](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/plan_editor.rs):
  the steps an agent intends to take, to adjust before it starts.
- [Option tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/option_tree.rs):
  a choice laid out as branches, for a person to settle.
- [Fallback route view](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/fallback_route_view.rs):
  one request trying models in order until one answers.
- [Integration picker](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/integration_picker.rs):
  search for a service and connect it.
- [Source of the builder](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/flow_builder.rs).
