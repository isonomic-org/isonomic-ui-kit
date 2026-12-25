# Dialog

A window-level layer for confirmations, forms and alerts. It dims the app
behind it, holds the keyboard focus, closes on Escape or a press on the
backdrop, and can be styled and sized like any element.

## Import

```rust
use isonomic_ui::component::WindowExt;
use isonomic_ui::component::dialog::{Dialog, DialogButtonProps};
```

## Usage

### Where dialogs render

Dialogs are drawn by the window's `Root`. Open windows with
`isonomic_ui::open_window`, or wrap your top view in `Root::new`; your own
views never draw the dialog layer.

### Basic dialog

`open_dialog` on the window takes a builder that receives a `Dialog`.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn about(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, _| {
        dialog
            .title("About")
            .child("Version 2.4, built this morning.")
    });
}
```

### Builder lifetime and initial focus

The builder can run again whenever the dialog layer is rebuilt (so can
those of `open_alert_dialog` and `open_drawer`). Keep it cheap, and create
entities such as an input's state before opening so they survive.

When it opens, the dialog focuses its own shell. To focus a field inside,
do it once, behind a flag made fresh for each opening:

```rust
use std::cell::Cell;

use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::input::{Input, InputState};
use isonomic_ui::*;

fn rename(window: &mut Window, cx: &mut App) {
    let field = cx.new(|cx| InputState::new(window, cx).placeholder("New name"));
    let first_build = Cell::new(true);
    window.open_dialog(cx, move |dialog, window, cx| {
        if first_build.replace(false) {
            field.focus_handle(cx).focus(window, cx);
        }
        dialog.title("Rename board").child(Input::new(&field))
    });
}
```

### Form dialog

Put the fields in the body and the buttons in a `DialogFooter`.
`DialogClose` wraps a button that cancels, `DialogAction` one that confirms.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::{DialogAction, DialogClose, DialogFooter};
use isonomic_ui::component::input::{Input, InputState};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

fn invite(email: Entity<InputState>, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title("Invite a teammate")
            .child(
                v_flex()
                    .gap_2()
                    .child("They get an email with a sign-in link.")
                    .child(Input::new(&email)),
            )
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().child(Button::new("back").outline().label("Back")))
                    .child(DialogAction::new().child(Button::new("send").primary().label("Send"))),
            )
            .on_ok(|_, window, cx| {
                window.push_notification("Invitation sent", cx);
                true
            })
    });
}
```

### Dialog with an icon

```rust
use isonomic_ui::component::{ActiveTheme as _, Icon, IconName, WindowExt as _, h_flex};
use isonomic_ui::*;

fn warn(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, cx| {
        let sign = Icon::new(IconName::TriangleAlert).text_color(cx.theme().warning);
        dialog.title("Import finished").child(
            h_flex()
                .gap_2()
                .child(sign)
                .child("Twelve rows were skipped."),
        )
    });
}
```

### Scrollable dialog

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::text::markdown;
use isonomic_ui::*;

fn changelog(notes: SharedString, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .h(px(420.))
            .title("What changed")
            .child(markdown(notes.clone()))
    });
}
```

A dialog always fits the window, with a 16 px margin on each side and
below, so the title and footer stay in view as the body scrolls. Sizes
set with `w`, `max_w`, `h` and `margin_top` are clamped to those bounds; `centered()`
centres it vertically instead of using the top offset.

### Dialog options

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn locked(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, _| {
        dialog
            .title("Syncing")
            .overlay(true) // dim the app behind (default true)
            .overlay_closable(false) // a backdrop press does nothing (default true)
            .keyboard(false) // Escape does nothing (default true)
            .close_button(false) // no close button in the corner (default true)
            .child("Please keep the app open.")
    });
}
```

### Entrance animation

`DialogEntrance` sets how a `Dialog` or `AlertDialog` appears. `SlideDown`,
the default, slides from the top of the window; `Fade` fades in where it
lands; `FadeSlide` fades while moving a short way down; `None` shows the
dialog and backdrop at once.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::dialog::DialogEntrance;
use isonomic_ui::*;

