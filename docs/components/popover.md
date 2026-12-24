# Popover

A floating surface that opens from a trigger element and holds whatever
you put in it: a few lines of help, a small form, a list or a view of your
own. It can sit on any side of its trigger, open from either mouse button,
and close by itself when someone presses outside it or hits Escape.

## Import

```rust
use isonomic_ui::component::popover::{Popover, PopoverState};
```

## Usage

### Basic popover

The trigger can be any element that implements `Selectable`, such as a
`Button`. The content is added with `child`, as with any parent element,
and the popover opens when the trigger is clicked.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::popover::Popover;
use isonomic_ui::*;

fn basic() -> impl IntoElement {
    Popover::new("shipping-note")
        .trigger(Button::new("shipping").label("Shipping").outline())
        .child("Orders placed before noon leave the same day.")
        .child("Weekend orders leave on Monday.")
}
```

### Popover with custom positioning

`anchor` names a corner of the popover itself rather than one of the
trigger. Anchors whose name starts with `Top` put the popover beneath the
trigger and those starting with `Bottom` put it on top; `LeftCenter` sits
on the trigger's right side and `RightCenter` on its left. The surface is
kept inside the window without changing sides.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::popover::Popover;
use isonomic_ui::*;

fn with_arrow() -> impl IntoElement {
    Popover::new("tax-help")
        .anchor(Anchor::TopCenter)
        .offset(px(10.))
        .arrow(true)
        .trigger(Button::new("tax").label("Why VAT?").ghost())
        .child("VAT is added for buyers inside the EU.")
}
```

| Option | Meaning | Default |
| --- | --- | --- |
| `anchor(Anchor)` | The popover's own anchor, such as `TopCenter` or `BottomRight` | `TopLeft` |
| `offset(Pixels)` | Gap from the trigger to the surface, or to the tip of the arrow | `0.25rem` |
| `arrow(bool)` | Draws an arrow on the edge facing the trigger | `false` |

The arrow follows the start, centre or end of the anchor and keeps clear of
the rounded corners. It also moves the surface `0.375rem` further out, and
is filled with the surface's background or else the theme's popover
colour.

With `Anchor::TopLeft` the popover opens under the trigger, lined up with
its left edge:

```text
[ Filters ]
+----------------+
|  Popover body  |
+----------------+
```

Each anchor in turn:

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::h_flex;
use isonomic_ui::component::popover::Popover;
use isonomic_ui::*;

fn placed(anchor: Anchor) -> Popover {
    let name = format!("{anchor:?}");
    Popover::new(SharedString::from(format!("placed-{name}")))
        .anchor(anchor)
        .trigger(Button::new("open").small().outline().label(name))
        .child("Placed here")
}

fn every_anchor() -> impl IntoElement {
    let below = [Anchor::TopLeft, Anchor::TopCenter, Anchor::TopRight];
    let above = [
        Anchor::BottomLeft,
        Anchor::BottomCenter,
        Anchor::BottomRight,
    ];
    let beside = [Anchor::LeftCenter, Anchor::RightCenter];
    h_flex()
        .gap_2()
        .children(below.into_iter().map(placed))
        .children(beside.into_iter().map(placed))
        .children(above.into_iter().map(placed))
}
```

### View in popover

Any entity whose type implements `Render` can be the content:

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::popover::Popover;
use isonomic_ui::*;

struct Legend;

impl Render for Legend {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().child("Blue: on track. Amber: at risk.")
    }
}

struct Board {
    legend: Entity<Legend>,
}

impl Render for Board {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Popover::new("legend")
            .anchor(Anchor::BottomLeft)
            .trigger(Button::new("legend-button").label("Legend").outline())
            .child(self.legend.clone())
    }
}
```

### Add content with the `content` method

`content` takes a closure that builds the content while the popover is
open. The closure is handed the popover's state, the window and a
`Context<PopoverState>`, so the content can act on the popover itself. It
can be mixed with `child` and `children`.

The closure runs on every render of the open popover, so keep it light:
create entities elsewhere and pass them in.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::popover::Popover;
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

fn built_content(unread: usize) -> impl IntoElement {
    Popover::new("inbox-peek")
        .trigger(Button::new("inbox").label("Inbox").outline())
        .content(move |_state, _window, _cx| {
            v_flex()
                .gap_2()
                .child(format!("{unread} unread messages"))
                .child(Button::new("mark-read").label("Mark all read").small())
        })
}
```

### Right-click popover

`mouse_button` picks which button opens the popover, for a context menu of
your own design:

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::popover::Popover;
use isonomic_ui::component::separator::Separator;
use isonomic_ui::*;

fn on_right_click() -> impl IntoElement {
    Popover::new("row-options")
        .anchor(Anchor::TopRight)
        .mouse_button(MouseButton::Right)
        .trigger(Button::new("row").label("Invoice 1042").ghost())
        .child("Invoice 1042")
        .child(Separator::horizontal())
        .child("Paid on 3 March")
}
```

