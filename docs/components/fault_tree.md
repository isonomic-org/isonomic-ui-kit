# Fault tree

A failure at the top and every cause that might explain it underneath, as a
tree. Causes combine through "any of" and "all of" gates, each one carries a
verdict with the evidence behind it, and branches that have been ruled out
fade back, so the search visibly narrows as the facts come in.

## When to use

- Showing how an investigation of a failed run is going: each suspected
  cause, the ones already excluded and the one that held
- Write-ups after an incident: the failure on top, the path down to what
  actually broke, with the proof beside every step
- Any case where causes combine: one cause is enough under an "any of" gate,
  while an "all of" gate needs every cause below it

## When not to use

- Showing which agent started which: use the agent run tree
- Going back to an earlier point of a run: use the checkpoint timeline
- A flat list of findings with no cause and effect: use the findings feed

## Usage

Describe the failure as a `FaultNode` and hang its causes under it with
`gate`. Each leaf gets a `Verdict` and a line of evidence through `verdict`;
a leaf without one stays `Open`. The tree works out the standing of every
branch from its leaves.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::fault_tree::{FaultNode, FaultTree, Gate, Verdict};

fn outage() -> impl IntoElement {
    let failure = FaultNode::new("export", "Nightly export produced an empty file").gate(
        Gate::Any,
        vec![
            FaultNode::new("query", "The source query returned no rows")
                .verdict(Verdict::RuledOut, "Running it by hand returns 1,840 rows"),
            FaultNode::new("disk", "The output volume was full").verdict(
                Verdict::Confirmed,
                "The volume reported 0 bytes free at 02:10",
            ),
            FaultNode::new("perms", "The job lost write access"),
        ],
    );
    FaultTree::new("export-failure", failure)
}
```

## Examples

### Read only

Without `on_verdict` the tree is a record: the buttons on each leaf do
nothing, and the header sums up where the search stands.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::fault_tree::{FaultNode, FaultTree, Gate, Verdict};

fn postmortem() -> impl IntoElement {
    let both = FaultNode::new("combo", "A retry storm met a cold cache").gate(
        Gate::All,
        vec![
            FaultNode::new("retries", "Clients retried without backing off").verdict(
                Verdict::Confirmed,
                "Request rate tripled within ten seconds",
            ),
            FaultNode::new("cache", "The cache had just been flushed")
                .verdict(Verdict::Confirmed, "A deploy cleared it at 14:02"),
        ],
    );
    let root = FaultNode::new("latency", "Checkout took over five seconds").gate(
        Gate::Any,
        vec![
            both,
            FaultNode::new("db", "The database was overloaded")
                .verdict(Verdict::RuledOut, "CPU stayed under 40 percent"),
        ],
    );
    FaultTree::new("checkout-latency", root).w_full()
}
```

### Live, as the agent checks

The tree holds no state of its own. Keep the verdicts in your view, rebuild
the nodes on each render, and record a new verdict when someone presses
**Confirm**, **Rule out** or **Reopen** on a leaf, or when an agent reports
one.

```rust
use std::collections::HashMap;

use isonomic_ui::*;
use isonomic_ui_extra::fault_tree::{FaultNode, FaultTree, Gate, Verdict};

struct Investigation {
    verdicts: HashMap<SharedString, Verdict>,
}

impl Investigation {
    fn cause(&self, id: &'static str, label: &'static str, evidence: &'static str) -> FaultNode {
        let node = FaultNode::new(id, label);
        match self.verdicts.get(id) {
            Some(verdict) => node.verdict(*verdict, evidence),
            None => node,
        }
    }
}

impl Render for Investigation {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = FaultNode::new("emails", "Welcome emails stopped going out").gate(
            Gate::Any,
            vec![
                self.cause("key", "The mail API key was rotated", "Key age is 2 days"),
                self.cause(
                    "queue",
                    "The send queue is stuck",
                    "Oldest job is 3 hours old",
                ),
                self.cause(
                    "template",
                    "The template fails to render",
                    "Preview renders fine",
                ),
            ],
        );
        let view = cx.entity();
        FaultTree::new("email-outage", root).on_verdict(move |id, verdict, _window, cx| {
            view.update(cx, |this, cx| {
                this.verdicts.insert(id.clone(), verdict);
                cx.notify();
            });
        })
    }
}
```