fn gentle(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, _| {
        dialog.title("Preferences").entrance(DialogEntrance::Fade)
    });
}
```

Closing plays the entrance backwards. With reduced motion, or `None`,
opening and closing are instant.

### Action buttons

A `Dialog` draws only the buttons you put in its footer. Those buttons send
`Confirm` or `Cancel`, and `on_ok` and `on_cancel` decide what happens, as do
Enter and Escape. For a ready-made confirmation with default buttons, use an
`AlertDialog`.

### Nested dialogs

A button inside a dialog can open another one on top of it; the newest dialog
owns Escape, the backdrop and the focus.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

fn settings(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, _| {
        dialog.title("Workspace").child(
            Button::new("danger-zone")
                .label("Advanced settings")
                .on_click(|_, window, cx| {
                    window.open_dialog(cx, |inner, _, _| {
                        inner.title("Advanced").child("Change these with care.")
                    });
                }),
        )
    });
}
```

### Custom styling and padding

`Dialog` is `Styled`, so colour, radius and padding come from the usual
methods and the theme.

```rust
use isonomic_ui::component::{ActiveTheme as _, WindowExt as _};
use isonomic_ui::*;

fn branded(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, cx| {
        dialog
            .p_6()
            .rounded(cx.theme().radius_lg)
            .bg(cx.theme().secondary)
            .title("Welcome back")
            .child("Your drafts are where you left them.")
    });
}
```

### Closing from code

`close_dialog` closes the topmost dialog from anywhere that has the window;
`close_all_dialogs` closes every one.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::*;

fn finish_button() -> Button {
    Button::new("finish")
        .primary()
        .label("Finish")
        .on_click(|_, window, cx| {
            window.close_dialog(cx);
        })
}
```

## Declarative API

`Dialog::new(cx)` builds a dialog in place, with a trigger and a content
builder made of header, title, description and footer parts.

### Import

```rust
use isonomic_ui::component::dialog::{
    Dialog, DialogDescription, DialogFooter, DialogHeader, DialogTitle,
};
```

### Trigger-based dialog

Given a trigger, the dialog renders as that element and opens when it is
pressed.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::{
    Dialog, DialogAction, DialogClose, DialogDescription, DialogFooter, DialogHeader, DialogTitle,
};
use isonomic_ui::*;

fn publish(cx: &mut App) -> impl IntoElement {
    Dialog::new(cx)
        .trigger(Button::new("publish").outline().label("Publish"))
        .content(|content, _, _| {
            content
                .child(
                    DialogHeader::new()
                        .child(DialogTitle::new().child("Publish this page?"))
                        .child(DialogDescription::new().child("Readers see it right away.")),
                )
                .child(
                    DialogFooter::new()
                        .child(DialogClose::new().child(Button::new("no").label("Not yet")))
                        .child(
                            DialogAction::new()
                                .child(Button::new("yes").primary().label("Publish")),
                        ),
                )
        })
}
```

### Content builder with open_dialog

The same parts work inside `open_dialog`:

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::dialog::{DialogFooter, DialogHeader, DialogTitle};
use isonomic_ui::*;

fn narrow(window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, |dialog, _, _| {
        dialog.w(px(360.)).content(|content, _, _| {
            content
                .child(DialogHeader::new().child(DialogTitle::new().child("Keyboard")))
                .child(div().child("Shortcuts follow your system layout."))
                .child(
                    DialogFooter::new().justify_center().child(
                        Button::new("ok")
                            .flex_1()
                            .label("Got it")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
                )
        })
    });
}
```

### Declarative components

#### DialogHeader

Stacks the title and description.

#### DialogTitle

The heading, in the theme's title style.

#### DialogDescription

A muted line under the title.

#### DialogFooter

A row of actions, aligned to the end; it is `Styled`, so it can take a
background, a border or another alignment.

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::DialogFooter;
use isonomic_ui::*;

fn tray(cx: &App) -> DialogFooter {
    DialogFooter::new()
        .p_3()
        .bg(cx.theme().muted)
        .border_t_1()
        .border_color(cx.theme().border)
        .child(Button::new("skip").ghost().label("Skip"))
        .child(Button::new("next").primary().label("Next"))
}
```

