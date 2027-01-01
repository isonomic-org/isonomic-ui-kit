# Recommendation card

A card that suggests one option, says why it fits and how sure the
suggestion is, offers the other options as alternatives, and lets people
accept it with a way to undo.

## When to use

- Suggesting the next step that an app or an assistant believes is best,
  while leaving people free to pick something else
- Settings that are rarely changed but deserve a nudge, such as a sync mode
  or a backup schedule

## When not to use

- Choices with no clear favourite: show the options side by side instead,
  for example with
  [`VariantComparisonCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/variant_comparison_card.rs)

## Usage

The first option added is the recommendation and the others become
alternatives. `on_accept` and `on_undo` receive the id of the option.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::recommendation_card::{
    Confidence, RecommendationCard, RecommendationOption,
};

fn image_format() -> impl IntoElement {
    RecommendationCard::new("image-format")
        .title("Image format")
        .option(
            RecommendationOption::new("webp", "WebP")
                .reason("Your photos shrink by about a third with no visible loss.")
                .confidence(Confidence::High),
        )
        .option(
            RecommendationOption::new("png", "PNG")
                .reason("Lossless, but files stay large.")
                .confidence(Confidence::Low),
        )
        .on_accept(|id, _window, _cx| println!("switched to {id}"))
        .on_undo(|id, _window, _cx| println!("went back from {id}"))
}
```

## Recorded decisions

Pass `accepted("csv")` with the same option ids used when the decision was
made. The matching option's reason and status stay visible even if the
options have changed order. An unknown id falls back to the recommendation
without an accepted status. Use `read_only(true)` for unanswered history.
Both modes keep the heading available to show or hide details and remove
all choices, Accept and Undo.

## API reference

### RecommendationCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `RecommendationCard::new` | `impl Into<ElementId>` | none | An empty card; with no options it renders nothing. |
| `option` | `RecommendationOption` | none | Adds an option; the first one is recommended, the rest are alternatives. |
| `accepted` | `impl Into<SharedString>` | none | Show a recorded decision by option id. |
| `read_only` | `bool` | `false` | Hide decision controls. A recorded answer takes precedence. |
| `accept_label` | `impl Into<SharedString>` | automatic | Replace the words on the accept button. |
| `on_accept` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs with the option's id when it is accepted. |
| `on_undo` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs with the option's id when an accept is undone. |
| `default_open` | `bool` | `true` | Whether the reason is visible at first. |
| `writing` | `bool` | `false` | Draws the card while its input is still arriving: the title, label and reason not known yet (empty) are bars the height of their line. Accept and Alternatives are shown but off until it is written. |
| `title` | `impl Into<SharedString>` | `"Recommendation"` | The heading of the card. |
| `icon` | `impl Into<Icon>` | built-in mark | Replaces the mark before the heading. |
| Styled methods | `Styled` | none | Width and margins of the card. |

### RecommendationOption

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `RecommendationOption::new` | `(id, label)` | none | An option; the label is also used in the accept button, as in "Accept WebP". |
| `reason` | `impl Into<SharedString>` | empty | One sentence on why this option fits. |
| `point` | `impl Into<SharedString>` | none | Add one of up to four supporting lines under the reason. |
| `confidence` | `Confidence` | `Unknown` | `Unknown`, `Low`, `Medium` or `High`, drawn as three rising bars. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Enter` or `Space` | Folds or unfolds the card, opens the alternatives, or accepts |
| `Escape` | Closes the list of alternatives |

## Accessibility

- The heading is a button that reports whether the card is expanded, and
  the alternatives open as a menu with a check beside the option on show
- The confidence is written in words beside the bars, such as "High
  confidence"

## Motion

- The card rests on the kit's soft card shadow; picking an alternative
  swaps the reason and the label of the accept button in place

## Responsive behavior

- Colours come from the active theme and follow it between light and dark

## Related

- [`QuickDecisionList`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/quick_decision_list.rs):
  open decisions with two quick answers each
- [`CommentThread`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/comment_thread.rs):
  one comment with its replies, where an assistant can report what it did
