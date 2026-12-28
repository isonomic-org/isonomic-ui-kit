# Quick decision list

A card of open questions that each take one of two answers. Picking an
answer shows a brief confirmation in its place; once that has been read the
row collapses and the following question unfolds, until the card reads "All caught up".

## When to use

- A dashboard or an agent needs a quick yes or no from a person before it
  carries on.
- Approvals, renewals and alerts that one click can settle.

## When not to use

- A decision that needs a form or a few paragraphs of context: link to a
  page of its own instead.
- News that asks for no answer: a toast or an activity feed fits better.

## Usage

Add a `QuickDecision` per open question to a [`QuickDecisionList`] and save
each answer in `on_decide`. A decision answers "Yes" or "No" unless
`answers` names the two buttons, main answer first. The list remembers
which rows were answered for as long as its id stays the same.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::quick_decision_list::{DecisionAnswer, QuickDecision, QuickDecisionList};

fn inbox() -> impl IntoElement {
    QuickDecisionList::new("approvals")
        .decision(
            QuickDecision::new("seats", "Add three seats to the support plan?")
                .detail("Billed monthly from the next invoice")
                .answers("Add seats", "Not now"),
        )
        .decision(
            QuickDecision::new("export", "Allow the nightly export to the archive?")
                .detail("Runs at 02:00, about 4 GB"),
        )
        .decision(
            QuickDecision::new("purge", "Delete drafts older than ninety days?")
                .answers("Delete", "Keep them")
                .collapsed(true),
        )
        .on_decide(|id, answer, _window, _cx| {
            let accepted = answer == DecisionAnswer::Primary;
            println!("{id}: accepted = {accepted}");
        })
}
```

## API reference

### QuickDecisionList

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `QuickDecisionList::new` | `impl Into<ElementId>` | required | An empty card; the id keys which rows have been answered. |
| `decision` | `QuickDecision` | none | Adds one decision. |
| `decisions` | `impl IntoIterator<Item = QuickDecision>` | none | Adds several decisions at once. |
| `on_decide` | `Fn(&SharedString, DecisionAnswer, &mut Window, &mut App)` | none | Runs with the decision's id and `Primary` or `Secondary` when an answer is picked. |
| `on_skip` | `Fn(&SharedString, &mut Window, &mut App)` | none | Offers Skip beside each decision's answers and runs with its id; a skipped decision says so for a moment, then leaves like an answered one. |
| `moved_on` | `bool` | `false` | The person sent a new message instead: every decision still waiting says it was not answered and takes no input. |
| `unanswered` | `Option<Unanswered>` | `None` | Shows why the decisions still waiting take no answer: moved on from, `Expired` or `Withdrawn`. The heading names the cause; answered decisions keep their answers. `moved_on(true)` is the same as `MovedOn`. |
| `writing` | `bool` | `false` | Draws the card while its input is still arriving: titles and details not known yet (empty) are bars the height of their line. Answers and skip are off until it is written. |

The card also takes `Styled` methods for its outer box.

### QuickDecision

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `QuickDecision::new` | `(id, title)` | required | A question, answered "Yes" or "No" by default. |
| `detail` | `impl Into<SharedString>` | none | Short context under the title. |
| `answers` | `(primary, secondary)` | `"Yes"`, `"No"` | The labels of the filled and the outlined button. |
| `collapsed` | `bool` | `false` | Starts folded to one quiet line that opens when pressed, and opens by itself when the rows above it are answered. |
| `answered` | `Option<DecisionAnswer>` | `None` | Draws the decision frozen with this answer: open, read-only, the answer marked, kept in the list rather than leaving. A list whose decisions all carry answers is headed "Answered". |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves between the answer buttons and the folded decisions. |
| `Enter` or `Space` | Picks the focused answer, or opens the focused folded decision. |
| `Escape` | With `on_skip`, skips the decision whose answers have the keyboard. |

## Accessibility

- The heading counts what is waiting in words, "2 need your input", and
  changes to "All caught up" when nothing is left.
- The confirmation after an answer repeats the answer picked, with a check
  icon beside it, so it does not rely on colour.
- A status line announces each answer as soon as it is picked, such as
  "Answered: Refund", and keeps saying it after the row has left, until the
  next answer or skip.
- Folded decisions announce that they are collapsed.

## Motion

- An answer becomes a confirmation for about a second; after that its row
  shrinks to nothing and any decision that was folded below it unfolds.
- The heading's colour moves from warning to success as the last decision
  is answered.
- With reduced motion on, rows change at once instead of folding.

## Responsive behavior

- The card follows the active theme, so light and dark themes need no
  extra setup. Rows stretch to the width you give the card.

## Related

- [Metric change list](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/metric_change_list.rs):
  what moved since last time, one measure per row with its trend.
- [Grouped setup checklist](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/grouped_setup_checklist.rs):
  onboarding tasks in folding groups, with overall progress.
- [Source of the list](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/quick_decision_list.rs).

## Guides

- An agent dashboard: what runs, who started it, what waits on a person and
  what it cost. This list covers what waits on a person.
- Keeping people in control: use this list for one-click answers, and an
  approval card when the person should see the full action first.
- Before an agent acts: decisions that carry risk or need detail belong on
  an approval card or a page of their own, not in a quick answer.
- Delegated work: pair the list with progress and a reviewable result, so
  the person sees why each question is being asked.