## API Reference

### Dialog

| Method | Description |
| --- | --- |
| `new(cx)` | Creates a dialog. |
| `trigger(element)` | The element that opens it. |
| `content(builder)` | Fills a `DialogContent` with header, body and footer. |
| `title(element)` / `footer(element)` | A plain title and a footer row. |
| `accessibility_label(text)` | The name a screen reader gives the dialog. A title that is plain text already names it; set this for a title of your own elements, for `content`, or for no title. |
| `w(px)` / `width(px)` / `max_w(px)` | Width (480 px by default) and maximum width. |
| `margin_top(px)` / `centered()` | Top offset (a tenth of the window), or vertical centring. |
| `entrance(DialogEntrance)` | How it appears; `SlideDown` by default. |
| `overlay(bool)` / `overlay_closable(bool)` | The dimmed backdrop, and whether a press on it closes. |
| `keyboard(bool)` / `close_button(bool)` | Escape to close, and the close button. |
| `on_ok` / `on_cancel` / `on_close` | Callbacks for confirm, cancel and after closing. |

### DialogContent, DialogHeader, DialogTitle, DialogDescription, DialogFooter

Each is made with `new()`, takes children and can be styled.

The source is in [`dialog`].

[`dialog`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/dialog/dialog.rs

## Breaking Changes

### Dialog::new takes only the app

`Dialog::new(cx)` needs no window, and `content` takes a builder,
`|content, window, cx| ...`; plain children still work.

## Best Practices

1. Compose dialogs from the header, title, description and footer parts
2. Use a trigger when a button just opens a dialog
3. Use `open_dialog` when opening depends on state
4. Give every dialog a title, its name for assistive technology
5. Keep actions in a `DialogFooter`
6. Set a width when the content needs one

## Overview

A modal surface on a dimmed backdrop, its body scrolling between a fixed
header and footer. `Dialog` holds forms and free content, `AlertDialog` asks
for a decision, and `Drawer` slides in from an edge instead.

## When to use

- A task that needs full attention before anything else: create a project,
  edit a profile, connect an account
- A check before something permanent, such as deleting a workspace or
  revoking a token (an `AlertDialog`)
- Content that opens over the current view and leaves it untouched on close

## When not to use

- A couple of fields next to the control that asks for them: a popover
  leaves the view usable
- A list of actions or options: use a menu
- Finding and running commands: use the command palette
- A short note after an action, such as "Saved": send a notification
- An empty view: use the empty state

## Usage with your data

Read the inputs when the dialog confirms and update your model.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::{DialogAction, DialogClose, DialogFooter};
use isonomic_ui::component::input::{Input, InputState};
use isonomic_ui::*;

struct Project {
    name: SharedString,
}

fn edit_project(
    project: Entity<Project>,
    name: Entity<InputState>,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_dialog(cx, move |dialog, _, _| {
        let (project, name) = (project.clone(), name.clone());
        dialog
            .title("Edit project")
            .child(Input::new(&name))
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().child(Button::new("cancel").label("Cancel")))
                    .child(DialogAction::new().child(Button::new("save").primary().label("Save"))),
            )
            .on_ok(move |_, _, cx| {
                let value = name.read(cx).value();
                project.update(cx, |project, _| project.name = value);
                true
            })
    });
}
```

## Examples

### Confirm before deleting

`open_alert_dialog` builds a confirmation with its own buttons. `confirm()`
adds Cancel next to OK; `ok_variant` makes the confirm button red.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::ButtonVariant;
use isonomic_ui::*;

fn delete_workspace(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |alert, _, _| {
        alert
            .confirm()
            .title("Delete this workspace?")
            .description("Its boards and files are removed for everyone.")
            .cancel_text("Keep it")
            .ok_text("Delete")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(|_, window, cx| {
                window.push_notification("Workspace deleted", cx);
                true
            })
    });
}
```

