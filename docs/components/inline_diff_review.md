# Inline diff review

Suggested edits to a piece of prose, shown in place: the words that would
go are struck through in red, the words that would come are tinted green,
and each change is accepted or rejected on its own, from the keyboard or
with buttons that float at the change.

## Overview

`InlineDiffReview` compares two versions of a text word by word and reads
as one paragraph with every change marked where it sits. One change is
current; Accept and Reject float beside it.
Decided changes settle
into plain text, so the paragraph turns into the result as the review goes
on, and Undo reopens the current one. The footer counts what is left and
offers Accept all and Reject all.

## When to use

- An assistant rewrote an email, a paragraph or a product description and
  a person should approve each edit.
- Actions such as "make it shorter" or "fix the grammar", where most edits
  are small and spread through the text.
- A review step in an agent flow, where the text should change only after
  an explicit yes.

## When not to use

- Source code, logs and other text read line by line: the kit's diff view
  with its gutter suits those.
- A rewrite that changes nearly everything: put the two versions side by
  side instead.
- Live suggestions while someone types: this reviews a finished
  suggestion and is not a text field.

## Usage

Pass the text as it is and the suggested text. On its own the review keeps
its decisions between draws; keep them in your view when you need the
result, and work it out with `resolved_text`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::inline_diff_review::{InlineDiffReview, resolved_text, word_diff};

const CURRENT: &str = "Our office is closed on public holidays and reopens the next working day.";
const SUGGESTED: &str =
    "The office closes on public holidays and opens again the next business day.";

struct HolidayNotice {
    decisions: Vec<Option<bool>>,
}

impl Render for HolidayNotice {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let final_text = resolved_text(&word_diff(CURRENT, SUGGESTED), &self.decisions);
        div()
            .child(
                InlineDiffReview::new("holiday-notice", CURRENT, SUGGESTED)
                    .title("Tone: friendlier")
                    .decisions(self.decisions.clone())
                    .on_decide(move |ix, decision, _window, cx| {
                        view.update(cx, |this, cx| {
                            if let Some(slot) = this.decisions.get_mut(ix) {
                                *slot = decision;
                            }
                            cx.notify();
                        })
                    }),
            )
            .child(final_text)
    }
}
```

Start `decisions` as `vec![None; change_count(&parts)]`, one entry per
change, and add `on_decide_all` so Accept all and Reject all update your
copy too.

## Examples

### Changes worked out by your model

When the model already returns which words change, build the parts
yourself and pass them to `from_parts` instead of diffing two texts.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::inline_diff_review::{DiffPart, InlineDiffReview};

fn listing_edits() -> impl IntoElement {
    let parts = vec![
        DiffPart::Same("Handmade oak desk, ".into()),
        DiffPart::Change {
            removed: "very sturdy".into(),
            added: "solid".into(),
        },
        DiffPart::Same(" and ".into()),
        DiffPart::Change {
            removed: "".into(),
            added: "finished with natural oil, ".into(),
        },
        DiffPart::Same("ships flat.".into()),
    ];
    InlineDiffReview::from_parts("listing-edits", parts).title("Make it shorter")
}
```

### Your own buttons and the diff helpers

`word_diff`, `change_count` and `resolved_text` are public, so buttons of
your own can drive the same decisions the review shows.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::inline_diff_review::{InlineDiffReview, change_count, word_diff};

const BEFORE: &str = "Deliveries arrive within five days.";
const AFTER: &str = "Deliveries arrive in 3 to 5 days.";

struct ShippingCopy {
    decisions: Vec<Option<bool>>,
}

impl ShippingCopy {
    fn new() -> Self {
        Self {
            decisions: vec![None; change_count(&word_diff(BEFORE, AFTER))],
        }
    }
}

