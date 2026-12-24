# Review queue workspace

`ReviewQueueWorkspace` is a place to sign off what assistants propose, one
proposal at a time with the riskiest first. The queue runs down the left,
sorted by risk and then by age. The current proposal fills the right: who
proposed it, why, and every field or file it would change, before and
after. Filters above the queue show only what is high risk or skipped. Approve, Reject and Skip sit on single keys, so a reviewer
can clear the whole queue without touching the mouse.

## When to use

- People approving what assistants produced, in volume, one item after
  another: payments, record merges, data fixes, refunds
- When the reviewer needs to see why the assistant wants a change, not just
  what it wants
- Queues where the riskiest items, and then the oldest, must come first

## When not to use

- A board of background tasks and their status: use the task inbox board
- A few yes-or-no questions answered in passing: use the quick decision
  list
- A single action that waits for a go: use the approval card
- An assistant requesting permission for a tool or scope: use the
  permission prompt
- An agent laying out its options and their consequences: use the option
  tree

## Usage

The workspace is an element built from your proposals on every render.
Keep the proposals and the current id in your view; record each decision
in `on_decide` and move on with `next_open`, which finds the next proposal
still waiting in the queue's order.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::review_queue_workspace::{
    Proposal, ProposalRisk, ProposedChange, ReviewQueueWorkspace, next_open,
};

struct Approvals {
    proposals: Vec<Proposal>,
    current: Option<SharedString>,
}

impl Approvals {
    fn new() -> Self {
        let proposals = vec![
            Proposal::new("refund-881", "Refund order 881 in full", ProposalRisk::High)
                .reason("The parcel was returned unopened within the window.")
                .from("Returns assistant", "4 min", 1)
                .change(ProposedChange::new("Refund", None, "86.00 to the card")),
            Proposal::new("tag-vip", "Tag 12 customers as VIP", ProposalRisk::Low)
                .reason("Each spent more than 2,000 this year.")
                .from("CRM assistant", "40 min", 2)
                .change(ProposedChange::new("Tag", Some("none"), "VIP")),
        ];
        Self {
            proposals,
            current: None,
        }
    }
}

impl Render for Approvals {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        ReviewQueueWorkspace::new("approvals", self.proposals.clone())
            .title("Waiting for review")
            .current(self.current.clone())
            .on_decide(move |id, decision, _window, cx| {
                view.update(cx, |this, cx| {
                    if let Some(item) = this.proposals.iter_mut().find(|p| &p.id == id) {
                        item.decision = decision;
                    }
                    if decision.is_some() {
                        this.current = next_open(&this.proposals, Some(id));
                    }
                    cx.notify();
                })
            })
    }
}
```

## Examples

### Field changes

Each `ProposedChange` is one row: a label, the value now and the value
after. Pass `None` as the old value for a field that is being filled in
for the first time; the row then shows only the new value.

```rust
use isonomic_ui_extra::review_queue_workspace::{Proposal, ProposalRisk, ProposedChange};

fn address_fix() -> Proposal {
    Proposal::new(
        "addr-204",
        "Correct the billing address",
        ProposalRisk::Medium,
    )
    .reason("Three invoices bounced from the old address.")
    .from("Billing assistant", "15 min", 3)
    .change(ProposedChange::new(
        "Street",
        Some("12 Mill Lane"),
        "12 Mill Road",
    ))
    .change(ProposedChange::new("Postcode", Some("BS1 4DJ"), "BS1 4DL"))
    .change(ProposedChange::new("Checked by", None, "Address lookup"))
}
```

### Drive it from outside

`current` decides which proposal fills the right; without it the first
open one in the queue shows. Set it from your own code, for example when a
notification links to a proposal, and follow the reviewer's clicks with
`on_select`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::review_queue_workspace::{Proposal, ReviewQueueWorkspace};

struct LinkedReview {
    proposals: Vec<Proposal>,
    open: Option<SharedString>,
}

impl LinkedReview {
    fn show(&mut self, id: &str, cx: &mut Context<Self>) {
        self.open = Some(SharedString::from(id.to_string()));
        cx.notify();
    }
}

impl Render for LinkedReview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        ReviewQueueWorkspace::new("linked", self.proposals.clone())
            .current(self.open.clone())
            .on_select(move |id, _window, cx| view.update(cx, |this, cx| this.show(id, cx)))
    }
}
```

### Reopening a decision

A decided proposal shows its outcome and a Reopen button; pressing it, or
`U`, calls `on_decide` with `None`. Clear the stored decision there and
the proposal joins the queue again.

```rust
use isonomic_ui_extra::review_queue_workspace::{Proposal, ReviewDecision};

fn record(proposals: &mut [Proposal], id: &str, decision: Option<ReviewDecision>) -> usize {
    if let Some(item) = proposals.iter_mut().find(|p| p.id.as_ref() == id) {
        item.decision = decision;
    }
    proposals.iter().filter(|p| p.decision.is_none()).count()
}
```