## API reference

### FaultTree

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `FaultTree::new` | `(impl Into<ElementId>, FaultNode)` | none | The tree, with the failure as its root node. |
| `on_verdict` | `Fn(&SharedString, Verdict, &mut Window, &mut App)` | none | Called with a leaf's id and the verdict picked from its buttons. |
| Styled methods | `Styled` | full width, at most 680 px | Width, margins and other layout from GPUI. |

### FaultNode

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `FaultNode::new` | `(id, label)` | open | A cause, identified by `id` and described by `label`. |
| `verdict` | `(Verdict, impl Into<SharedString>)` | `Verdict::Open` | What is known about a leaf and the evidence for it, shown under the label. |
| `gate` | `(Gate, Vec<FaultNode>)` | `Gate::Any`, no causes | How the causes below combine, and the causes themselves, as deep as needed. |
| `standing` | `-> Verdict` | none | The verdict that follows from the leaves below, through the gates. |
| `open_leaves` | `-> usize` | none | How many leaves are still unchecked. |

`Verdict` is `Open`, `Confirmed` or `RuledOut`. `Gate::Any` holds as soon
as one cause is confirmed and fails once every cause is ruled out;
`Gate::All` holds only when every cause is confirmed and fails as soon as one
is ruled out. A verdict set on a node with causes overrides what its gate
would say.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the cards, then the **Confirm**, **Rule out** and **Reopen** buttons in the panel |
| `Shift` + `Tab` | Moves back through those buttons |
| `Enter` or `Space` | Presses the focused button and reports the verdict, or opens the focused card |
| `Down` / `Up` | On a card: moves to the next or the previous card, the root first and then each branch in turn, and opens it |
| `Home` / `End` | On a card: moves to the root or the last card and opens it |
| `Escape` | Goes back to the root's panel |

## Accessibility

- Every card is a tree item whose name joins its label, its standing and
  its evidence, for example "The output volume was full, Confirmed. The
  volume reported 0 bytes free"
- Verdict buttons are named after the cause they act on, such as "Rule out:
  The job lost write access"
- Standing is never shown by colour alone: each card has a word ("Open",
  "Confirmed", "Ruled out") and an icon, and ruled-out labels are struck
  through

## Motion

- Nothing animates: a new verdict redraws the tree at once
- Ruled-out branches fade to half opacity but stay in place, so the record
  of what was checked is kept
- A confirmed cause gets an outline in the verdict colour, and so does every
  node above it whose gate it satisfies

## Responsive behavior

- The tree fills its container up to 680 pixels wide
- Each level is indented under its parent with a thin rule and a small
  "Any of" or "All of" chip, so deep trees grow downwards rather than
  sideways
- Long labels and evidence wrap onto further lines inside their card
- Colours come from the theme, so light and dark themes both work

## Notes

- Add each suspected cause as soon as it is known, as an open leaf, then
  give it a verdict once it has been checked
- Keep ruled-out causes in the tree; they show what has already been tried
- A node with causes takes its standing from its gate: one confirmed cause
  is enough for "any of", every cause is needed for "all of"
- The header counts the open leaves, says when a cause is confirmed, and
  asks to look wider when every cause has been ruled out

## Integration notes

- Keep verdicts in your own state, keyed by the node id that `on_verdict`
  passes back, and rebuild the nodes on each render
- Use stable, unique node ids: they name the buttons and the cards
- `standing()` and `open_leaves()` work on the nodes alone, so the same
  logic can drive a status line or a notification outside the tree

## Related

- [`AgentRunTree`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_run_tree.rs):
  which agent started which, as a live tree
- [`FindingsFeed`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/findings_feed.rs):
  findings arriving from several checks at once
- [`CheckpointTimeline`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/checkpoint_timeline.rs):
  a run as a line of checkpoints to go back to
- [`TraceTimeline`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs):
  where the time of a run goes, step by step
