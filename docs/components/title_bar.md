# TitleBar

A window title bar drawn by the application in place of the system's own.
It carries the platform's window controls (minimize, maximize, close), holds
whatever content you put in it, and takes your styling. It adjusts itself to
macOS, Windows and Linux, each with the behaviour people expect there.

## Import

```rust
use isonomic_ui::component::TitleBar;
```

## Usage

### Basic title bar

```rust
use isonomic_ui::component::TitleBar;
use isonomic_ui::*;

fn plain() -> impl IntoElement {
    TitleBar::new().child(div().child("Field Notes"))
}
```

### Title bar with your own content

Children are laid out in a row with the space between them shared out, so a
first child sits at the start and a second at the end.

```rust
use isonomic_ui::component::badge::Badge;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::{IconName, TitleBar, h_flex};
use isonomic_ui::*;

fn with_controls() -> impl IntoElement {
    TitleBar::new()
        .child(
            h_flex()
                .gap_3()
                .child("Field Notes")
                .child(Badge::new().count(3).child("Inbox")),
        )
        .child(
            h_flex()
                .gap_1()
                .pr_2()
                .child(
                    Button::new("title-alerts")
                        .ghost()
                        .icon(IconName::Bell)
                        .accessibility_label("Alerts"),
                )
                .child(
                    Button::new("title-account")
                        .ghost()
                        .icon(IconName::CircleUser)
                        .accessibility_label("Account"),
                ),
        )
}
```

### Title bar with a menu bar

`AppMenuBar` draws the application menus inside the bar, for platforms
without a global menu bar.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::menu::AppMenuBar;
use isonomic_ui::component::{IconName, TitleBar, h_flex};
use isonomic_ui::*;

struct MainBar {
    menus: Entity<AppMenuBar>,
}

impl MainBar {
    fn new(cx: &mut App) -> Self {
        Self {
            menus: AppMenuBar::new(cx),
        }
    }
}

impl Render for MainBar {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        TitleBar::new()
            .child(h_flex().child(self.menus.clone()))
            .child(
                h_flex().gap_1().pr_2().child(
                    Button::new("title-search")
                        .ghost()
                        .icon(IconName::Search)
                        .accessibility_label("Search"),
                ),
            )
    }
}
```

### Your own close behaviour (Linux only)

On Linux the close button removes the window unless you pass
`on_close_window`; on other platforms the call does nothing.

```rust
use isonomic_ui::component::{TitleBar, WindowExt as _};
use isonomic_ui::*;

fn careful_close() -> impl IntoElement {
    TitleBar::new()
        .on_close_window(|_event, window, cx| {
            window.push_notification("Saving your notes first.", cx);
            window.remove_window();
        })
        .child(div().child("Field Notes"))
}
```

### A styled title bar

The bar implements `Styled`, so the theme's colors go straight on it.

```rust
use isonomic_ui::component::{ActiveTheme as _, TitleBar};
use isonomic_ui::*;

fn branded(cx: &App) -> impl IntoElement {
    TitleBar::new()
        .bg(cx.theme().primary)
        .border_color(cx.theme().primary)
        .child(
            div()
                .text_color(cx.theme().primary_foreground)
                .child("Field Notes"),
        )
}
```

### Window options for the title bar

Start the window's options from `TitleBar::window_options()`. It sets up
everything the bar needs, including letting the bar, not the system, handle
dragging and double clicks.

```rust
use isonomic_ui::component::TitleBar;
use isonomic_ui::*;

fn options(bounds: WindowBounds) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(bounds),
        ..TitleBar::window_options()
    }
}
```

Building `WindowOptions` by hand instead? Then fill in both of these:

```rust
use isonomic_ui::component::TitleBar;
use isonomic_ui::*;