## API reference

### ReviewQueueWorkspace

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, Vec<Proposal>)` | none | A workspace for these proposals. |
| `title` | `impl Into<SharedString>` | `"Review queue"` | The heading, also used to name the region. |
| `current` | `Option<SharedString>` | the first open one | The proposal being reviewed. |
| `on_select` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs when a proposal is picked from the queue or reached with `J` and `K`. |
| `on_decide` | `Fn(&SharedString, Option<ReviewDecision>, &mut Window, &mut App)` | none | Runs with a decision, or `None` when one is reopened. |
| `on_edit` | `Fn(&SharedString, &mut Window, &mut App)` | none | Shows an Edit button, and runs when it or `E` is pressed. |
| `Styled` methods | `StyleRefinement` | none | Size and place the workspace like any other element. |

### Proposal

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, title, ProposalRisk)` | none | An open proposal; the title says what it would do. |
| `reason` | `impl Into<SharedString>` | empty | Why, in a sentence or two. |
| `from` | `(source, age, order: u32)` | empty, `0` | Who proposed it and how long ago, as written; `order` ranks proposals of the same risk, lower first. |
| `change` | `ProposedChange` | none | Adds a field it would change. |
| `kind` | `impl Into<SharedString>` | empty | What sort of change it is, such as "Payment". |
| `file` | `ProposedFile` | none | Adds a file it would change, with its lines. |
| `note` | `impl Into<SharedString>` | none | Something its assistant wants the reviewer to know. |
| `based_on` | `(IconName, name)` | none | Adds something it is based on. |
| `decision` | `Option<ReviewDecision>` | `None` | What was decided, if anything. |

### Values and helpers

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ProposedChange::new` | `(label, before: Option<&str>, after)` | none | One field and its old and new values. |
| `ProposedFile::new` | `(path, Vec<FileLine>)` | none | A file and the lines to show; `counts` sets how many go in and out when only part of it is shown. |
| `FileLine` | `Same`, `Removed`, `Added` | none | One line with its number. |
| `ProposalRisk` | `Low`, `Medium`, `High` | none | Easy to undo, worth a careful look, or moves money and cannot be undone. |
| `ReviewDecision` | `Approve`, `Reject`, `Skip` | none | Go ahead, do not, or leave it for later. |
| `queue_order` | `fn(&[Proposal]) -> Vec<usize>` | none | The queue's order: riskiest first, then oldest. |
| `next_open` | `fn(&[Proposal], Option<&str>) -> Option<SharedString>` | none | The next waiting proposal after one, wrapping; skipped ones count only when nothing else is left. |

[`ReviewQueueWorkspace`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/review_queue_workspace.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Focuses the workspace, where the keys below work, then the filters and the buttons |
| `A` | Approves the current proposal |
| `R` | Rejects it |
| `S` | Skips it for now |
| `E` | Edits it first, when `on_edit` is set and it is still undecided |
| `U` | Reopens a decided proposal |
| `J` / `K` | Next and previous proposal in the queue; `Down` and `Up` work too |

## Accessibility

- The workspace is a region named with its title and how many proposals
  are decided, such as "Waiting for review, 3 of 8 decided"
- Every queue row is a list item named with its title, its risk and its
  outcome, and the current one is marked as selected
- The decision buttons show their key and are named with the action and
  the proposal, such as "Approve Refund order 881 in full"
- Old values are struck through and new ones are set heavier, with an arrow
  between them, so the change reads without relying on colour

## Motion

- A decision changes the right side at once: the outcome replaces the
  buttons and the progress bar in the header grows
- Moving to another proposal swaps the content without a transition

## Responsive behavior

- The workspace fills its container up to 820 pixels wide, with the queue
  on the left and the proposal on the right
- Field values wrap under their labels when they are long
- Colors come from the active theme, so light and dark themes work without
  extra setup

## Implementation notes

- Pass every proposal on each render with stable ids; the workspace sorts
  them, and decided ones stay in the queue with their outcome
- Keep `order` in step with how long each proposal has waited, so the
  oldest of the same risk comes first
- Write the reason as what the assistant saw, and give each changed field
  its old value whenever there is one
- Move on with `next_open` after each decision so the reviewer never has
  to look for the next item

## Related

- [Option tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/option_tree.rs):
  a decision laid out as options and their consequences
- [Task inbox board](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/task_inbox_board.rs):
  background tasks and where each one stands
- [Quick decision list](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/quick_decision_list.rs):
  open questions with two fast answers each
- [Approval card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_card.rs):
  one request before an agent acts, with a risk badge and a countdown

## Guides

- Keep people in control of what assistants change: collect the proposals
  in one queue and let the riskiest ones reach a reviewer first
- Show the evidence beside each proposal, and keep every decision
  reversible until the change has actually run