### Dismiss a popover from its content

Emit `DismissEvent` from the content to close the popover. Build the
content with `content`, whose context is `Context<PopoverState>`:

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::popover::Popover;
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

fn closes_itself() -> impl IntoElement {
    Popover::new("cookie-note")
        .trigger(Button::new("cookies").label("About cookies").outline())
        .content(|_state, _window, cx| {
            v_flex()
                .gap_2()
                .child("We only keep the cookies needed to sign you in.")
                .child(
                    Button::new("got-it")
                        .label("Got it")
                        .primary()
                        .on_click(cx.listener(|_state, _, _window, cx| cx.emit(DismissEvent))),
                )
        })
}
```

### Styling a popover

`appearance(false)` drops the built-in background, border, shadow and
padding (and the popover no longer closes on an outside press). `Popover`
implements `Styled`, so GPUI's styling methods apply to the surface.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::popover::Popover;
use isonomic_ui::component::{ActiveTheme as _, StyledExt as _};
use isonomic_ui::*;

fn branded(cx: &App) -> impl IntoElement {
    Popover::new("promo")
        .appearance(false)
        .trigger(Button::new("promo-button").label("What's new"))
        .bg(cx.theme().accent)
        .text_color(cx.theme().accent_foreground)
        .p_4()
        .rounded(cx.theme().radius)
        .shadow_lg()
        .child("Dark mode for reports is here.")
}
```

### Control the open state

`open` and `on_open_change` let your view own the open state, for example
to close the popover after a form is sent. Once you pass `open`, you own
the state: update it in `on_open_change`, or the popover cannot close.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::popover::Popover;
use isonomic_ui::*;

struct Toolbar {
    filters_open: bool,
}

impl Render for Toolbar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Popover::new("filters")
            .open(self.filters_open)
            .on_open_change(cx.listener(|this, open: &bool, _window, cx| {
                this.filters_open = *open;
                cx.notify();
            }))
            .trigger(Button::new("filters-button").label("Filters").outline())
            .child("Only show open tickets")
    }
}
```

### Default open

`default_open` sets the state the popover starts in. It is ignored when
`open` is given.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::popover::Popover;
use isonomic_ui::*;

fn first_visit() -> impl IntoElement {
    Popover::new("welcome-tip")
        .default_open(true)
        .trigger(Button::new("help").label("Help").ghost())
        .child("Press the plus button to add your first project.")
}
```

### Custom trigger

An open popover marks its trigger with `open(true)` instead of
`selected(true)`. That way a trigger can tell its popover being shown from
being the current item. Both `open` and `is_open` fall back to `selected`
and `is_selected`, so a `Button` looks the same open as selected. Override
them when your element uses selection for something else:

```rust
use isonomic_ui::component::Selectable;

struct ProjectRow {
    current: bool,
    menu_showing: bool,
}

impl Selectable for ProjectRow {
    fn selected(mut self, selected: bool) -> Self {
        self.current = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.current
    }

    fn open(mut self, open: bool) -> Self {
        self.menu_showing = open;
        self
    }

    fn is_open(&self) -> bool {
        self.menu_showing
    }
}
```

## Overview

A small floating card tied to its trigger: any content, placed on the side
you choose, closed by a press outside or by Escape, with focus handed back
to where it was. The kit's form keeps focus inside a small form on request
and grows out of its trigger as it opens.

## When to use

- A short form beside the button that asks for it: a rename, an invite, a
  date or a request
- A few settings or a short explanation that should stay next to what it
  describes
- The base of your own floating panels: it already handles placement,
  outside presses, Escape and focus

## When not to use

- A list of actions or choices: use a dropdown menu from
  [`menu`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/menu),
  which brings menu roles and keys
- Choosing a value for a form field: use
  [`Select`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/select.rs)
- Content that must block the page until it is answered: use a
  [`dialog`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/dialog)
- A brief status after an action: use a
  [`notification`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/notification.rs)

## Usage with your data

An invite form in a popover. `keep_focus_inside` keeps Tab within the
form, `track_focus` puts the cursor in the email field on open, and the
view closes the popover once the invite is sent.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::input::{Input, InputState};
use isonomic_ui::component::popover::Popover;
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

struct InviteButton {
    email: Entity<InputState>,
    open: bool,
    sent: Vec<SharedString>,
}

impl InviteButton {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let email = cx.new(|cx| InputState::new(window, cx).placeholder("name@company.com"));
        Self {
            email,
            open: false,
            sent: Vec::new(),
        }
    }
}

