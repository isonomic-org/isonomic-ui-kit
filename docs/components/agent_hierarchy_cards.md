# Agent hierarchy cards

A lead assistant and every helper it started, drawn as one tree of cards.
Each card tells you who the assistant is, what it is busy with at this
moment, how many steps it has taken and what it has spent so far, and
lines join every helper to the card that started it.

## When to use

- A run with several assistants where you want all of them on screen at
  once: which one is working, which one is waiting, which one has stopped.
- A side panel or dashboard that sums up, card by card, the state, step
  count and spend of each assistant.
- A run large enough that whole branches should fold away until someone
  needs to look inside them.

## When not to use

- A run told as a timeline of calls with start and end times: use
  trace timeline.
- The steps of a single assistant: use a step trail.
- The messages assistants send one another: use an agent message stream.

## Usage

Build the tree from an `AgentNode` for the lead, add helpers with
`helper`, and hand the root to `AgentHierarchyCards::new` with an id.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_hierarchy_cards::{AgentHierarchyCards, AgentNode, AgentState};

fn release_crew() -> impl IntoElement {
    let lead = AgentNode::new("lead", "Release lead", "Ships version 4.2")
        .state(AgentState::Working("Collecting change notes".into()))
        .progress(6, "$0.18")
        .helper(
            AgentNode::new("notes", "Notes writer", "Drafts the changelog")
                .state(AgentState::Done)
                .progress(4, "$0.05"),
        )
        .helper(
            AgentNode::new("checks", "Check runner", "Runs the test matrix")
                .state(AgentState::Waiting("a free build machine".into())),
        );
    AgentHierarchyCards::new("release", lead)
}
```

## Examples

### Feed updates from your orchestrator

The tree is a plain value. Keep the latest `AgentNode` in your view and
rebuild it whenever your orchestrator reports a change; the next render
draws the new states.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_hierarchy_cards::{AgentHierarchyCards, AgentNode, AgentState};

struct CrewView {
    root: AgentNode,
}

impl CrewView {
    fn helper_finished(&mut self, id: &str, cx: &mut Context<Self>) {
        for helper in &mut self.root.helpers {
            if helper.id.as_ref() == id {
                helper.state = AgentState::Done;
            }
        }
        cx.notify();
    }
}

impl Render for CrewView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        AgentHierarchyCards::new("crew", self.root.clone())
    }
}
```

### Fold branches

`folded` takes the ids whose helpers are hidden, and `on_toggle` reports
which card's fold control was pressed. A folded card still says how many
helpers it hides, and how many of them failed or wait.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_hierarchy_cards::{AgentHierarchyCards, AgentNode};

struct FoldingCrew {
    root: AgentNode,
    folded: Vec<SharedString>,
}

impl Render for FoldingCrew {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let crew = cx.entity();
        AgentHierarchyCards::new("folding", self.root.clone())
            .folded(self.folded.clone())
            .on_toggle(move |id, _, cx| {
                crew.update(cx, |this, cx| {
                    match this.folded.iter().position(|folded| folded == id) {
                        Some(at) => {
                            this.folded.remove(at);
                        }
                        None => this.folded.push(id.clone()),
                    }
                    cx.notify();
                })
            })
    }
}
```

### Details on a click

`on_select` hands you the id of the clicked card and `selected` outlines
it. Look the assistant up with `AgentNode::find` and show its details
wherever suits your layout.

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::agent_hierarchy_cards::{AgentHierarchyCards, AgentNode};

struct CrewWithDetails {
    root: AgentNode,
    selected: Option<SharedString>,
}

impl Render for CrewWithDetails {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let picker = cx.entity();
        let details = self
            .selected
            .as_deref()
            .and_then(|id| self.root.find(id))
            .map(|node| format!("{}: {} steps", node.name, node.steps))
            .unwrap_or_else(|| "Pick a card".to_owned());
        v_flex()
            .gap_2()
            .child(
                AgentHierarchyCards::new("picked", self.root.clone())
                    .selected(self.selected.clone())
                    .on_select(move |id, _, cx| {
                        picker.update(cx, |this, cx| {
                            this.selected = Some(id.clone());
                            cx.notify();
                        })
                    }),
            )
            .child(details)
    }
}
```

