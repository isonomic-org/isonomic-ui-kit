# Tooltip

A small label that appears when the pointer rests on an element, or when a
control gets keyboard focus. It can hold text or any element, show the
keyboard shortcut of an action, and open on different sides of its trigger.

## Mobile behavior

On iOS and Android the tooltips drawn by the kit's overlay are switched
off. Components may keep their tooltip settings, but on those platforms
every action still needs a visible or accessible label. GPUI's own
`.tooltip()` on an element, as in the first example below, does not go
through the overlay, so this rule does not turn it off.

## Requires Root

Tooltips set through a kit component, for example `Button::tooltip` or
`Switch::tooltip`, are painted by the window's `Root`. When the top view of
a window is something else, as in a test that opens one view by itself, they
silently never show. Put the view inside a `Root` to fix it. GPUI's plain
`.tooltip()` works without one.

## Import

```rust
use isonomic_ui::component::tooltip::{Tooltip, TooltipDefaults};
```

## Usage

### Text tooltip on any element

Give the element an id, then build the tooltip in the closure.

```rust
use isonomic_ui::component::tooltip::Tooltip;
use isonomic_ui::*;

fn hint() -> impl IntoElement {
    div()
        .id("quota-hint")
        .child("Quota: 82%")
        .tooltip(|window, cx| Tooltip::new("Resets on the first of the month").build(window, cx))
}
```

### Button with a tooltip

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

fn publish() -> impl IntoElement {
    Button::new("publish")
        .label("Publish")
        .tooltip("Make this page visible to everyone")
}
```

### Tooltip with an action's shortcut

`tooltip_with_action` looks up the key bound to the action in the given
context and shows it after the text.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

actions!(notes, [ArchiveNote]);

fn archive() -> impl IntoElement {
    Button::new("archive-note")
        .label("Archive")
        .tooltip_with_action("Move this note out of the list", &ArchiveNote, Some("Notes"))
}
```

### Tooltip with your own element

```rust
use isonomic_ui::component::tooltip::Tooltip;
use isonomic_ui::component::{ActiveTheme as _, IconName, h_flex};
use isonomic_ui::*;

fn rich() -> impl IntoElement {
    div()
        .id("build-health")
        .child("Build health")
        .tooltip(|window, cx| {
            Tooltip::element(|_, cx| {
                h_flex()
                    .gap_x_1()
                    .child(IconName::CircleCheck)
                    .child(div().child("12 passing"))
                    .child(div().text_color(cx.theme().danger).child("1 failing"))
            })
            .build(window, cx)
        })
}
```

### Wrapping long content

GPUI measures a tooltip at the smallest width its content allows, and there
a run of text is a single unbroken line. Text can only break into lines once
the layout has a width to break it against.

Give the tooltip that width with `max_w`. Content laid out in blocks or a
column then breaks inside it, and a short label stays as narrow as it is.
Inside a row, the text also needs `min_w_0()`; without it, it holds on to
its single-line width and overflows the chip:

```rust
use isonomic_ui::component::tooltip::Tooltip;
use isonomic_ui::component::{IconName, h_flex};
use isonomic_ui::*;

fn wrapped(window: &mut Window, cx: &mut App) -> AnyView {
    Tooltip::element(|_, _| {
        h_flex()
            .gap_x_1()
            .child(IconName::Info)
            .child(div().min_w_0().child("Lists every branch merged since the last release"))
    })
    .max_w(px(300.))
    .build(window, cx)
}
```

A view of your own that does not use `Tooltip` wraps only after `w(...)`
gives it a definite width. On its own, `max_w` is enough only when that
view's root is not laid out as flex, and words in a row still want
`min_w_0()`.

### Tooltip with a key you choose

```rust
use isonomic_ui::component::key_hint::KeyHint;
use isonomic_ui::component::tooltip::Tooltip;
use isonomic_ui::*;

fn with_key() -> impl IntoElement {
    div().id("remove-row").child("Remove row").tooltip(|window, cx| {
        Tooltip::new("Remove the selected row")
            .key_binding(Some(KeyHint::text("Del", "Delete")))
            .build(window, cx)
    })
}
```

## Advanced Usage

### Components with tooltips built in

