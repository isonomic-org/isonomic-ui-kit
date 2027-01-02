# Drawer

A panel that slides in from one edge of the window, sometimes called a
drawer or a slide-over. It gives extra room for content without leaving
the current view, which suits navigation, forms, filters, details of a
selected item, or anything else that supports the main screen.

## Import

```rust
use isonomic_ui::component::{Placement, WindowExt as _};
```

## Usage

### Where drawers render

Drawers are drawn by the window's `Root`, which mounts the active one for
you. Open your window with the kit's window helper, or wrap your top view
in `Root::new`; your own views never draw the overlay layer themselves.

### Basic Drawer

`open_drawer` takes a closure that fills in a fresh `Drawer`. It is called
on every frame while the drawer is open, so whatever it reads stays
current.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn show_details(window: &mut Window, cx: &mut App) {
    window.open_drawer(cx, |drawer, _window, _cx| {
        drawer
            .title("Order 1042")
            .child("Two items, paid by card, ships tomorrow.")
    });
}
```

### Content with its own header

Set `title_bar(false)` to remove the whole title row, including its close
button and padding. Connect the content's close button to `Drawer::dismiss`
so it runs `on_close` just like Escape and a click on the overlay. Use
`window.close_drawer(cx)` for a programmatic close without notification.

```rust
use isonomic_ui::component::{WindowExt as _, button::Button, drawer::Drawer, h_flex};
use isonomic_ui::*;

fn details(window: &mut Window, cx: &mut App) {
    window.open_drawer(cx, |drawer, _, _| {
        drawer
            .title_bar(false)
            .child(
                h_flex()
                    .justify_between()
                    .child("Version history")
                    .child(Button::new("done").label("Done").on_click(Drawer::dismiss)),
            )
            .child("No earlier versions.")
    });
}
```

### Drawer with Placement

Without a placement a drawer comes in from the right. `open_drawer_at` picks
the edge.

```rust
use isonomic_ui::component::{Placement, WindowExt as _};
use isonomic_ui::*;

fn from_edge(edge: Placement, window: &mut Window, cx: &mut App) {
    window.open_drawer_at(edge, cx, move |drawer, _window, _cx| {
        drawer.title(format!("From the {edge} edge"))
    });
}

fn open_all_four(window: &mut Window, cx: &mut App) {
    for edge in [
        Placement::Left,
        Placement::Right,
        Placement::Top,
        Placement::Bottom,
    ] {
        from_edge(edge, window, cx);
    }
}
```

Only one drawer is open at a time, so the last call in `open_all_four` is
the one that stays.

### Drawer with Custom Size

`size` sets the width of a left or right drawer and the height of a top or
bottom one. It defaults to 350 pixels. A drawer that would extend beyond
the available space shrinks to fit and returns to its preferred size
when the window grows.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn wide_preview(window: &mut Window, cx: &mut App) {
    window.open_drawer(cx, |drawer, _window, _cx| {
        drawer
            .title("Preview")
            .size(px(560.))
            .child("Room for a full page preview.")
    });
}
```

### Drawer with Form Content

Create the field states before opening the drawer and move them into the
closure. `footer` puts a row of actions at the bottom.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::date_picker::{DatePicker, DatePickerState};
use isonomic_ui::component::input::{Input, InputState};
use isonomic_ui::component::{WindowExt as _, h_flex, v_flex};
use isonomic_ui::*;

fn book_visit(window: &mut Window, cx: &mut App) {
    let guest = cx.new(|cx| InputState::new(window, cx).placeholder("Guest name"));
    let day = cx.new(|cx| DatePickerState::new(window, cx));
    window.open_drawer(cx, move |drawer, _window, _cx| {
        drawer
            .title("Book a visit")
            .child(
                v_flex()
                    .gap_3()
                    .child("Who is coming, and when?")
                    .child(Input::new(&guest))
                    .child(DatePicker::new(&day).placeholder("Visit date")),
            )
            .footer(
                h_flex()
                    .gap_2()
                    .child(Button::new("book").primary().label("Book"))
                    .child(
                        Button::new("discard")
                            .label("Discard")
                            .on_click(|_, window, cx| window.close_drawer(cx)),
                    ),
            )
    });
}
```

### Overlay Options

A drawer dims the rest of the window with an overlay, and a click on the
overlay closes it. Both can be turned off.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn must_choose(window: &mut Window, cx: &mut App) {
    window.open_drawer(cx, |drawer, _window, _cx| {
        drawer
            .title("Pick a workspace")
            .overlay(true)
            .overlay_closable(false)
            .child("Choose one to carry on.")
    });
}

fn side_panel(window: &mut Window, cx: &mut App) {
    window.open_drawer(cx, |drawer, _window, _cx| {
        drawer
            .title("Inspector")
            .overlay(false)
            .child("The window behind stays bright and usable.")
    });
}
```

