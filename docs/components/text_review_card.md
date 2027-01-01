# Text review card

Ask for a decision on a piece of writing before using it. The card works
for a summary, a reply, a description or any draft without a recipient.

## Usage

```rust
use isonomic_ui::*;
use isonomic_ui_extra::text_review_card::{TextReviewCard, TextReviewEvent};

fn review() -> impl IntoElement {
    TextReviewCard::new("summary", "Review the summary", "Pin a view to the sidebar.")
        .purpose("For the release notes")
        .on_event(|event, _, _| match event {
            TextReviewEvent::Approve => println!("Use the original"),
            TextReviewEvent::Edit(text) => println!("Use {text}"),
            TextReviewEvent::Reject => println!("Declined"),
            TextReviewEvent::Skip => println!("Skipped"),
        })
}
```

## Props

| Method | What it does |
| --- | --- |
| `TextReviewCard::new(id, title, draft)` | Start a review with a stable id. Use a different id for each new draft. |
| `purpose(text)` | Add one line below the heading. |
| `on_event(handler)` | Enable decisions. The handler receives the event, window and app. |
| `writing(true)` | Disable decisions while the text arrives. The preview keeps its height and longer drafts scroll inside it. Pass empty strings for any pending lines. |
| `answered(answer)` | Replace the controls with a recorded `TextReviewAnswer` of `Approved`, `Edited` or `Rejected`. |
| `unanswered(reason)` | Replace the controls with the shared `common::Unanswered` explanation. |

## Editing and history

Tab to Edit and press Enter or Space. The text field opens with the
current draft. Cancel or Escape discards local changes and returns focus
to Edit. Save changes reports the new text once. The host keeps the
decision, then draws the card with the final text and `answered`. For a
skip, use `unanswered(Unanswered::Skipped)`.