Several components take a tooltip directly. `Button`, `Toggle`, `Switch`,
`Checkbox`, `Radio`, `CopyButton` and the input group's button also take
`tooltip_show_delay`; see Timing below.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::checkbox::Checkbox;
use isonomic_ui::component::radio::Radio;
use isonomic_ui::component::switch::Switch;
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

fn built_in() -> impl IntoElement {
    v_flex()
        .gap_2()
        .child(Button::new("export").label("Export").tooltip("Download a CSV of this view"))
        .child(Switch::new("digest").label("Daily digest").tooltip("One email each morning"))
        .child(Checkbox::new("keep").label("Keep drafts").tooltip("Drafts stay for 30 days"))
        .child(Radio::new("weekly").label("Weekly").tooltip("Sent every Monday"))
}
```

### Detailed tooltip content

```rust
use isonomic_ui::component::tooltip::Tooltip;
use isonomic_ui::component::{ActiveTheme as _, IconName, StyledExt as _, h_flex, v_flex};
use isonomic_ui::*;

fn teammate() -> impl IntoElement {
    div().id("teammate").child("Priya").tooltip(|window, cx| {
        Tooltip::element(|_, cx| {
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .gap_1()
                        .text_sm()
                        .font_semibold()
                        .child(IconName::User)
                        .child("Asha Rowan"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Away until 14:00"),
                )
                .child(div().text_xs().text_color(cx.theme().success).child("Reviewing 2 changes"))
        })
        .build(window, cx)
    })
}
```

### Tooltips in a form

Form controls with labels take a tooltip for the extra line of context; a
text field takes one through an element wrapped around it.

```rust
use isonomic_ui::component::input::{Input, InputState};
use isonomic_ui::component::switch::Switch;
use isonomic_ui::component::tooltip::Tooltip;
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

fn form(email: &Entity<InputState>) -> impl IntoElement {
    v_flex()
        .gap_3()
        .child(
            div()
                .id("email-wrap")
                .child(Input::new(email))
                .tooltip(|window, cx| Tooltip::new("Only used for receipts").build(window, cx)),
        )
        .child(Switch::new("two-step").label("Two-step sign in").tooltip("Asks for a code"))
}
```

## Timing

A tooltip set on a component waits until the pointer has stayed on its
trigger for half a second. Once the pointer moves away it lingers for
300 ms, and reaching another trigger during that time swaps to the new
tooltip with no fresh wait.

To change those numbers everywhere, build a `TooltipDefaults` and call
`install` at start-up. Windows already open pick the change up on their next
hover.

```rust
use std::time::Duration;

use isonomic_ui::component::tooltip::TooltipDefaults;
use isonomic_ui::*;

fn quicker_tooltips(cx: &mut App) {
    TooltipDefaults::new()
        .with_show_delay(Duration::from_millis(350))
        .with_grace_period(Duration::from_millis(250))
        .install(cx);
}
```

`tooltip_show_delay` changes the wait for one trigger; zero opens it as
soon as the pointer arrives:

```rust
use std::time::Duration;

use isonomic_ui::component::IconName;
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

fn instant_help() -> impl IntoElement {
    Button::new("help-now")
        .icon(IconName::Info)
        .accessibility_label("Help")
        .tooltip("Open the guide")
        .tooltip_show_delay(Duration::ZERO)
}
```

All triggers in one window share the same grace period. Tooltips added with
GPUI's plain `.tooltip()` do not read these defaults; give those their wait
with GPUI's `.tooltip_show_delay()`.

## API Reference

### Tooltip

| Method | Description |
| --- | --- |
| `new(text)` | A tooltip showing text |
| `element(builder)` | A tooltip showing your own element |
| `action(action, context)` | Shows the key bound to an action |
| `key_binding(hint)` | Shows a key you supply |
| `build(window, cx)` | Builds it as an `AnyView` for a `tooltip` closure |

### Built-in tooltip methods

| Method | Description |
| --- | --- |
| `tooltip(text)` | Plain words as the tooltip |
| `tooltip_with_action(text, action, context)` | Text with the action's key, on `Button` |
| `tooltip_show_delay(duration)` | A different wait for this trigger |
| `tooltip_placement(placement)` | Which side it prefers, on `Button` |

### Tooltip styling

The tooltip is an inverted chip that follows the theme:

- Fill: near black on a light theme, near white on a dark one
- No border, and a short soft shadow
- The theme's corner radius
- The theme's font, at the small label size

`Tooltip` implements `Styled` for anything more:

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::component::tooltip::Tooltip;
use isonomic_ui::*;

fn tinted(window: &mut Window, cx: &mut App) -> AnyView {
    Tooltip::new("Pinned to the top")
        .bg(cx.theme().accent)
        .text_color(cx.theme().accent_foreground)
        .build(window, cx)
}
```