impl Render for ShippingCopy {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_2()
            .child(
                InlineDiffReview::new("shipping-copy", BEFORE, AFTER)
                    .decisions(self.decisions.clone()),
            )
            .child(
                Button::new("keep-original")
                    .outline()
                    .label("Keep my wording")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.decisions
                            .iter_mut()
                            .for_each(|slot| *slot = Some(false));
                        cx.notify();
                    })),
            )
    }
}
```

## API reference

### InlineDiffReview

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `InlineDiffReview::new` | `impl Into<ElementId>`, `impl AsRef<str>`, `impl AsRef<str>` | none | Reviews the word-level changes from the first text to the second. |
| `InlineDiffReview::from_parts` | `impl Into<ElementId>`, `Vec<DiffPart>` | none | Reviews a diff made elsewhere. |
| `title` | `impl Into<SharedString>` | `"Suggested edits"`, or `"Changes"` when read only | The heading, such as the action that made the edits. |
| `decisions` | `Vec<Option<bool>>` | kept by the review | One entry per change: `Some(true)` accepted, `Some(false)` rejected, `None` open. |
| `on_decide` | `Fn(usize, Option<bool>, &mut Window, &mut App)` | none | Runs with a change's index and its new decision; `None` when reopened. |
| `on_decide_all` | `Fn(bool, &mut Window, &mut App)` | none | Runs with `true` for Accept all and `false` for Reject all. |
| `read_only` | `bool` | `false` | Shows the changes only: no Accept or Reject, no Accept all or Reject all, no keys that decide, no change marked as current, nothing to click and no Tab stop. For a change already made, such as the detail of a tool call card. |
| `Styled` methods | | | Refine the card; it is at most 560 pixels wide. |

## More API reference

### Diff helpers

| Item | Type | Description |
| --- | --- | --- |
| `DiffPart::Same` | `String` | Text both versions share. |
| `DiffPart::Change` | `removed: String`, `added: String` | Text that changes; either side may be empty for a pure insertion or deletion. |
| `word_diff` | `fn(&str, &str) -> Vec<DiffPart>` | Compares two texts word by word, joining changes that only spaces separate. |
| `change_count` | `fn(&[DiffPart]) -> usize` | How many changes a diff has. |
| `resolved_text` | `fn(&[DiffPart], &[Option<bool>]) -> String` | The text with accepted changes applied; rejected and open ones keep the old words. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves focus to the review, then to the buttons of the current change |
| `Right` / `Down` / `J` | Moves to the next open change, wrapping around |
| `Left` / `Up` / `K` | Moves to the previous open change |
| `Y` / `A` / `Enter` | Accepts the current change and moves on; on a focused button, `Enter` presses that button |
| `N` / `R` / `Backspace` | Rejects the current change and moves on |
| `U` | Reopens the current change |
| `Escape` | Puts the floating choice away until you move or decide; with it away, lets go of focus |

## Accessibility

- The paragraph is a group named after the title and how many changes are
  left, such as "Tone: friendlier, 2 of 4 changes left".
- The Accept and Reject buttons at the current change say which
  change they act on, such as "Accept change 2 of 4".
- Removed words are struck through as well as red, and added words are
  tinted, so color is never the only cue.

## More accessibility

- Pressing a marked change in the paragraph makes it current and focuses
  the review, so pointer and keyboard work on the same change.
- Once every change is decided, the footer says all are reviewed and the
  all buttons are disabled.

## Motion

- Decisions apply at once: a decided change becomes plain text with a
  faint underline on the next draw, with no animation.

## More motion

- The current change is drawn with a stronger tint than the others, and
  its new words are underlined; moving between changes swaps them at once.

## Responsive behavior

- Fills its container up to 560 pixels; the paragraph wraps freely and the
  tints follow the words across lines.

## More responsive behavior

- Colors come from the active theme, light or dark: the danger color for
  removals and the success color for additions.

## Notes

- Pass the person's text first and the rewrite second; `word_diff` groups
  neighbouring removals and additions into one change.
- Ask the model to leave sentences it does not mean to change exactly as
  they were; scattered small edits make a review slow.
- Once every change is decided, store what `resolved_text` returns; open
  changes keep the original words.

## Related

- [Inline diff review source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/inline_diff_review.rs)
- [Approval card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_card.rs):
  asking a person before an agent acts.

## Guides

- Keep people in charge of what an assistant changes: show the edits,
  decide each one, and let Undo reopen any decision.
- When an agent wants to send the edited text somewhere, follow the review
  with an approval step that shows the final version.
