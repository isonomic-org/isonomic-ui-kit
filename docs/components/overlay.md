# Overlay

A small panel that floats over every other application: a recording bar, a
timer, an offer when a call starts. It never takes the keyboard. The field
someone is typing in keeps its caret while the panel appears, is hovered and
is clicked.

## When to use

- Something the person started must stay in sight while they work in another
  application
- A short answer or offer has to reach them there, with one or two buttons

## When not to use

- Anything to type into: an overlay is never given the keyboard. Open a
  window
- A message about this application while it is in front: use
  [`Notification`](notification.md)
- Something attached to a control in a window: use [`Popover`](popover.md)

## Install

The overlay is a crate of its own, next to the kit. Pin both to the same
commit.

```toml
[dependencies]
isonomic-ui = { git = "https://github.com/isonomic-org/isonomic-ui-kit" }
isonomic-ui-overlay = { git = "https://github.com/isonomic-org/isonomic-ui-kit" }
```

## Usage

Give the overlay the most room its content will need, and draw one or more
`OverlaySurface`s in it. The surfaces are what the person sees and clicks.
The rest of the room is invisible, and a click there lands on whatever is
behind it.

```rust
use isonomic_ui::*;
use isonomic_ui_overlay::{Overlay, OverlaySurface};

struct Recording {
    seconds: u64,
}

fn recording_bar(recording: Entity<Recording>) -> Overlay {
    Overlay::new(size(px(320.), px(160.)), move |_window, cx| {
        let seconds = recording.read(cx).seconds;
        OverlaySurface::new()
            .px_4()
            .py_2()
            .child(format!("Recording {}:{:02}", seconds / 60, seconds % 60))
            .into_any_element()
    })
}

fn start(recording: Entity<Recording>, cx: &mut App) -> Result<Overlay> {
    let bar = recording_bar(recording);
    bar.show(cx)?;
    Ok(bar)
}
```

Do not draw a surface inside a view that uses `cached`: clicks would pass
through it. Keep the `Overlay`: its window closes when the last clone is dropped. The
content is drawn again when an entity it read changes.

Every `show` opens a new window, on the screen the pointer is on, and a shown
overlay moves to a new window when the active Space or the screens change. So
keep state in an entity, not in the window.

`show` draws the content before it returns. Do not call it while updating an
entity the content reads; call it from an event handler on the `App`, or
after the update.

### Buttons

Buttons keep their own hover, pressed and cursor styles. Wrap each one in
`overlay_control` as well: the system takes the shape of the pointer from the
key window, which an overlay never is, so the overlay asks for the hand
itself.

While another application is active, macOS ignores that unless the application
sets an undocumented property of its connection to the window server. The
overlay sets it when a pointer first reaches a surface. A store that refuses
undocumented calls may refuse an application that has it: turn off the
crate's default feature `background-cursor` to leave it out. The pointer is
then an arrow over a button while another application is active.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::button::Button;
use isonomic_ui::*;
use isonomic_ui_overlay::{Overlay, OverlaySurface, overlay_control};

fn cancelled(undo: impl Fn(&mut App) + Clone + 'static) -> Overlay {
    Overlay::new(size(px(240.), px(48.)), move |_window, _cx| {
        let undo = undo.clone();
        OverlaySurface::new()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .py_2()
            .child("Cancelled")
            .child(overlay_control(
                Button::new("undo")
                    .label("Undo")
                    .small()
                    .on_click(move |_event, _window, cx| undo(cx)),
            ))
            .into_any_element()
    })
}
```

A button closes the overlay it is on with `window.remove_window()`. Do not
hold a clone of the `Overlay` in its own content: it would keep itself open.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::button::Button;
use isonomic_ui::*;
use isonomic_ui_overlay::{OverlaySurface, overlay_control};

fn dismissible(text: SharedString) -> impl IntoElement {
    OverlaySurface::new()
        .flex()
        .items_center()
        .gap_3()
        .px_4()
        .py_2()
        .child(text)
        .child(overlay_control(
            Button::new("dismiss")
                .label("Dismiss")
                .small()
                .on_click(|_event, window, _cx| window.remove_window()),
        ))
}
```

### A card above a bar

Two surfaces in a column. Clicks in the gap pass through.

```rust
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::*;
use isonomic_ui_overlay::OverlaySurface;

fn bar_with_card(text: SharedString, cx: &App) -> impl IntoElement {
    v_flex()
        .items_center()
        .gap_2()
        .child(OverlaySurface::new().w(px(320.)).p_3().child(text))
        .child(
            OverlaySurface::new()
                .rounded(cx.theme().radius_full())
                .px_4()
                .py_2()
                .child("Copied"),
        )
}
```

### Position and screen sharing

```rust
use isonomic_ui::*;
use isonomic_ui_overlay::{Overlay, OverlayPosition, OverlaySurface};

fn call_offer() -> Overlay {
    Overlay::new(size(px(320.), px(120.)), |_window, _cx| {
        OverlaySurface::new()
            .p_4()
            .child("You are in a call. Take notes?")
            .into_any_element()
    })
    .position(OverlayPosition::TopRight)
    .margin(px(32.))
    .in_screen_sharing(true)
}
```

| Position | Where |
| --- | --- |
| `BottomCenter` (default) | Above the Dock, or above the screen's edge when the Dock is hidden or at a side |
| `TopRight` | Under the menu bar |
| `RightCenter` | Half way up the right edge |

An overlay is left out of screenshots, recordings and shared screens unless
`in_screen_sharing(true)` is set. Some capture tools include it regardless,
so do not promise that it is hidden.

## Behavior

- **Keyboard.** The panel is never the key window or the main window, and
  showing or clicking it does not activate the application.
- **Pointer.** Only the rounded shape of each surface takes it. While a
  button is held nothing changes hands, so a drag can cross the panel.
- **Cost.** A shown overlay reads the pointer about 17 times a second, and
  60 times while the pointer moves close to it. A hidden one does nothing.
- **Spaces.** It is on every Space and over full-screen windows, stays when
  the application is hidden, and is not listed among its windows.
- **Quitting.** An overlay is a window. An application that quits with its
  last window should not count it: see `Application::with_quit_mode`.

These are guaranteed on macOS. On Windows and Linux the overlay is a plain
pop-up window that opens without focus: its invisible part takes clicks, and
screen sharing shows it.

## Accessibility

The keyboard cannot reach an overlay. Offer everything on it in another way
too, such as a shortcut or a menu, and do not make it the only place a
message appears.
