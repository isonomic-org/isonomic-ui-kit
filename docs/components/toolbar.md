# Toolbar

`Toolbar` is a see-through horizontal row for actions: buttons, separators
and short labels, placed in panel headers, beside tab strips or in a
command surface of your own. It draws no background or border; whatever
holds it supplies those.

It follows the toolbars of desktop platforms, where a row of quiet
commands sits along the top of a window or panel and the arrow keys move
between them.

## Import

```rust
use isonomic_ui::component::toolbar::{Toolbar, ToolbarGroup};
```

## Composition

Add controls that implement `Sizable` with `child`: the toolbar gives them
its own final size, even when `.small()` or another size method comes
later in the chain. Add everything that keeps its own size with `content`:
text, separators, spacers and custom layouts. Items appear in the order
you add them.

- A **command** is a `Button`. The toolbar sizes it and switches it to the
  quiet ghost, compact look; add `label`, `icon`, `tooltip` and `on_click`
  as usual.
- An **icon-only button** always needs a `tooltip`, which doubles as its
  accessible name.
- A **separator** goes in with `separator()`, or with `content` as a
  `Separator::vertical()` with a height of its own.
- A **label** that does nothing is plain text passed to `content`.

## Usage

### Commands

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::separator::Separator;
use isonomic_ui::component::toolbar::Toolbar;
use isonomic_ui::*;

fn editor_bar() -> impl IntoElement {
    let copy = Button::new("copy-text")
        .icon(IconName::Copy)
        .tooltip("Copy")
        .on_click(|_, _window, _cx| println!("copied"));
    let redo = Button::new("redo-edit")
        .icon(IconName::Redo)
        .tooltip("Redo")
        .on_click(|_, _window, _cx| println!("redone"));
    Toolbar::new("editor-bar")
        .child(
            Button::new("add-page")
                .icon(IconName::Plus)
                .label("Add page"),
        )
        .content(Separator::vertical().h_4())
        .child(copy)
        .child(redo)
        .content(div().flex_1())
        .child(
            Button::new("bar-more")
                .icon(IconName::EllipsisVertical)
                .tooltip("More"),
        )
}
```

### Sizes

`Sizable` changes the bar's height, spacing and text together with every
control added through `child`: `xsmall()` is 28 pixels, `small()` 32 pixels and
the default, and `with_size(Size::Medium)` 48 pixels; `large()` is treated
as medium. These
heights are minimums, so when the content is taller, for instance a title
on two lines, the bar gets taller instead of cutting it off. It does not matter where in the chain
the size is set.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::toolbar::Toolbar;
use isonomic_ui::component::{IconName, Sizable as _, Size};
use isonomic_ui::*;

fn roomy_bar() -> impl IntoElement {
    Toolbar::new("roomy-bar")
        .with_size(Size::Medium)
        .child(
            Button::new("refresh")
                .icon(IconName::RefreshCw)
                .tooltip("Refresh"),
        )
        .child(Button::new("lookup").icon(IconName::Search).label("Find"))
}
```

### Labels and custom elements

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::separator::Separator;
use isonomic_ui::component::toolbar::Toolbar;
use isonomic_ui::component::{Icon, IconName, Sizable as _, h_flex};
use isonomic_ui::*;

fn status_bar() -> impl IntoElement {
    let synced = h_flex()
        .gap_1()
        .child(Icon::new(IconName::Time).xsmall())
        .child("Synced 2 min ago");
    Toolbar::new("status-bar")
        .content("Quarterly plan")
        .content(Separator::vertical().h_4())
        .content(synced)
        .content(div().flex_1())
        .child(
            Button::new("bar-prefs")
                .icon(IconName::Settings)
                .tooltip("Preferences"),
        )
}
```

### Small windows

With `overflow_menu`, what does not fit moves into a popover behind a "More
actions" button at the end of the bar. Items leave from the end, each group as a
whole, and come back when there is room. A line added with `separator` is left
out where it would end the bar.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::toolbar::{Toolbar, ToolbarGroup};
use isonomic_ui::*;

fn tools() -> impl IntoElement {
    Toolbar::new("tools")
        .overflow_menu()
        .child(
            ToolbarGroup::new("history")
                .label("History")
                .child(Button::new("undo").icon(IconName::Undo).tooltip("Undo"))
                .child(Button::new("redo").icon(IconName::Redo).tooltip("Redo")),
        )
        .separator()
        .child(Button::new("find").icon(IconName::Search).tooltip("Find"))
}
```

