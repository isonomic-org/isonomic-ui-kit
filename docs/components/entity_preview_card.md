# Entity preview card

A name in running text that shows what it stands for when the pointer rests
on it: a person, a customer, an invoice, an assistant. The name reads as a
link with a dashed underline, so people can tell there is more behind it,
and the card that opens has the same layout every time: a mark for the kind
of thing, its name and a line under it, a status badge, a few label and
value rows and an optional Open button.

## When to use

- To let people peek at what a name refers to while staying where they
  are: an agent, a teammate, a document, a customer account.
- For mentions in summaries, activity feeds, logs and table cells, where
  the full record is a click off but a quick look is usually enough.

## When not to use

- To name an icon button or give a short hint: use a tooltip.
- For forms or choices that need an answer: a popover suits those, since
  it opens on a press and stays open.
- For facts that exist nowhere else: a card that only opens on hover can be
  missed, so keep everything it shows on the page that Open leads to.
- For commands that apply to the hovered item: a context menu fits better.

## Usage

Give the trigger an id, the text to show inline, and an `EntityPreview`
with what the card holds. `on_open` adds an "Open ..." button to the card
and also runs when the focused name is activated with `Enter`.

```rust
use isonomic_ui::component::h_flex;
use isonomic_ui::*;
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::entity_preview_card::{EntityKind, EntityPreview, EntityPreviewCard};

fn handoff_note() -> impl IntoElement {
    let teammate = EntityPreviewCard::new(
        "owner-priya",
        "Priya",
        EntityPreview::new(EntityKind::Person, "Asha Rowan", "Help desk lead, Lisbon")
            .status("On call", Tone::Success)
            .fact("Queue", "14 open tickets")
            .fact("Local time", "16:40"),
    )
    .on_open(|_window, _cx| println!("open Priya's profile"));

    h_flex()
        .flex_wrap()
        .gap_1()
        .child("Escalations go to")
        .child(teammate)
        .child("until Friday.")
}
```

## API reference

### EntityPreviewCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `EntityPreviewCard::new` | `(impl Into<ElementId>, impl Into<SharedString>, EntityPreview)` | none | Creates the trigger from its id, the inline text and the preview behind it. |
| `on_open` | `Fn(&mut Window, &mut App)` | no button | Adds an "Open" button named after the preview, and runs on `Enter` while the name has focus. |
| `EntityPreview::new` | `(EntityKind, impl Into<SharedString>, impl Into<SharedString>)` | none | The kind of thing, its name and the line under the name. |
| `EntityPreview::status` | `(impl Into<SharedString>, Tone)` | none | A badge beside the name, tinted by its tone. |
| `EntityPreview::fact` | `(impl Into<SharedString>, impl Into<SharedString>)` | none | Adds a label and value row; call once per row, in order. |

`EntityKind` picks the mark in the corner of the card:

- `Person`: a person.
- `Company`: a company or customer.
- `Document`: a document such as an invoice.
- `Agent`: an assistant.

The card opens after the pointer rests on the name for 0.6 seconds and
closes 0.3 seconds after it leaves both the name and the card; the kit's
`HoverCard` does the opening and placing. The module also exports
`preview_words`, the whole preview as one line of text.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves focus to the name, which is tinted while focused. |
| `Enter` | Runs `on_open`, when there is one. |

## Accessibility

- The name is a link named by its text, and its description reads out the
  whole preview, such as "Asha Rowan, Help desk lead, Lisbon, On call.
  Queue: 14 open tickets; Local time: 16:40". Keyboard and screen reader
  users get the facts without the card opening.
- Inside the card, the content is a named group and the Open button names
  the thing it opens.
- The status badge carries its words, so it does not rely on colour.

## Motion

- The card appears and disappears at once, after its short open and close
  waits, so passing the pointer over a list of names opens nothing.

## Responsive behavior

- The card is 280 pixels wide; long names, subtitles and values are cut
  short with an ellipsis instead of wrapping.
- The card opens under the name, centred on it, in a layer above the page,
  so a container's clipping does not cut it.
- Colours come from the active theme, so light and dark modes follow the
  rest of the app.

## Related

- [Hover card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/hover_card.rs):
  the kit's card that opens on hover, for content of your own.
- [Tooltip](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/tooltip.rs):
  a short label for one control.
- [Popover](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/popover.rs):
  a floating card that opens on a press.
- [Identity avatar](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/identity_avatar.rs):
  a person's or agent's mark.
- [Source of the card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/entity_preview_card.rs).
