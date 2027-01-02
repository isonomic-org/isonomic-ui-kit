# Card

`Card` is the surface most screens are assembled from. It has an optional
header with a title, a quiet line and an action, then your content, then a
footer. Give it a click handler to make the whole card one target.
A selected card uses a gray fill.

## Inset cards

Use `Card::new("summary").inset(true)` to group the header and content on
one panel. A 4 px tray surrounds it. The footer stays on the tray so its
actions remain distinct from the content. Use `CardFooter::status` for a
readout that changes after an action. It announces updates politely and
keeps keyboard focus on the action. Other cards keep their single surface.

## When to use

- One self-contained item on a page, such as an agent, a project, an
  integration or a plan, with its name, a short line and an action
- A group of settings: a title and a note at the top, the fields in the
  middle, and a Save button at the bottom
- A grid or list of items to open, each card clickable as a whole
- A handful of options presented as cards, where the picked one is selected

## When not to use

- A panel that floats over the page: use a popover or a dialog
- The rows of a long list: plain rows divided by hairlines scan faster than
  a pile of cards
- Only a dividing line between groups: use the separator
- A purpose-built card such as the approval card or the project summary
  card, which already brings its own behavior

## Usage

Build the header with `CardHeader`, add the body as children, and finish
with a `CardFooter`. Footer children sit at the start in quiet text; `end`
pushes buttons to the far side.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::{IconName, Sizable as _};
use isonomic_ui::*;
use isonomic_ui_extra::card::{Card, CardFooter, CardHeader};

fn digest_agent() -> impl IntoElement {
    let more = Button::new("digest-more")
        .ghost()
        .xsmall()
        .icon(IconName::EllipsisVertical)
        .accessibility_label("Agent options");
    Card::new("digest")
        .header(
            CardHeader::new()
                .title("Morning digest")
                .description("Summarises overnight messages before nine")
                .action(more),
        )
        .child("38 threads summarised today")
        .footer(
            CardFooter::new()
                .child("Idle since 08:52")
                .end(Button::new("digest-open").outline().small().label("View")),
        )
}
```

## Examples

### The whole card opens something

With `on_click` the card lifts under the pointer, takes focus with Tab and
responds to Enter and Space. A button in the header's action slot keeps its
own click.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::card::{Card, CardHeader};

fn open_project() -> impl IntoElement {
    Card::new("project-atlas")
        .header(
            CardHeader::new()
                .title("Atlas")
                .description("Maps every warehouse shelf to its stock"),
        )
        .on_click(|_event, _window, _cx| println!("open Atlas"))
}
```

### Pick one of a few

Keep the chosen option in your view. On each card, pass
`selected(self.picked == ix)` to show which option is active. The chosen
card keeps its hairline edge. Its fill changes without moving the header.

```rust
use isonomic_ui::component::Selectable as _;
use isonomic_ui::component::h_flex;
use isonomic_ui::*;
use isonomic_ui_extra::card::{Card, CardHeader};

const PLANS: [(&str, &str); 3] = [
    ("Starter", "One seat, community help"),
    ("Team", "Ten seats, shared folders"),
    ("Scale", "Unlimited seats and audit logs"),
];

struct PlanChoice {
    picked: usize,
}

impl Render for PlanChoice {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .gap_2()
            .children(PLANS.iter().enumerate().map(|(ix, (name, blurb))| {
                Card::new(("plan", ix))
                    .flex_1()
                    .selected(self.picked == ix)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.picked = ix;
                        cx.notify();
                    }))
                    .header(CardHeader::new().title(*name).description(*blurb))
            }))
    }
}
```

### A settings group

A card without a click handler is a plain container: a title, the fields,
and a footer with the Save button at the end.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::card::{Card, CardFooter, CardHeader};

fn workspace_settings(fields: impl IntoElement) -> impl IntoElement {
    Card::new("workspace-settings")
        .header(
            CardHeader::new()
                .title("Workspace")
                .description("Appears in the sidebar and on invitations"),
        )
        .child(v_flex().gap_2().child(fields))
        .footer(CardFooter::new().end(Button::new("save-workspace").primary().label("Save")))
}
```

## API Reference

### Card

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Card::new` | `impl Into<ElementId>` | none | Creates an empty card. |
| `header` | `CardHeader` | none | The top row of the card. |
| `child` / `children` | `impl IntoElement` | none | The body, between header and footer. |
| `footer` | `CardFooter` | none | The final row of the card. |
| `on_click` | `Fn(&ClickEvent, &mut Window, &mut App)` | none | Makes the whole card one click target that lifts on hover and answers Tab, Enter and Space. |
| `selected` | `bool` | `false` | Shows the card as picked, from the `Selectable` trait. |
| `disabled` | `bool` | `false` | Dims the card and ignores clicks, from the `Disableable` trait. |
| `accessibility_label` | `impl Into<SharedString>` | header title | The name read out for a clickable card. |
| `CardHeader::icon` | `impl IntoElement` | none | A leading mark such as an icon, a logo or a tile. |
| `CardHeader::title` | `impl Into<SharedString>` | none | The text title; a clickable card is announced by it. |
| `CardHeader::title_element` | `impl IntoElement` | none | A title made of more than text; pair it with `accessibility_label`. |
| `CardHeader::description` | `impl IntoElement` | none | One or two quiet lines below the title. |
| `CardHeader::action` | `impl IntoElement` | none | At the end of the title line: an icon button, a menu or a badge. |
| `CardHeader::child` | `impl IntoElement` | none | Anything more below the title and description, such as tags. |
| `CardFooter::child` | `impl IntoElement` | none | Status or meta at the start of the row, in quiet text. |
| `CardFooter::end` | `impl IntoElement` | none | Something at the end of the row, usually a button. |
| `Styled` methods | `StyleRefinement` | none | Width, flex and spacing for the card itself. |

