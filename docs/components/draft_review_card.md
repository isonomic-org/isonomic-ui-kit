# Draft review card

A message that an assistant wrote and a person checks before it leaves.
The record it concerns heads the card; below it the reviewer can pick
another recipient, switch the tone, edit the wording in place and drop the
attachment, then send or discard. Either way the card folds into a
single-line receipt that can be undone.

## When to use

- Flows with a person in the loop, where an assistant prepares a message
  and someone signs it off: renewals, payment reminders, follow-ups
- Queues of outreach waiting for review, with one card per customer or
  record

## When not to use

- Composing long messages from nothing: give people a full editor
- Messages that go out with no review at all: a plain activity row is
  enough to record them

## Usage

The card is an entity that keeps the reviewer's edits. Build it once with
the record, the people it may go to and one or more tones, then listen for
`DraftReviewEvent` to learn what was decided.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::draft_review_card::{
    DraftContact, DraftReviewCard, DraftReviewEvent, DraftTone,
};

struct Renewals {
    card: Entity<DraftReviewCard>,
    _decided: Subscription,
}

impl Renewals {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let card = cx.new(|cx| {
            DraftReviewCard::new(window, cx)
                .reference("PLAN-0417")
                .account("Bluefin Studios")
                .amount("€3,600")
                .status("Renews Friday")
                .author("Renewals assistant")
                .contact(DraftContact::new(
                    "Priya Natarajan",
                    "priya@bluefin.example",
                ))
                .attachment("Renewal-offer.pdf")
                .link("See the offer", "https://billing.example/offers/0417")
                .tone(DraftTone::new("Friendly", |to| {
                    format!(
                        "Hi {}, your plan renews on Friday. The offer is attached.",
                        to.first_name()
                    )
                }))
        });
        let _decided = cx.subscribe(&card, |_this, _card, event: &DraftReviewEvent, _cx| {
            if let DraftReviewEvent::Send(draft) = event {
                println!("send to {}: {}", draft.to.address, draft.body);
            }
        });
        Self { card, _decided }
    }
}

impl Render for Renewals {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.card.clone()
    }
}
```

## API reference

### DraftReviewCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `DraftReviewCard::new` | `(&mut Window, &mut Context<Self>)` | empty | A card with no record, contacts or tones yet. |
| `reference` | `impl Into<SharedString>` | none | The record the message is about, such as an invoice number. |
| `account` | `impl Into<SharedString>` | none | The account or company, under the reference. |
| `amount` | `impl Into<SharedString>` | none | An amount already formatted, on the right of the header. |
| `status` | `impl Into<SharedString>` | none | A chip beside the reference. |
| `author` | `impl Into<SharedString>` | none | Who wrote the draft, in the bottom row. |
| `contact` | `DraftContact` | none | Someone it may go to; the first one added is picked at the start. |
| `attachment` | `impl Into<SharedString>` | none | A file name; the reviewer can remove it and add it back. |
| `tone` | `DraftTone` | none | One way of wording the message; the first one shows at the start. |
| `link` | `(impl Into<SharedString>, impl Into<SharedString>)` | none | A label and address appended to the text. |
| `body` | `SharedString` | none | Reads the current text: the hand-edited one, or the tone's. |
| `answered` | `DraftOutcome` | none | Starts the card frozen as `Sent` or `Discarded`. |
| `set_answered` | `(Option<DraftOutcome>, &mut Context<Self>)` | `None` | Freezes the card on what became of the draft: its receipt, read-only, with no undo. This is how a decided draft is drawn again from history; `None` opens it again. |
| `set_unanswered` | `(Option<Unanswered>, &mut Context<Self>)` | `None` | Shows why the draft takes no decision any more, such as `Expired` or `Withdrawn`, in place of its controls. |
| `frozen` | `-> bool` | `false` | Whether the card is decided for good or not decided for a reason; a frozen card takes no input. |

`DraftContact::new(name, address)` builds a recipient; `first_name` gives
the first word of the name for a greeting. `DraftTone::new(label, body)`
takes a closure that writes the text for whichever contact is picked, so a
tone can greet each person by name.

### DraftReviewEvent

| Variant | Carries | Description |
| --- | --- | --- |
| `Send` | `ReviewedDraft` | Send was pressed. The receipt offers an undo, so hold the message back for a moment if it must be possible to take it back. |
| `Discard` | none | The draft was thrown away. |
| `Undo` | none | Sending or discarding was undone and the draft is open again. |

`ReviewedDraft` holds `to` (the `DraftContact`), `body` (the final text) and
`attachment` (`None` when the reviewer removed it).

Source: [`DraftReviewCard`].

[`DraftReviewCard`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/draft_review_card.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Cmd+Enter` / `Ctrl+Enter` | Sends the message from the text editor. |
| `Escape` | Leaves the editor and keeps what was typed. |

## Accessibility

- Choosing the recipient happens through a button with a menu of the
  contacts
- Each tone is a toggle button that shows which one is chosen
- The message reads as plain text; pressing it or the edit button swaps in
  a text area
- After a decision the receipt line names what happened and offers an Undo
  button

## Motion

- While the message is being sent, a small spinner shows on the Send button
- The card then folds into its one-line receipt
- Choosing another tone or recipient swaps the text at once

## Responsive behavior

- The card fills its container up to 480 pixels wide
- Long recipient names end in an ellipsis
- Colours come from the active theme, so light and dark follow the
  application

## Guides

Before an assistant acts on someone's behalf, the review step should show
exactly what will happen: who receives the message, the full text and what
is attached. Keep the decision reversible for a short while with the undo
on the receipt, and only hand the message to your mail service once that
window has passed.

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::draft_review_card::{DraftReviewCard, DraftReviewEvent, ReviewedDraft};

struct Outbox {
    pending: Option<(ReviewedDraft, Task<()>)>,
}

impl Outbox {
    fn on_card(&mut self, event: &DraftReviewEvent, cx: &mut Context<Self>) {
        match event {
            DraftReviewEvent::Send(draft) => {
                let send = cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_secs(5)).await;
                    let _ = this.update(cx, |this, _cx| {
                        if let Some((draft, _)) = this.pending.take() {
                            println!("delivering to {}", draft.to.address);
                        }
                    });
                });
                self.pending = Some((draft.clone(), send));
            }
            DraftReviewEvent::Undo | DraftReviewEvent::Discard => self.pending = None,
        }
    }

    fn watch(card: &Entity<DraftReviewCard>, cx: &mut Context<Self>) -> Subscription {
        cx.subscribe(card, |this, _card, event, cx| this.on_card(event, cx))
    }
}
```