## API Reference

### AgentHierarchyCards

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, AgentNode)` | none | The tree, from its lead assistant. |
| `folded` | `Vec<SharedString>` | empty | The cards whose helpers are hidden. |
| `selected` | `Option<SharedString>` | `None` | The card drawn with the accent outline. |
| `on_select` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs with a card's id when it is clicked. |
| `on_toggle` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs with a card's id when its fold control is pressed. |
| `title` | `impl Into<SharedString>` | none | Names the task in a header above the tree. |
| `on_title_click` | `Fn(&mut Window, &mut App)` | none | Makes the title a button with a chevron, for a menu of other tasks; runs when it is clicked or pressed. Without it the title is plain text and has no chevron. |
| `Styled` methods | `StyleRefinement` | none | Width, margins and the rest apply to the outer column. |

### AgentNode

| Method / field | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, name, role)` | idle, no helpers | One assistant: its id, its name and a few words on what it is for. |
| `state` | `AgentState` | `Idle` | `Idle`, `Working(what)`, `Waiting(on)`, `Done` or `Failed(why)`. |
| `progress` | `(u32, impl Into<SharedString>)` | 0, no spend | Steps taken and the spend as written, such as `"$0.42"`. |
| `helper` | `AgentNode` | none | Adds a helper below this card, in order. |
| `count` | `-> usize` | | How many assistants the branch holds, itself included. |
| `tally` | `-> [usize; 4]` | | How many in the branch are working, waiting, failed and done. |
| `find` | `(&str) -> Option<&AgentNode>` | | Looks an assistant up anywhere in the branch. |

Source: [`agent_hierarchy_cards.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_hierarchy_cards.rs)

## Keyboard interactions

Each card is a tree item and each fold control a button. The tree has no
arrow-key walking of its own yet.

| Key | Action |
| --- | --- |
| `Tab` | Moves through the title button, the cards and their fold controls |
| `Enter` / `Space` | Presses the title button, selects the focused card, or folds and unfolds |
| Pointer click on a card | Selects it and calls `on_select`. |
| Pointer click on the fold control | Folds or unfolds the helpers and calls `on_toggle`. |

## Accessibility

- The whole tree has the tree role and is named with its size and summary,
  for example "6 assistants, 2 working, 1 waiting, 1 failed, 1 done".
- Every card is a tree item named with its name, role, state and helper
  count, says whether it is selected, and says whether its branch is
  expanded.
- The fold control is a button named "Hide 2 helpers of Reconciler" or
  "Show 2 helpers of Reconciler".
- The header line above the tree repeats the summary in plain text.

## Motion

- A working assistant shows a small spinner in its state row.
- Everything else is still: finished, waiting and failed cards carry an
  icon in their state colour instead.

## Responsive behavior

- Helpers sit side by side under the card that started them, and the tree
  is centred in its column.
- When the tree is wider than its column it scrolls sideways rather than
  squeezing the cards.
- Cards keep a fixed width, so a longer state never moves a card or a line.
- Long names, roles and states end in an ellipsis.
- The colours come from the theme, so light and dark follow the app.

## Notes

- Give every assistant a stable id: selection and folding both go by id.
- Keep the working text short and in the present tense, such as "Matching
  card payouts".
- The tree only reports clicks. Change the state, folds and selection in
  your own data and render again.

## Related

- [Agent run tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_run_tree.rs): everything one run did, as a folding outline with a detail pane.
- [Agent org chart](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_org_chart.rs): people and assistants together in one chart.
- [Step trail](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/step_trail.rs): the steps one assistant works through.
- [Agent message stream](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_message_stream.rs): what assistants say to each other.