### Resizable Drawer

People can drag the inner edge of a drawer to resize it. `resizable(false)`
fixes the size.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn fixed_panel(window: &mut Window, cx: &mut App) {
    window.open_drawer(cx, |drawer, _window, _cx| {
        drawer
            .title("Fixed width")
            .resizable(false)
            .size(px(320.))
            .child("This edge does not move.")
    });
}
```

### Custom Margin and Positioning

A drawer starts below the title bar. The gap comes from the theme's drawer
settings, so set it once for the whole application, for example to zero in
a window without a title bar.

```rust
use isonomic_ui::component::Theme;
use isonomic_ui::*;

fn drawers_start_lower(cx: &mut App) {
    Theme::global_mut(cx).drawer.margin_top = px(48.);
}
```

### Drawer with List

A drawer can hold any view, such as a list kept in an entity. Pass the
entity in and render it inside the drawer.

```rust
use isonomic_ui::component::list::{List, ListDelegate, ListState};
use isonomic_ui::component::{ActiveTheme as _, Placement, WindowExt as _};
use isonomic_ui::*;

fn recent_files<D: ListDelegate>(files: Entity<ListState<D>>, window: &mut Window, cx: &mut App) {
    window.open_drawer_at(Placement::Left, cx, move |drawer, _window, cx| {
        drawer.title("Recent files").size(px(380.)).child(
            div()
                .size_full()
                .rounded(cx.theme().radius)
                .border_1()
                .border_color(cx.theme().border)
                .child(List::new(&files)),
        )
    });
}
```

### Close Event Handling

`on_close` runs when the drawer is dismissed by its close button, the
overlay or Escape.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::*;

fn with_goodbye(window: &mut Window, cx: &mut App) {
    window.open_drawer(cx, |drawer, _window, _cx| {
        drawer
            .title("Filters")
            .child("Narrow the list down.")
            .on_close(|_, window, cx| {
                window.push_notification("Filters kept for next time", cx);
            })
    });
}
```

### Navigation Drawer

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::{Placement, WindowExt as _, v_flex};
use isonomic_ui::*;

fn main_menu(window: &mut Window, cx: &mut App) {
    window.open_drawer_at(Placement::Left, cx, |drawer, _window, _cx| {
        let entry =
            |id: &'static str, label: &'static str| Button::new(id).ghost().w_full().label(label);
        drawer.title("Menu").size(px(260.)).child(
            v_flex()
                .gap_1()
                .child(entry("nav-inbox", "Inbox"))
                .child(entry("nav-reports", "Reports"))
                .child(entry("nav-team", "Team"))
                .child(entry("nav-sign-out", "Sign out")),
        )
    });
}
```

### Custom Styling

`Drawer` implements `Styled`, so the panel's fill, text colour, border and
padding can all be set.

```rust
use isonomic_ui::component::{ActiveTheme as _, WindowExt as _};
use isonomic_ui::*;

fn tinted(window: &mut Window, cx: &mut App) {
    window.open_drawer(cx, |drawer, _window, cx| {
        let theme = cx.theme();
        drawer
            .title("Highlights")
            .bg(theme.secondary)
            .text_color(theme.secondary_foreground)
            .border_color(theme.info)
            .child("A softer panel for side notes.")
    });
}
```

### Programmatic Close

`close_drawer` closes the open drawer, whether you call it from a button
inside it or from anywhere else that has the window.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::button::Button;
use isonomic_ui::*;

fn done_button() -> impl IntoElement {
    Button::new("done")
        .label("Done")
        .on_click(|_, window, cx| window.close_drawer(cx))
}

fn close_if_open(window: &mut Window, cx: &mut App) {
    if window.has_active_drawer(cx) {
        window.close_drawer(cx);
    }
}
```

## API Reference

### Window Extensions

| Method | Description |
| --- | --- |
| `open_drawer(cx, build)` | Opens a drawer from the right edge |
| `open_drawer_at(placement, cx, build)` | Opens a drawer from the given edge |
| `has_active_drawer(cx)` | Whether a drawer is open |
| `close_drawer(cx)` | Closes the open drawer |