The room is what the bar's parent leaves it, so the parent needs a width or a
largest width. Every item keeps its own width there: a spacer such as
`div().flex_1()` does nothing in such a bar. To show everything instead, let the
bar wrap onto more rows with `flex_wrap()`.

### Custom styling

The toolbar is transparent and has no border. It implements `Styled`, so a
free-standing command surface can give it a look of its own.

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::component::toolbar::Toolbar;
use isonomic_ui::*;

fn framed_bar(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    Toolbar::new("framed-bar")
        .bg(theme.muted)
        .border_b_1()
        .border_color(theme.border)
        .content("All changes saved")
}
```

## Groups

Put related controls in a `ToolbarGroup` and give it a `label`, so
assistive technology reads them as one named unit. The group implements
`Sizable` too, and the toolbar passes its final size through the group to
each control inside:

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::toolbar::{Toolbar, ToolbarGroup};
use isonomic_ui::*;

fn playback_bar() -> impl IntoElement {
    let transport = ToolbarGroup::new("transport")
        .label("Playback")
        .gap_1()
        .child(Button::new("play").icon(IconName::Play).tooltip("Play"))
        .child(Button::new("pause").icon(IconName::Pause).tooltip("Pause"));
    Toolbar::new("player-bar").child(transport)
}
```

A group cannot disable what it holds: disable each hosted control
yourself.

Separators and other elements that keep their size go in with `content`;
sized controls go in with `child`, so the toolbar can hand its size down.

## Keyboard

The toolbar reports itself as a toolbar to assistive technology and moves
focus between its controls itself, as the usual toolbar pattern expects:

| Key | Action |
| --- | --- |
| `Left` / `Right` | Moves focus to the previous or next control |
| `Up` / `Down` | Moves focus the same way in a vertical toolbar |
| `Tab` | Enters or leaves the toolbar; only its controls take focus |

Focus wraps from one end to the other. Text inputs inside keep the arrow
keys for their caret, so place them at the end of the bar. The behaviour
comes from the unstyled toolbar primitive in the kit's base layer, so a
custom toolbar built on that layer behaves the same way.

## API Reference

### Toolbar

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id)` | small | Creates an empty toolbar. |
| `child` / `children` | `impl Sizable + IntoElement` | none | Adds sized controls, in order. |
| `content` / `contents` | `impl IntoElement` / `AnyElement` | none | Adds content that keeps its own size, in order. |
| `separator` | none | none | Adds a line between groups. |
| `overflow_menu` | none | off | Moves what does not fit behind a button. |
| `with_size` | `impl Into<Size>` | `Small` | `XSmall`, `Small` or `Medium`; `Large` becomes `Medium`. |
| `disabled` | `bool` | `false` | Turns off the arrow-key navigation; disable the hosted controls yourself. |

`Toolbar` also implements `Styled` and `Sizable`, and `ParentElement`,
whose children are added as content.

### ToolbarGroup

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id)` | none | Creates an empty group. |
| `label` | `impl Into<SharedString>` | none | The group's accessible name. |
| `child` / `children` | `impl Sizable + IntoElement` | none | Adds sized controls. |
| `content` | `impl IntoElement` | none | Adds content that keeps its own size. |

[`Toolbar`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/toolbar.rs

## Notes

- Push the items that follow to the far end with `content(div().flex_1())`.
- Keep the main command in sight, and move rarely used ones into a
  dropdown or an overflow menu instead of showing them only on hover.
- The toolbar has no background or border by default; the surface that
  holds it provides them.
