# Status badge

A small pill that carries a state in a word and a colour: one of five soft
tones, an optional dot or icon in front, a halo that pulses while something
is in progress, a count capped at a limit such as "99+", and a remove
button for filters and tags.

## When to use

- Where a run, task or agent stands, shown on its row or card: Running,
  Needs review, Paid, Failed
- A count beside a title or in a sidebar, such as items waiting, capped so
  it never grows wide
- A short kind or stage that is not a state, such as Beta or Draft, in the
  neutral tone
- Work that is happening right now: a live badge pulses a halo around its dot
- A removable filter, with a close button that has a name of its own

## When not to use

- Something people press to act: use a button
- A number or dot pinned to the corner of an icon or avatar: use the kit's
  badge
- A longer message about what happened: use a notification or an alert
- A person or an agent: use an avatar

## Usage

Map each state of your own to a badge once and reuse it on every row.

```rust
use isonomic_ui::component::h_flex;
use isonomic_ui::*;
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::status_badge::StatusBadge;

#[derive(Clone, Copy)]
enum Shipment {
    Packing,
    OnHold,
    Delivered,
    Lost,
    Waiting,
}

fn shipment_badge(id: usize, state: Shipment) -> StatusBadge {
    let id = ("shipment", id);
    match state {
        Shipment::Packing => StatusBadge::new(id, "Packing").tone(Tone::Info).live(true),
        Shipment::OnHold => StatusBadge::new(id, "On hold").tone(Tone::Warning).dot(),
        Shipment::Delivered => StatusBadge::new(id, "Delivered").tone(Tone::Success),
        Shipment::Lost => StatusBadge::new(id, "Lost").tone(Tone::Danger),
        Shipment::Waiting => StatusBadge::new(id, "Waiting"),
    }
}

fn shipment_row(id: usize, name: SharedString, state: Shipment) -> impl IntoElement {
    h_flex()
        .gap_3()
        .child(div().flex_1().min_w_0().truncate().child(name))
        .child(shipment_badge(id, state))
}
```

## Examples

### Count

An empty label centers the count on its own. Screen readers get the full number even when the badge shows a capped value.

`count` adds a number after the label, written as the cap followed by a
plus once it passes `max`.

```rust
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::status_badge::StatusBadge;

fn to_review(waiting: u32) -> StatusBadge {
    StatusBadge::new("to-review", "To review")
        .tone(Tone::Warning)
        .count(waiting, 99)
}
```

### With an icon

Lead with any icon in the badge's colour, or with the tone's own icon
through `tone_icon()`.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::status_badge::StatusBadge;

fn scheduled() -> StatusBadge {
    StatusBadge::new("scheduled", "Scheduled").icon(IconName::Time)
}

fn verified() -> StatusBadge {
    StatusBadge::new("verified", "Verified")
        .tone(Tone::Success)
        .tone_icon()
}
```

## API reference

### StatusBadge

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, impl Into<SharedString>)` | neutral, small | An id and the word or two the badge shows. |
| `tone` | `Tone` | `Tone::Neutral` | `Neutral`, `Info`, `Success`, `Warning` or `Danger`: a pale tint, its text in a stronger shade of it. |
| `solid` | `bool` | `false` | Fills the pill with the tone instead of tinting it. |
| `medium` | none | small | 22px tall with 12px text and a 13px icon, instead of the 20px pill. |
| `dot` | none | none | A still dot in the tone before the label. |
| `live` | `bool` | `false` | A dot that pulses for work in progress; it takes the place of any dot or icon. |
| `icon` | `impl Into<Icon>` | none | An icon before the label, drawn in the tone. |
| `tone_icon` | none | none | Leads with the tone's own icon, whatever the tone is. |
| `count` | `(count: u32, max: u32)` | none | A number after the label; above `max` it reads as `max` with a plus. |
| `on_remove` | `Fn(&mut Window, &mut App)` | none | Adds a small close button and calls this when it is pressed. |

The badge implements `Styled`. The module also exports `capped`, which
writes a count the way the badge does, `tone_icon`, the icon each tone
leads with, and `spoken_label`, what a screen reader hears.

## Accessibility

- The badge is a status named by its label, its count, and "in progress"
  while live, so a row reads as "Nightly backup, Delivered"
- The word carries the state; the colour, dot and icon only repeat it
- The close button is its own tab stop named "Remove" and the label;
  Enter or Space presses it, and Delete or Backspace remove the badge too
- Each tone's text is the strong shade of its colour on a light tint of the
  same colour, in light and dark themes

## Motion

- A live badge keeps its dot steady while a halo expands and fades every 1.8 seconds. Reduced motion hides the halo.
- The close button's tint fades in under the pointer

## Responsive behavior

- Stays on one line; put it after a label that truncates so the badge
  keeps its full word
- Colours follow the active theme, light or dark

## Notes

- Decide the mapping from your states to tones once, for example running
  to info and live, waiting to warning with a dot, finished to success,
  failed to danger and queued to neutral, and use it everywhere
- One coloured badge per row reads best; several side by side compete for
  attention

## Related

- Badge: a count or dot pinned on another element
- Avatar: a person's picture or initials, with a status dot
- Tag: a plain label chip, also in a monospaced style
- Spinner: a turning mark for work in progress

## Overview

Tinted pills for states in five tones, each able to lead with a dot or an
icon. For names that are not states, such as a model or a branch, use the
kit's `Tag` in its monospaced style next to the badge.

## Usage with your data

```rust
use isonomic_ui::component::tag::Tag;
use isonomic_ui::component::{IconName, h_flex};
use isonomic_ui::*;
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::status_badge::StatusBadge;

struct Job {
    id: u64,
    model: SharedString,
    finished: bool,
}

fn job_line(job: &Job) -> impl IntoElement {
    let badge = if job.finished {
        StatusBadge::new(("job", job.id as usize), "Finished")
            .tone(Tone::Success)
            .icon(IconName::CircleCheck)
    } else {
        StatusBadge::new(("job", job.id as usize), "Working")
            .tone(Tone::Info)
            .live(true)
    };
    h_flex()
        .gap_2()
        .child(badge)
        .child(Tag::secondary().mono().child(job.model.clone()))
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `tone` | `Tone` | `Tone::Neutral` | Tint and text colour; always pair it with a word. |
| `medium` | none | small | 22px tall instead of 20px. |
| `icon` | `impl Into<Icon>` | none | A leading icon from the kit's icon set. |
| `dot` | none | none | A leading dot instead of an icon. |

Source: [`status_badge.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/status_badge.rs)