### With only a trigger

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::dialog::Dialog;
use isonomic_ui::*;

fn seats_help(cx: &mut App) -> impl IntoElement {
    Dialog::new(cx)
        .w(px(400.))
        .trigger(Button::new("seats").ghost().label("How are seats counted?"))
        .title("Seats")
        .child("Everyone who signed in this month takes one seat.")
}
```

### Pick the control that gets the focus

Focus it on the first build, with the guard shown under "Builder lifetime
and initial focus".

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `trigger` | `impl IntoElement` | none | Opens the dialog when pressed. |
| `title` | `impl IntoElement` | none | The heading. |
| `child` / `content` | element / `Fn(DialogContent, &mut Window, &mut App) -> DialogContent` | none | The body; it scrolls when taller than the window allows. |
| `footer` | `impl IntoElement` | none | The actions, aligned to the end, always in view. |
| `w` / `width` | `impl Into<Pixels>` | `480.` | The width, never more than the window allows. |
| `overlay_closable` | `bool` | `true` | A backdrop press closes it; an `AlertDialog` never closes this way. |
| `close_button` | `bool` | `true` | The close button in the corner; an `AlertDialog` has none. |
| `keyboard` | `bool` | `true` | Escape closes it. |
| `on_ok` / `on_cancel` | `Fn(&ClickEvent, &mut Window, &mut App) -> bool` | close | Return `false` to keep it open. |
| `on_close` | `Fn(&ClickEvent, &mut Window, &mut App)` | none | Runs after it closes. |
| `DialogButtonProps` | struct | OK only | Labels, variants and callbacks for an `AlertDialog`'s buttons. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves between the controls inside; focus wraps and never reaches the app behind |
| `Escape` | Cancels and closes, when `keyboard` is on |
| `Enter` | Confirms the dialog |

## Accessibility

- Dialogs expose the dialog role, and an `AlertDialog` the alert dialog role
- Focus is trapped inside the topmost dialog while it is open
- A closing dialog stops taking input at once
- The title names the dialog; keep one on every dialog

## Motion

- The backdrop fades in and the dialog enters as `DialogEntrance` says;
  closing plays it in reverse
- With reduced motion it appears and disappears at once

## Responsive behavior

- It never grows past the window: width and height are capped with a 16 px
  margin, and the body scrolls between a fixed title and footer
- Stacked dialogs step down a little each, and the deepest still ends above
  the bottom margin
- Colours come from the theme, light or dark

## Related

- [`alert_dialog.rs`]: a confirmation with default buttons
- [`popover.rs`]: a small card anchored to its trigger
- [`drawer.rs`]: a panel that slides in from an edge

[`alert_dialog.rs`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/dialog/alert_dialog.rs
[`popover.rs`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/popover.rs
[`drawer.rs`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/drawer.rs

## Usage with a drawer

`open_drawer_at` opens a `Drawer` from the edge you name; `open_drawer` uses
the right edge.

```rust
use isonomic_ui::component::{Placement, WindowExt as _};
use isonomic_ui::*;

fn history(window: &mut Window, cx: &mut App) {
    window.open_drawer_at(Placement::Left, cx, |drawer, _, _| {
        drawer
            .title("Recent chats")
            .size(px(320.))
            .child("Nothing here yet.")
    });
}
```

## More props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Drawer::title` | `impl IntoElement` | none | The drawer's heading. |
| `Drawer::footer` | `impl IntoElement` | none | A row of actions at the bottom. |
| `Drawer::size` | `impl Into<DefiniteLength>` | `350.` px | Width from a side, height from the top or bottom. |
| `Drawer::resizable` | `bool` | `true` | Lets the reader drag the drawer larger or smaller. |
| `Drawer::overlay` / `overlay_closable` | `bool` | `true` | The backdrop, and whether a press on it closes. |
| `open_drawer_at` placement | `Placement` | `Right` with `open_drawer` | `Top`, `Bottom`, `Left` or `Right`. |