## More props

Each part is its own type, so you can build them separately and pass them
in.

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Card` | `RenderOnce`, `ParentElement`, `Styled`, `Selectable`, `Disableable` | none | The surface: padding, rounded corners, fill and shadow from the theme. |
| `CardHeader` | `RenderOnce`, `ParentElement` | empty | The icon, title, description and action row. |
| `CardFooter` | `RenderOnce`, `ParentElement` | empty | A wrapping row with start and end groups in caption text. |

[`Card`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/card.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Reaches a clickable card as one stop, with the focus ring around the whole card, then any buttons inside it |
| `Enter` | Activates a clickable card |
| `Space` | Activates a clickable card |

## Accessibility

- A clickable card is a single target announced by its header title, or by
  `accessibility_label` when the title is an element
- Buttons inside a clickable card stay separate targets; avoid adding a
  second control that does the same as the card
- On a clickable card, `selected(true)` and `selected(false)` expose
  pressed and released states under the same accessible name
- Omit `selected` for an action such as opening details. Assistive
  technology then announces a button without a toggle state
- A disabled card is dimmed and does not respond

## Motion

- A clickable card deepens its shadow when the pointer enters it, with a
  short fade
- A selected or disabled card does not lift

## Responsive behavior

- The card takes the width its container gives it; set a width on the card
  or lay cards out in a flex row or grid
- Content never forces the card wider than its container
- When space runs out, the footer moves its buttons to a second line
- Colors come from the active theme, so light and dark themes work without
  extra setup

## Implementation notes

- Keep each card about one item: a title, a line about it and at most one
  primary action
- Cards in one grid should share the same set of parts, which keeps them aligned
- For options, mark only the chosen card `selected` and leave the others as
  they are

## Related

- [Separator](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/separator.rs):
  a thin line between groups
- [Badge](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/badge.rs):
  a small status label for the header action
- [Avatar](https://github.com/isonomic-org/isonomic-ui-kit/tree/main/crates/component/src/avatar):
  a picture or initials for the header icon
- [Project summary card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/project_summary_card.rs):
  a ready-made card summarising a project
- [Labelled icon button](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/labelled_icon_button.rs):
  an icon-only button that shows its name as a tooltip

## Overview

The layers that frame components: an outer card, a muted panel inside it,
and a deeper inset block inside that. In the kit the card itself is the
outer frame, and the inner layers are plain elements filled from the theme.

## Usage with your data

Nest a muted panel in a card and an inset block in the panel, taking each
fill from the theme so both light and dark themes look right.

```rust
use isonomic_ui::component::look::ink;
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName};
use isonomic_ui::*;
use isonomic_ui_extra::card::{Card, CardHeader};

fn memory_card(files: &[SharedString], cx: &App) -> impl IntoElement {
    let panel = div()
        .flex()
        .flex_col()
        .gap_2()
        .p_3()
        .rounded_lg()
        .bg(cx.theme().muted)
        .children(files.iter().map(|file| {
            div()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(ink::wash(cx))
                .font_family(cx.theme().mono_font_family.clone())
                .text_xs()
                .child(file.clone())
        }));
    Card::new("memory")
        .max_w(px(420.))
        .header(
            CardHeader::new()
                .icon(Icon::new(IconName::BookOpen))
                .title("Memory")
                .description(format!("{} files", files.len())),
        )
        .child(panel)
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Card` | element | none | The outer frame, with its own padding and rounded corners. |
| panel `div()` | `bg(cx.theme().muted)` | none | The content area inside the card. |
| inset `div()` | `bg(ink::wash(cx))` | none | A deeper block inside a panel, for code or file names. |
| `CardHeader::icon` | `impl IntoElement` | none | A small mark at the start of the header. |
| `CardHeader::title` | `impl Into<SharedString>` | none | The header title. |
| `CardHeader::description` | `impl IntoElement` | none | The secondary line under the title. |
| `CardHeader::action` | `impl IntoElement` | none | The end of the header: a figure, a pill or buttons. |