[`Tooltip`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/tooltip.rs

## Examples

### Toolbar

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::{IconName, h_flex};
use isonomic_ui::*;

actions!(sheet, [AddRow, OpenSheet, CopyRow]);

fn sheet_toolbar() -> impl IntoElement {
    h_flex()
        .gap_1()
        .child(
            Button::new("add-row")
                .ghost()
                .icon(IconName::Plus)
                .accessibility_label("Add row")
                .tooltip_with_action("Add row", &AddRow, Some("Sheet")),
        )
        .child(
            Button::new("open-sheet")
                .ghost()
                .icon(IconName::FolderOpen)
                .accessibility_label("Open")
                .tooltip_with_action("Open a sheet", &OpenSheet, Some("Sheet")),
        )
        .child(
            Button::new("copy-row")
                .ghost()
                .icon(IconName::Copy)
                .accessibility_label("Copy row")
                .tooltip_with_action("Copy row", &CopyRow, Some("Sheet")),
        )
}
```

### Status dots

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::component::h_flex;
use isonomic_ui::component::tooltip::Tooltip;
use isonomic_ui::*;

fn status_dots(cx: &App) -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(
            div()
                .id("sync-ok")
                .size_3()
                .rounded_full()
                .bg(cx.theme().success)
                .tooltip(|window, cx| Tooltip::new("Sync is up to date").build(window, cx)),
        )
        .child(
            div()
                .id("sync-slow")
                .size_3()
                .rounded_full()
                .bg(cx.theme().warning)
                .tooltip(|window, cx| Tooltip::new("Sync is running behind").build(window, cx)),
        )
}
```

### Validation message

Attach the tooltip only while there is an error.

```rust
use isonomic_ui::component::input::{Input, InputState};
use isonomic_ui::component::tooltip::Tooltip;
use isonomic_ui::component::{ActiveTheme as _, IconName, h_flex};
use isonomic_ui::prelude::FluentBuilder as _;
use isonomic_ui::*;

fn checked_field(state: &Entity<InputState>, error: Option<SharedString>) -> impl IntoElement {
    div()
        .id("iban-field")
        .child(Input::new(state))
        .when_some(error, |this, error| {
            this.tooltip(move |window, cx| {
                let error = error.clone();
                Tooltip::element(move |_, cx| {
                    h_flex()
                        .gap_1()
                        .text_color(cx.theme().danger)
                        .child(IconName::CircleAlert)
                        .child(error.clone())
                })
                .build(window, cx)
            })
        })
}
```

## Best Practices

### Content

- **Short**: a few words, not a paragraph
- **Useful**: add context the label does not already give
- **In your voice**: match how the rest of the app speaks
- **Never essential**: anything people need must also be on the page

### Use

- **Extra, not primary**: tooltips add detail; they do not carry the main
  message
- **Consistent**: use the same patterns across the app
- **Light**: keep content cheap for triggers that are hovered often
- **Tested**: try them with both pointer and keyboard

### Good tooltip content

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::tooltip::Tooltip;
use isonomic_ui::*;

actions!(editor, [Revert]);

fn good() -> impl IntoElement {
    div()
        .child(
            Button::new("discard")
                .icon(IconName::Delete)
                .accessibility_label("Discard")
                .tooltip("Throw away this draft for good"),
        )
        .child(
            div()
                .id("rss")
                .child("RSS: 12 MB")
                .tooltip(|window, cx| Tooltip::new("Memory the process holds").build(window, cx)),
        )
        .child(
            Button::new("revert")
                .icon(IconName::Undo2)
                .accessibility_label("Revert")
                .tooltip_with_action("Revert the last edit", &Revert, Some("Editor")),
        )
}
```

### Tooltips to avoid

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

fn avoid() -> impl IntoElement {
    div()
        // Repeats the label, so it adds nothing.
        .child(Button::new("send").label("Send").tooltip("Send"))
        // Too important to live only in a tooltip.
        .child(Button::new("wipe").label("Reset").tooltip("Deletes every project you own"))
}
```

## Overview

A small inverted label for one control: it shows after a short rest of the
pointer and straight away on keyboard focus, neighbours follow at once, and
it can include a shortcut.

## When to use

- Naming a control drawn only as an icon, together with its shortcut, such
  as search or sharing
- Showing the whole of a label that was truncated, such as a long run
  title, file name or branch
- Adding one brief note to a control that is already named

## When not to use

- Content people need to press, select or copy: a `Popover` takes the focus
  and stays put
- Several actions to choose from: a dropdown menu
- Anything required to complete a task, or the sole name of a control:
  touch screens never hover, so place it on the page itself or in the
  accessible name
- A status after an action that should be announced: use a notification

## Usage with your data

Name icon buttons with `accessibility_label` and let the tooltip repeat
that name with its shortcut; for a label cut short, show the whole text.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::tooltip::Tooltip;
use isonomic_ui::component::{IconName, Placement, h_flex};
use isonomic_ui::*;

actions!(runs, [SearchRuns]);

fn run_header(title: SharedString) -> impl IntoElement {
    let full = title.clone();
    h_flex()
        .gap_2()
        .child(
            div()
                .id("run-title")
                .w(px(180.))
                .truncate()
                .child(title)
                .tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx)),
        )
        .child(
            Button::new("search-runs")
                .ghost()
                .icon(IconName::Search)
                .accessibility_label("Search runs")
                .tooltip_with_action("Search runs", &SearchRuns, Some("Runs"))
                .tooltip_placement(Placement::Bottom),
        )
}
```

## More API reference

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Tooltip::new` | `impl Into<Text>` | none | The label: a few words. |
| `Tooltip::element` | `Fn(&mut Window, &mut App) -> impl IntoElement` | none | Your own content. |
| `key_binding` | `Option<KeyHint>` | none | A key shown after the label in a quieter tone. |
| `action` | `(&dyn Action, Option<&str>)` | none | Looks up and shows the action's key. |
| `Styled` methods | `max_w`, `bg`, ... | theme chip | Width and look. |
| `Button::tooltip_placement` | `Placement` | `Top` | `Top`, `Bottom`, `Left` or `Right`. |
| `tooltip_show_delay` | `Duration` | 500 ms | The wait for one trigger. |
| `TooltipDefaults` | `with_show_delay`, `with_grace_period`, `with_warm_period` | 500, 300 and 600 ms | App-wide timing. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Keyboard focus on a button shows its tooltip at once; moving on hides it |
| `Enter` or `Space` | Presses the trigger as usual |