impl Render for InviteButton {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let email = self.email.clone();
        Popover::new("invite")
            .anchor(Anchor::TopRight)
            .keep_focus_inside(true)
            .track_focus(&email.focus_handle(cx))
            .open(self.open)
            .on_open_change(cx.listener(|this, open: &bool, _window, cx| {
                this.open = *open;
                cx.notify();
            }))
            .trigger(Button::new("invite-button").label("Invite members"))
            .w(px(300.))
            .child(
                v_flex()
                    .gap_2()
                    .child("We send them a note with a way to sign in.")
                    .child(Input::new(&email))
                    .child(Button::new("send").label("Invite them").primary().on_click(
                        cx.listener(|this, _, _window, cx| {
                            let address = this.email.read(cx).value();
                            this.sent.push(address);
                            this.open = false;
                            cx.notify();
                        }),
                    )),
            )
    }
}
```

## API Reference

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Popover::new` | `impl Into<ElementId>` | none | Creates the popover; the id keeps its open state. |
| `trigger` | `impl Selectable + IntoElement` | none | The element that opens it. |
| `open` | `bool` | none | Makes the open state yours; pair it with `on_open_change`. |
| `on_open_change` | `Fn(&bool, &mut Window, &mut App)` | none | Called with the new state on a trigger press, an outside press or Escape. |
| `default_open` | `bool` | `false` | The state it starts in, when `open` is not given. |
| `anchor` | `impl Into<Anchor>` | `TopLeft` | The popover's own anchor, which decides the side it opens on. |
| `offset` | `impl Into<Pixels>` | `0.25rem` | Gap to the trigger. |
| `arrow` | `bool` | `false` | An arrow pointing at the trigger. |
| `mouse_button` | `MouseButton` | `Left` | The button that opens it. |
| `overlay_closable` | `bool` | `true` | Whether a press outside closes it. |
| `keep_focus_inside` | `bool` | `false` | Keeps Tab and Shift-Tab cycling inside, for a small form. |
| `track_focus` | `&FocusHandle` | own handle | The handle that takes focus when it opens. |
| `content` | `Fn(&mut PopoverState, &mut Window, &mut Context<PopoverState>) -> impl IntoElement` | none | Builds the content on each render while open. |
| `appearance` | `bool` | `true` | `false` removes the card styling and outside-press closing. |
| `trigger_style` | `StyleRefinement` | none | Style for the box around the trigger, such as `w_full`. |
| `child`, `children` | `impl IntoElement` | none | The content, from `ParentElement`. |
| Styled methods | `Styled` | theme | Width, padding, colours and the rest for the surface. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the controls inside; with `keep_focus_inside` it wraps round instead of leaving |
| `Escape` | Closes the popover and gives focus back to what had it before |

## Accessibility

- The surface is a non-modal dialog, which tells assistive technology it
  takes focus and closes with Escape
- When it opens, focus moves into it (to the `track_focus` handle when
  given); when it closes with focus inside, focus returns to where it was
- Opened from the keyboard, it appears at once without motion

## Motion

- It grows out of its trigger: it starts a few pixels toward the trigger
  and fades in as it settles, with its shadow held back until the surface
  is solid
- With reduced motion on, it appears at once

## Responsive behavior

- It is drawn in a layer above the rest of the window, so a parent's
  clipping never cuts it, and it follows its trigger as the layout changes
- If it would run past an edge of the window it is moved back in, staying
  on the side its anchor chose
- Its colours come from the active theme and follow it between light and
  dark

## Related

- [`menu`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/menu):
  dropdown and context menus with icons, shortcuts, checks and submenus
- [`Select`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/select.rs):
  pick one option from a list
- [`HoverCard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/hover_card.rs):
  a card that opens while the pointer rests on its trigger
- [`FilterMenu`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/filter_menu.rs):
  grouped filters with removable chips

## Usage in a form

A rename form whose save button closes the popover. The form is built in
`content`, so its button can emit `DismissEvent` on the popover's state;
the field's entity is made once by your view and passed in.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::input::{Input, InputState};
use isonomic_ui::component::popover::Popover;
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

fn rename(title: Entity<InputState>) -> impl IntoElement {
    Popover::new("rename")
        .keep_focus_inside(true)
        .trigger(Button::new("rename-button").label("Rename"))
        .content(move |_state, _window, cx| {
            v_flex()
                .gap_2()
                .child("Rename note")
                .child(Input::new(&title))
                .child(
                    Button::new("save-title")
                        .label("Save")
                        .primary()
                        .on_click(cx.listener(|_state, _, _window, cx| cx.emit(DismissEvent))),
                )
        })
}
```

## Props

| Prop | Type | Default | Description |
| --- | --- | --- | --- |
| `trigger` | `impl Selectable + IntoElement` | required | A button-like element that toggles the popover. |
| `child` | `impl IntoElement` | required | The content of the popover. |
| `anchor` | `Anchor` | `TopLeft` | Placement: the side it opens on and the edge it lines up with. |
| `open` / `on_open_change` | `bool` / `Fn(&bool, &mut Window, &mut App)` | none | Optional control of the open state. |
| Styled methods | `Styled` | theme | A different width, padding or colour for the surface. |