### Drawer Builder

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `title` | `impl IntoElement` | none | The heading at the top of the drawer |
| `title_bar` | `bool` | `true` | Show the standard title row and close button |
| `child` / `children` | `impl IntoElement` | none | Content of the body |
| `footer` | `impl IntoElement` | none | A row at the bottom, usually actions |
| `size` | `impl Into<DefiniteLength>` | `px(350.)` | Width for left and right drawers, height for top and bottom |
| `resizable` | `bool` | `true` | Whether the inner edge can be dragged |
| `overlay` | `bool` | `true` | Dims the rest of the window |
| `overlay_closable` | `bool` | `true` | Closes the drawer on a click on the overlay |
| `on_close` | `Fn(&ClickEvent, &mut Window, &mut App)` | none | Runs when the drawer is dismissed |

The gap above a drawer is `Theme::drawer.margin_top`, the title bar height
by default.

### Placement Options

| Value | Description |
| --- | --- |
| `Placement::Left` | Comes in from the left |
| `Placement::Right` | Comes in from the right (the default) |
| `Placement::Top` | Comes down from the top |
| `Placement::Bottom` | Comes up from the bottom |

When the layout runs right to left, the two sides trade places so a drawer comes from the
reading start or end as expected.

### Styling Methods

| Method | Description |
| --- | --- |
| `bg(color)` | The panel's fill |
| `text_color(color)` | The colour of its text |
| `border_color(color)` | The colour of its edge |
| `p_*()`, `px_*()`, `py_*()` | Padding |
| `gap_*()` | Space between its children |

## Examples

### Settings Panel

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::checkbox::Checkbox;
use isonomic_ui::component::{Placement, WindowExt as _, h_flex, v_flex};
use isonomic_ui::*;

fn preferences(window: &mut Window, cx: &mut App) {
    window.open_drawer_at(Placement::Right, cx, |drawer, _window, _cx| {
        drawer
            .title("Preferences")
            .size(px(360.))
            .child(
                v_flex()
                    .gap_3()
                    .child("Display")
                    .child(Checkbox::new("compact").label("Compact rows"))
                    .child(Checkbox::new("motion").label("Reduce motion"))
                    .child("Email")
                    .child(Checkbox::new("digest").label("Weekly digest")),
            )
            .footer(
                h_flex()
                    .justify_end()
                    .gap_2()
                    .child(Button::new("prefs-cancel").label("Cancel"))
                    .child(Button::new("prefs-save").primary().label("Save")),
            )
    });
}
```

### File Browser

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::{IconName, Placement, Sizable as _, WindowExt as _, h_flex, v_flex};
use isonomic_ui::*;

fn browse(tree: AnyView, window: &mut Window, cx: &mut App) {
    window.open_drawer_at(Placement::Left, cx, move |drawer, _window, _cx| {
        let tools = h_flex()
            .gap_1()
            .p_1()
            .child(Button::new("add-file").small().icon(IconName::Plus))
            .child(Button::new("find-file").small().icon(IconName::Search));
        drawer.title("Project").size(px(300.)).child(
            v_flex()
                .size_full()
                .child(tools)
                .child(div().flex_1().overflow_hidden().child(tree.clone())),
        )
    });
}
```

### Help Panel

```rust
use isonomic_ui::component::key_hint::KeyHint;
use isonomic_ui::component::{Placement, WindowExt as _, h_flex};
use isonomic_ui::*;

fn shortcut(keys: &'static str, what: &'static str) -> impl IntoElement {
    let key = Keystroke::parse(keys).ok().map(KeyHint::new);
    h_flex().gap_1().children(key).child(what)
}

fn help(window: &mut Window, cx: &mut App) {
    window.open_drawer_at(Placement::Bottom, cx, |drawer, _window, _cx| {
        drawer.title("Keyboard help").size(px(180.)).child(
            h_flex()
                .gap_6()
                .child(shortcut("cmd-f", "Find"))
                .child(shortcut("cmd-shift-p", "Run a command"))
                .child(shortcut("cmd-,", "Open settings")),
        )
    });
}
```

## Best Practices

1. **Choose the edge on purpose**: left or right for navigation and
   details, top or bottom for short-lived content
2. **Keep sizes steady**: use the same drawer sizes throughout the
   application
3. **Name every drawer**: a clear title says what the panel is for
4. **Offer several ways out**: Escape, a click on the overlay and a close
   button
5. **Group the content**: use spacing and sections inside the drawer
6. **Think about small windows**: check how the drawer behaves when the
   window is narrow
7. **Build heavy content late**: create costly content when the drawer
   opens, not before