fn hand_built_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitleBar::title_bar_options()),
        // On macOS this stops the system from also handling double clicks on
        // the bar and from holding back single clicks while it waits for one.
        app_owns_titlebar_drag: true,
        ..Default::default()
    }
}
```

## Platform Differences

### macOS

- The system's own window buttons stay, placed at 9 px from the top and
  left
- A double click does what the system setting says, through
  `window.titlebar_double_click()`
- Content starts 80 px in, clear of the window buttons
- The system bar is transparent, so the kit's bar shows through

### Windows

- The kit draws the window buttons and hands them to the system, so they
  behave like native ones
- Each button marks its area with `WindowControlArea`
- Buttons show hover and pressed states
- Each button is as wide as the bar is tall
- Content starts 12 px in

### Linux

- The kit draws the window buttons and handles their presses itself
- `on_close_window` replaces what the close button does
- A double click maximizes or restores the window
- A right press opens the window menu
- Dragging the bar moves the window

## API Reference

### TitleBar

| Method | Description |
| --- | --- |
| `new()` | A new, empty title bar |
| `child(element)` | Adds an element to the bar |
| `on_close_window(f)` | What the close button does, on Linux only |
| `title_bar_options()` | The `TitlebarOptions` the bar expects |
| `window_options()` | `WindowOptions` set up for the bar |

### Window configuration

| Field | Description |
| --- | --- |
| `appears_transparent` | Lets the bar show through the system's own; `true` |
| `traffic_light_position` | Where macOS puts its window buttons |
| `title` | The window's title; optional with a drawn bar |
| `app_owns_titlebar_drag` | Lets the bar handle dragging and double clicks, on macOS |

### Window dragging

On every platform the empty part of the bar is a drag area: press and
move to move the window. A press that lands on a control inside the bar,
such as a button, stays with that control.

### Constants

| Constant | Value | Description |
| --- | --- | --- |
| `TITLE_BAR_HEIGHT` | 40 px | The default theme's bar height. The bar reads `cx.theme().layout.top_bar_height`; change it with `Theme::set_top_bar_height` |
| start padding | 80 px on macOS, 12 px elsewhere | Room before the content |

[`TitleBar`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/title_bar.rs

## Examples

### Application title bar

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::menu::AppMenuBar;
use isonomic_ui::component::{IconName, TitleBar, h_flex};
use isonomic_ui::*;

struct WorkspaceBar {
    menus: Entity<AppMenuBar>,
}

impl Render for WorkspaceBar {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        TitleBar::new()
            .child(h_flex().child(self.menus.clone()))
            .child(
                h_flex()
                    .gap_1()
                    .pr_2()
                    .child(
                        Button::new("bar-preferences")
                            .ghost()
                            .icon(IconName::Settings)
                            .accessibility_label("Preferences"),
                    )
                    .child(
                        Button::new("bar-guide")
                            .ghost()
                            .icon(IconName::BookOpen)
                            .accessibility_label("Guide"),
                    ),
            )
    }
}
```

### Title bar with a path

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::{IconName, TitleBar, h_flex};
use isonomic_ui::*;

fn with_path() -> impl IntoElement {
    TitleBar::new()
        .child(
            h_flex()
                .gap_2()
                .child("Clients")
                .child(IconName::ChevronRight)
                .child("Halden")
                .child(IconName::ChevronRight)
                .child("Proposals"),
        )
        .child(
            h_flex()
                .gap_1()
                .pr_2()
                .child(
                    Button::new("path-find")
                        .ghost()
                        .icon(IconName::Search)
                        .accessibility_label("Find"),
                )
                .child(
                    Button::new("path-more")
                        .ghost()
                        .icon(IconName::Ellipsis)
                        .accessibility_label("More"),
                ),
        )
}
```

### A taller bar in the accent color

```rust
use isonomic_ui::component::{ActiveTheme as _, StyledExt as _, TitleBar};
use isonomic_ui::*;

fn accented(cx: &App) -> impl IntoElement {
    TitleBar::new()
        .h(px(42.))
        .bg(cx.theme().accent)
        .border_b_2()
        .border_color(cx.theme().border)
        .child(
            div()
                .font_semibold()
                .text_color(cx.theme().accent_foreground)
                .child("Field Notes"),
        )
}
```

### Title bar with a status

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::{ActiveTheme as _, IconName, Sizable as _, TitleBar, h_flex};
use isonomic_ui::*;

fn with_status(cx: &App) -> impl IntoElement {
    let quiet = cx.theme().muted_foreground;
    TitleBar::new()
        .child(
            h_flex()
                .gap_3()
                .child("ledger-2027.csv")
                .child(div().text_xs().text_color(quiet).child("Edited, not saved")),
        )
        .child(
            h_flex()
                .gap_2()
                .pr_2()
                .child(div().text_xs().text_color(quiet).child("Row 118 of 2,406"))
                .child(
                    Button::new("status-sync")
                        .small()
                        .ghost()
                        .icon(IconName::RefreshCw)
                        .tooltip("Sync now"),
                ),
        )
}
```

### Minimal title bar

```rust
use isonomic_ui::component::TitleBar;
use isonomic_ui::*;

fn centred_name() -> impl IntoElement {
    TitleBar::new().child(div().flex_1().text_center().child("meeting-notes.md"))
}
```

### Title bar with search

The bar's empty space moves the window, but a press on a field inside it
goes to the field.

```rust
use isonomic_ui::component::input::{Input, InputState};
use isonomic_ui::component::{Sizable as _, TitleBar, h_flex};
use isonomic_ui::*;

struct SearchBar {
    query: Entity<InputState>,
}

impl SearchBar {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            query: cx.new(|cx| InputState::new(window, cx).placeholder("Find a file")),
        }
    }
}

impl Render for SearchBar {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        TitleBar::new().child(
            h_flex()
                .gap_3()
                .child("Files")
                .child(div().w(px(220.)).child(Input::new(&self.query).small())),
        )
    }
}
```

## Notes

- The bar takes care of each platform's look and behaviour by itself
- The kit draws window buttons only on Windows and Linux; macOS keeps its
  own
- Moving, maximizing and the window menu go through the window, so they
  match the rest of the system
- Keep each platform's habits in mind when restyling the bar
- The empty part of the bar moves the window; controls inside it keep their
  presses
