# Loading placeholder

Grey shapes that hold the place of content while it loads, drawn in the
outline of what is coming: lines of text, rows with a picture, a card, a
table or an assistant's answer. A highlight moves across the shapes together. A
screen reader hears a single loading label instead of every shape.

## When to use

- A list, table, card or panel that is waiting for its data, so the layout
  keeps its shape and nothing jumps when the data arrives
- Content whose rough form you know ahead of time: pick the shape closest
  to it
- One area loading as a whole, announced once under a label such as
  "Loading invoices"

## When not to use

- A single action that is running: put a `Spinner` in the button or row
- An assistant that is thinking or writing its reply: show a working
  indicator for the reply instead
- Data that never arrived: an `Empty` panel that suggests what to do next
  serves better than shapes that stay forever

## Usage

Show the placeholder while your data is missing and the real rows once it
is there. `repeat` stacks the shape, which suits a list of the same rows.

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::loading_placeholder::{LoadingPlaceholder, PlaceholderShape};

struct Contact {
    name: SharedString,
    email: SharedString,
}

fn contacts(loaded: Option<&[Contact]>) -> AnyElement {
    match loaded {
        None => LoadingPlaceholder::new("contacts-loading", PlaceholderShape::MediaRow)
            .repeat(4)
            .label("Loading contacts")
            .into_any_element(),
        Some(contacts) => v_flex()
            .gap_4()
            .children(contacts.iter().map(|contact| {
                v_flex()
                    .child(contact.name.clone())
                    .child(contact.email.clone())
            }))
            .into_any_element(),
    }
}
```

## API reference

### LoadingPlaceholder

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `LoadingPlaceholder::new` | `(impl Into<ElementId>, PlaceholderShape)` | none | One placeholder of the given shape; the id keys its animation. |
| `repeat` | `usize` | `1` | Stacks the shape this many times, as for a list. |
| `label` | `impl Into<SharedString>` | `"Loading"` | What is loading, announced once to screen readers. |
| `Styled` methods | `StyleRefinement` | none | Width, padding and other layout; the placeholder fills its width by default. |

### PlaceholderShape

| Variant | Type | Default | Description |
| --- | --- | --- | --- |
| `Lines` | `usize` | none | A paragraph of this many uneven lines, the last one short. |
| `MediaRow` | none | none | A round picture beside a title and a line, as in a list of people. |
| `Card` | none | none | A picture above a title and two lines. |
| `Table` | `{ rows: usize, columns: usize }` | none | A header and this many rows and columns. |
| `Answer` | `usize` | none | An assistant's answer: a small mark beside this many paragraphs. |
| `List` | `usize` | none | Rows of a small icon, a title and trailing meta, divided by hairlines. |
| `Cards` | `usize` | none | Cards side by side, this many across. |

## Accessibility

- The shapes themselves say nothing to a screen reader
- The placeholder is a progress indicator named by its label, so it is
  announced once with what is loading
- Replace the placeholder with the real content when it arrives, and the
  announcement goes with it

## Motion

- After 150 ms the shapes fade in over 300 ms. Brief waits can finish
  before the placeholder appears.
- Each highlight moves from left to right for 960 ms and rests for
  640 ms. All shapes in a group share one clock.
- Reduced motion shows the shapes immediately and keeps them still.

## Responsive behavior

- The placeholder takes the full width it is given, and its line widths
  are shares of that width, so it narrows with its container
- Colours come from the active theme, so light and dark themes work
  without extra code

## Related

- [`Skeleton`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/skeleton.rs):
  one block sized with `Styled` methods, for shapes of your own
- [`Spinner`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/spinner.rs):
  a turning indicator for work running right now
- [`Empty`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/empty.rs):
  what to show when there is nothing to load
- [`LoadingPlaceholder`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/loading_placeholder.rs):
  the source of this component

## Overview

Placeholders for answers, lists, tables and cards while they load. One
component covers every shape through `PlaceholderShape`, and the kit's
`Skeleton` fills in for anything those shapes do not cover.

## Usage with your data

While a reply streams in, hold its place with the answer shape. For a shape
of your own, build it from `Skeleton` blocks and put the loading label on
one of them.

```rust
use isonomic_ui::component::skeleton::Skeleton;
use isonomic_ui::component::{h_flex, v_flex};
use isonomic_ui::*;
use isonomic_ui_extra::loading_placeholder::{LoadingPlaceholder, PlaceholderShape};

fn reply(text: Option<SharedString>) -> AnyElement {
    match text {
        Some(text) => div().child(text).into_any_element(),
        None => LoadingPlaceholder::new("reply-loading", PlaceholderShape::Answer(2))
            .label("Loading reply")
            .into_any_element(),
    }
}

fn history_rows() -> impl IntoElement {
    v_flex()
        .gap_2()
        .child(
            Skeleton::new()
                .loading_label("history", "Loading history")
                .h_8()
                .w_full(),
        )
        .children((0..5).map(|_| {
            h_flex()
                .gap_2()
                .child(Skeleton::new().circle(px(24.)))
                .child(Skeleton::new().h_8().flex_1())
        }))
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Skeleton::new` | none | none | One block; give it a size with `Styled` methods. Silent to screen readers. |
| `Skeleton::loading_label` | `(impl Into<ElementId>, impl Into<SharedString>)` | none | Announces the loading state on this block, once for its group. |
| `Skeleton::circle` | `impl Into<Pixels>` | none | A round block this many pixels across, for an avatar or an icon. |
| `Skeleton::secondary` | none | none | A fainter colour, for shapes behind the main ones. |
| `PlaceholderShape::Lines` | `usize` | none | The number of text lines in a paragraph placeholder. |
| `PlaceholderShape::Card` | none | none | A card placeholder with its picture area. |