## Accessibility

- The trigger keeps its own name: a button that is only an icon needs
  `accessibility_label`, and the tooltip adds the detail
- Keyboard focus opens a button's tooltip, a press does not
- Touch has no hover, so information must never live only in a tooltip
- One tooltip shows at a time in a window

## Motion

- It fades in and drifts a few pixels away from the trigger
- Moving to a neighbour while tooltips are warm shows the next one at once,
  sliding over from the last
- With reduced motion it simply appears

## Responsive behavior

- It draws above the rest of the window, so no clipping parent cuts it
- It is kept inside the window's edge
- Light and dark follow the active theme, with the chip inverted against
  the page

## Related

- `Button`: icon buttons with a name and a tooltip
- `Popover`: a floating card opened by a press
- `HoverCard`: a richer preview on hover
- `DropdownMenu`: actions and choices behind a button

## Usage with an icon button

The plainest case: an icon button whose tooltip names it.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

fn refresh() -> impl IntoElement {
    Button::new("refresh-feed")
        .icon(IconName::RefreshCw)
        .accessibility_label("Refresh")
        .tooltip("Refresh")
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `tooltip` | `impl Into<SharedString>` | none | The tooltip text. |
| `accessibility_label` | `impl Into<SharedString>` | none | The trigger's own name. |
| `tooltip_placement` | `Placement` | `Top` | Which side of the trigger. |
| `tooltip_show_delay` | `Duration` | 500 ms | First wait; focus and warm hovers open at once. |
