# Menu

Popup menus opened from a button and context menus opened with a right
click. Rows carry icons, shortcut hints, ticks, links, labels, separators,
submenus or your own element, all reachable from the keyboard.

## Import

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::menu::{ContextMenuExt, DropdownMenu, PopupMenu, PopupMenuItem};
use isonomic_ui::{Action, actions};
```

## Usage

### ContextMenu

`context_menu` turns any element with an id into a right-click target:

```rust
use isonomic_ui::component::menu::ContextMenuExt as _;
use isonomic_ui::*;

actions!(notes, [Pin, Archive]);

fn note_card() -> impl IntoElement {
    div()
        .id("note-card")
        .child("Right-click this note")
        .context_menu(|menu, _window, _cx| {
            menu.menu("Pin", Box::new(Pin))
                .separator()
                .menu("Archive", Box::new(Archive))
        })
}
```

The builder runs each time the menu opens, by right click or long press,
after that event is handled; an open menu is never rebuilt, and a builder
that adds no rows opens nothing.

To track whether it is open, set a flag in the builder and listen for the
`DismissEvent` the menu sends when it closes. A second right click builds a
fresh menu, so keep the subscription in a field the next one replaces:

```rust
use isonomic_ui::component::menu::ContextMenuExt as _;
use isonomic_ui::*;

actions!(tracks, [Play]);

struct Playlist {
    showing: bool,
    _closed: Option<Subscription>,
}

impl Render for Playlist {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        div().id("playlist").context_menu(move |menu, _, cx| {
            let popup = cx.entity();
            _ = owner.update(cx, |this, cx| {
                this.showing = true;
                this._closed = Some(cx.subscribe(&popup, |this, _, _: &DismissEvent, cx| {
                    this.showing = false;
                    cx.notify();
                }));
            });
            menu.menu("Play next", Box::new(Play))
        })
    }
}
```

### Opening the menu from the keyboard

Keyboard users open a context menu with Shift+F10, or the Menu key where the keyboard has one. Keep a
`ContextMenuHandle` in your view, attach it with `handle`, and call
`open_at` with a point in window coordinates, such as the corner of the
active row. It opens the same menu a right click opens, takes focus, and
gives it back on dismiss. A point outside the trigger, as it was last
drawn, moves to its nearest edge. Attach each handle to one trigger; while
no trigger is drawn with it, `open_at` returns `false` and opens nothing.
`close` closes the menu as Escape does, and gives focus back.

A context menu also closes when focus moves elsewhere, by the user or in
code, other than back into its trigger; focus stays where it went. Focus
changes are seen while the window is active, so a move made while it is in
the background leaves the menu open. Give each trigger its own id, as rows of
a list need anyway: triggers without one share a menu, and focus moving into
another of them closes it.

```rust
use isonomic_ui::component::menu::{ContextMenuExt as _, ContextMenuHandle};
use isonomic_ui::*;

actions!(rows, [OpenRowMenu, Rename]);

fn bind_row_menu_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("shift-f10", OpenRowMenu, Some("Rows"))]);
}

struct Rows {
    focus: FocusHandle,
    menu: ContextMenuHandle,
    active_row: Bounds<Pixels>,
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("rows")
            .key_context("Rows")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &OpenRowMenu, window, cx| {
                this.menu.open_at(this.active_row.origin, window, cx);
            }))
            .context_menu(|menu, _, _| menu.menu("Rename", Box::new(Rename)))
            .handle(&self.menu)
    }
}
```

### DropdownMenu

`dropdown_menu` opens a menu from a `Button`, a sidebar header or footer,
or an input group button:

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use isonomic_ui::*;

actions!(project, [NewBoard, Quit]);

fn project_menu() -> impl IntoElement {
    Button::new("project-menu")
        .label("Project")
        .dropdown_menu(|menu, _, _| {
            menu.menu("New board", Box::new(NewBoard))
                .item(PopupMenuItem::new("Say hello").on_click(|_, _, _| println!("hello")))
                .separator()
                .menu("Quit", Box::new(Quit))
        })
}
```

Rows are normally tied to an `Action`, so a row shows the key bound to its
action without extra work. For a row with no action, give a
`PopupMenuItem` an `on_click` closure.

### Anchor Position

Choose which corner of the trigger the menu hangs from:

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::menu::DropdownMenu as _;
use isonomic_ui::*;

actions!(view_menu, [Zoom, Reset]);

fn right_aligned() -> impl IntoElement {
    Button::new("view-menu")
        .label("View")
        .dropdown_menu_with_anchor(Anchor::TopRight, |menu, _window, _cx| {
            menu.menu("Zoom in", Box::new(Zoom))
                .menu("Actual size", Box::new(Reset))
        })
}
```

### Icons

An icon in front of a label makes a row quicker to spot:

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::menu::PopupMenu;
use isonomic_ui::*;

actions!(tools, [Find, Preferences, Profile]);

fn with_icons(menu: PopupMenu) -> PopupMenu {
    menu.menu_with_icon("Find", IconName::Search, Box::new(Find))
        .menu_with_icon("Preferences", IconName::Settings, Box::new(Preferences))
        .menu_with_icon("Profile", IconName::User, Box::new(Profile))
}
```

Icons are drawn small unless the `Icon` was given a size of its own, such
as `Icon::new(IconName::User).with_size(Size::Medium)`.

### Disabled State

A disabled row is faint and cannot be picked:

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::menu::PopupMenu;
use isonomic_ui::*;

actions!(publish, [Preview, Publish, Unpublish]);

fn with_disabled(menu: PopupMenu, can_publish: bool) -> PopupMenu {
    menu.menu("Preview", Box::new(Preview))
        .menu_with_disabled("Publish", Box::new(Publish), !can_publish)
        .menu_with_icon_and_disabled("Unpublish", IconName::EyeOff, Box::new(Unpublish), true)
}
```

### Check state

Checked rows show a tick:

```rust
use isonomic_ui::component::menu::PopupMenu;
use isonomic_ui::*;

actions!(layout, [ShowRuler, ShowGrid]);

fn with_checks(menu: PopupMenu, ruler: bool, grid: bool) -> PopupMenu {
    menu.menu_with_check("Ruler", ruler, Box::new(ShowRuler))
        .menu_with_check("Grid", grid, Box::new(ShowGrid))
}
```

The tick sits at the start of the row and takes the place of the row's icon
if it has one; `check_side(Side::Right)` on the menu moves ticks to the end.

### Separators

Separators split rows into groups. A separator at the very top, or right
after another one, is skipped:

```rust
use isonomic_ui::component::menu::PopupMenu;
use isonomic_ui::*;

actions!(edit_groups, [Undo, Redo, Print]);

fn grouped(menu: PopupMenu) -> PopupMenu {
    menu.menu("Undo", Box::new(Undo))
        .menu("Redo", Box::new(Redo))
        .separator()
        .menu("Print", Box::new(Print))
}
```

### Labels

Labels are headings that cannot be picked:

```rust
use isonomic_ui::component::menu::PopupMenu;
use isonomic_ui::*;

actions!(arrange, [ByName, BySize]);

fn labelled(menu: PopupMenu) -> PopupMenu {
    menu.label("Sort by")
        .menu("Name", Box::new(ByName))
        .menu("Size", Box::new(BySize))
}
```

### Link MenuItem

Link rows open an address in the browser and show an external-link icon,
which `external_link_icon(false)` hides for the rows that follow:

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::menu::PopupMenu;
use isonomic_ui::*;

fn links(menu: PopupMenu) -> PopupMenu {
    let repo = "https://github.com/isonomic-org/isonomic-ui-kit";
    menu.link_with_icon("Source", IconName::Github, repo)
        .separator()
        .external_link_icon(false)
        .link("Releases", format!("{repo}/releases"))
}
```

### Custom Element

A row can draw any element, with or without an icon in front:

```rust
use isonomic_ui::component::menu::PopupMenu;
use isonomic_ui::component::{ActiveTheme as _, IconName, h_flex, v_flex};
use isonomic_ui::*;

actions!(account, [SwitchTeam, Storage]);

fn rich_rows(menu: PopupMenu) -> PopupMenu {
    menu.menu_element(Box::new(SwitchTeam), |_, cx| {
        let hint = div().text_xs().text_color(cx.theme().muted_foreground);
        v_flex().child("Design team").child(hint.child("4 members"))
    })
    .menu_element_with_icon(IconName::HardDrive, Box::new(Storage), |_, _| {
        h_flex().gap_2().child("Storage").child("82% used")
    })
}
```

For a custom row with a click handler instead of an action, pass
`PopupMenuItem::element(...).on_click(...)` to `item`.

### Keyboard Shortcuts

A row shows the key bound to its action:

```rust
use isonomic_ui::component::menu::PopupMenu;
use isonomic_ui::*;

actions!(clip, [Duplicate, Rename, Trash]);

// Bound elsewhere, e.g. KeyBinding::new("f2", Rename, Some("canvas")).
fn with_shortcuts(menu: PopupMenu, canvas: FocusHandle) -> PopupMenu {
    menu.action_context(canvas)
        .menu("Duplicate", Box::new(Duplicate))
        .menu("Rename", Box::new(Rename))
        .menu("Move to trash", Box::new(Trash))
}
```

The hint comes from where the action is sent: the `action_context` if set,
otherwise the key contexts around the trigger. A row with no binding can
show one with `PopupMenuItem::shortcut("cmd-shift-d")`.

### Submenus

A submenu opens beside its row:

```rust
use isonomic_ui::component::menu::PopupMenu;
use isonomic_ui::*;

actions!(insert, [Table, Line, Bar]);

fn nested(menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    menu.menu("Table", Box::new(Table))
        .submenu("Chart", window, cx, |sub, _, _| {
            sub.menu("Line chart", Box::new(Line))
                .menu("Bar chart", Box::new(Bar))
        })
}
```

### Submenus with Icons

`submenu_with_icon` puts an icon on the row that opens the submenu:

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::menu::PopupMenu;
use isonomic_ui::*;

actions!(theme_pick, [Light, Dark]);

fn appearance(menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>) -> PopupMenu {
    let icon = Some(IconName::Palette.into());
    menu.submenu_with_icon(icon, "Theme", window, cx, |sub, _, _| {
        sub.menu_with_icon("Light", IconName::Sun, Box::new(Light))
            .menu_with_icon("Dark", IconName::Moon, Box::new(Dark))
    })
}
```

### Scrollable Menus

Long menus can scroll, and submenus still open from them:

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::menu::DropdownMenu as _;
use isonomic_ui::*;

#[derive(Action, Clone, PartialEq)]
#[action(namespace = fonts, no_json)]
struct PickSize(u32);

fn font_sizes() -> impl IntoElement {
    Button::new("font-size")
        .label("Size")
        .dropdown_menu(|menu, _, _| {
            (8..=72).step_by(2).fold(
                menu.scrollable(true).max_h(px(260.)).label("Points"),
                |menu, pt| menu.menu(format!("{pt} pt"), Box::new(PickSize(pt))),
            )
        })
}
```

A scrolling menu opens with its first checked row at the top, the way a picker
opens on its current value. For a list of commands where a tick only reports a
state, add `.open_at_first_item(true)`: the menu then opens at its first row.

### Menu Sizing

`min_w`, `max_w` and `max_h` take `Pixels`, as in
`menu.min_w(px(180.)).max_h(px(320.)).scrollable(true)`. The defaults are a
minimum width of 8 rem, a maximum width of 31.25 rem and a maximum height of
half the window, at most 28.125 rem.

### Action Context

`action_context` names the focus handle that receives the actions and gets
focus back when the menu closes:

```rust
use isonomic_ui::component::menu::PopupMenu;
use isonomic_ui::*;

actions!(board, [AddCard, ClearBoard]);

fn to_board(menu: PopupMenu, board: FocusHandle) -> PopupMenu {
    menu.action_context(board)
        .menu("Add card", Box::new(AddCard))
        .menu("Clear board", Box::new(ClearBoard))
}
```

A submenu without a context of its own uses the nearest parent's, for both
actions and hints; give it one to send that branch elsewhere.

## API Reference

- [`PopupMenu`]: the menu and its builder methods.
- [`PopupMenuItem`]: one row, for rows the shortcut methods do not cover.
- [`ContextMenuExt`]: `context_menu` on any interactive element.
- [`ContextMenuHandle`]: opens a context menu from code with `open_at`,
  closes it with `close`; `is_open` says whether it is open.
- [`DropdownMenu`]: `dropdown_menu` and `dropdown_menu_with_anchor` on a
  trigger.

[`PopupMenu`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/menu/popup_menu.rs
[`PopupMenuItem`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/menu/popup_menu.rs
[`ContextMenuExt`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/menu/context_menu.rs
[`ContextMenuHandle`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/menu/context_menu_handle.rs
[`DropdownMenu`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/menu/dropdown_menu.rs

## Examples

### File Manager Context Menu

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::menu::ContextMenuExt as _;
use isonomic_ui::*;

actions!(files, [OpenItem, CopyItem, NewDoc, NewDir, TrashItem]);

fn file_row() -> impl IntoElement {
    div()
        .id("file-row")
        .child("report.xlsx")
        .context_menu(|menu, window, cx| {
            menu.menu_with_icon("Open", IconName::FolderOpen, Box::new(OpenItem))
                .menu_with_icon("Copy", IconName::Copy, Box::new(CopyItem))
                .submenu("Create", window, cx, |sub, _, _| {
                    sub.menu_with_icon("Document", IconName::FileText, Box::new(NewDoc))
                        .menu_with_icon("Folder", IconName::Folder, Box::new(NewDir))
                })
                .separator()
                .menu_destructive_with_icon("Delete", IconName::Delete, Box::new(TrashItem))
        })
}
```

### Add MenuItem without action

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use isonomic_ui::*;

actions!(more, [Feedback]);

fn favourites() -> impl IntoElement {
    Button::new("favourites")
        .label("More")
        .dropdown_menu(|menu, _, _| {
            menu.item(
                PopupMenuItem::new("Add to favourites")
                    .icon(IconName::Heart)
                    .on_click(|_, _, _| println!("added")),
            )
            .separator()
            .menu("Send feedback", Box::new(Feedback))
        })
}
```

### Editor Menu with Shortcuts

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::menu::DropdownMenu as _;
use isonomic_ui::*;

actions!(writer, [Save, Search, Wrap]);

fn file_menu(writer: FocusHandle, wrap: bool) -> impl IntoElement {
    Button::new("writer-file")
        .label("File")
        .dropdown_menu(move |menu, _, _| {
            menu.action_context(writer.clone())
                .menu("Save", Box::new(Save))
                .menu("Find", Box::new(Search))
                .separator()
                .menu_with_check("Wrap lines", wrap, Box::new(Wrap))
        })
}
```

### Settings Menu with Custom Elements

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::menu::DropdownMenu as _;
use isonomic_ui::component::{IconName, h_flex, v_flex};
use isonomic_ui::*;

actions!(prefs, [ToggleCompact, OpenAccount, Logout]);

fn preferences(compact: bool) -> impl IntoElement {
    Button::new("prefs")
        .label("Preferences")
        .dropdown_menu(move |menu, _, _| {
            let state = if compact { "On" } else { "Off" };
            menu.label("Layout")
                .menu_element_with_check(compact, Box::new(ToggleCompact), move |_, _| {
                    h_flex().gap_2().child("Compact rows").child(state)
                })
                .separator()
                .menu_element_with_icon(IconName::CircleUser, Box::new(OpenAccount), |_, _| {
                    v_flex().child("Lena Okafor").child("lena@example.org")
                })
                .menu("Log out", Box::new(Logout))
        })
}
```

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `Up` / `Down` | Move between rows |
| `Left` / `Right` | Leave or enter a submenu |
| `Enter` | Run the highlighted row |
| `Escape` | Close the menu |

## Best Practices

1. Group related rows with separators.
2. Give the same action the same icon everywhere.
3. Put the most used rows first.
4. Bind keys to frequent actions; the menu shows them.
5. Move rarely used choices into submenus.
6. Start labels with a verb that says what happens.
7. Turn on `scrollable` past about a dozen rows.

## Overview

Actions and choices behind any trigger, with icons, shortcut hints, ticks,
destructive rows and submenus. One `PopupMenu` builder fills both the
button menu and the right-click menu.

## When to use

- Actions on one item behind an overflow button: rerun, move, delete.
- A choice that changes the view at once, such as sort order, as ticks.
- Account menus with a heading and submenus for language or theme.

## When not to use

- A value for a form field: use `Select`.
- Searching many commands: use the command palette.
- A short form or explanation: use `Popover`.

## Usage with your data

Build an overflow menu for one of your records:

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::menu::DropdownMenu as _;
use isonomic_ui::*;

actions!(jobs, [RetryJob, PinJob, DropJob]);

fn job_actions(id: SharedString, pinned: bool) -> impl IntoElement {
    Button::new(id)
        .ghost()
        .icon(IconName::Ellipsis)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
            menu.menu_with_icon("Retry", IconName::RefreshCw, Box::new(RetryJob))
                .menu_with_check("Pinned", pinned, Box::new(PinJob))
                .separator()
                .menu_destructive("Delete job", Box::new(DropJob))
        })
}
```

## More API reference

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `PopupMenuItem::new` / `element` | label / `Fn(&mut Window, &mut App) -> impl IntoElement` | none | A plain row, or one that draws your own element. |
| `icon` / `checked` / `destructive` | `impl Into<Icon>` / `bool` / method | none | Icon before the label, a tick, or the danger colour. |
| `shortcut` | `&'static str` | none | A hint shown at the end; a bound action's key wins. |
| `action` / `on_click` | `Box<dyn Action>` / `Fn(&ClickEvent, &mut Window, &mut App)` | none | What happens when the row is picked. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Down` or `Up` | Next or previous row, wrapping round and skipping disabled rows. |
| `Home` or `End` | First or last row that can be picked. A control inside the menu, such as a slider, keeps these keys while it has focus. |
| a letter | Jump to the next row that starts with what you typed. |
| `Enter` or `Space` | Pick the row, or open its submenu. While you are typing a row's name, `Space` is part of the name. |
| `Right` or `Left` | Step into a submenu and back out. |
| `Escape` | Close the menu; focus returns to where it was. |
| `Shift+F10` | Open a context menu, when the app binds it to `ContextMenuHandle::open_at`. |

## Accessibility

- The list has the menu role and each row the menu-item role; the trigger
  looks selected while the menu is open.
- Disabled rows are skipped by the keyboard, cannot be activated and are
  announced as disabled. A separator is announced as a separator, not a row.
- When the menu closes, focus returns to where it was.
- A context menu closes when focus moves outside it and its trigger.

## Motion

- The menu opens with the kit's popover transition, and submenus appear
  beside their row.
- With reduced motion turned on, the menu appears and disappears at once.

## Responsive behavior

- The menu is drawn above the window's content, so no clipping cuts it
  off, and it stays attached to its trigger.
- A long menu stops at its maximum height; `scrollable` adds a scrollbar.
- A submenu flips to the other side when there is no room.
- Colours come from the theme, so light and dark themes just work.

## Related

- `Popover`: a floating card for any content.
- `Select`: one value for a form field.
- `Command`: search and run commands.

## Usage with groups

Group rows with labels and separators and mix plain rows with checked
ones. One builder function can feed both `dropdown_menu` and
`context_menu`:

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::menu::{PopupMenu, PopupMenuItem};
use isonomic_ui::*;

actions!(reply, [CopyReply, ToggleSources, DeleteReply]);

fn reply_menu(menu: PopupMenu, sources: bool) -> PopupMenu {
    menu.item(
        PopupMenuItem::new("Copy")
            .icon(IconName::Copy)
            .action(Box::new(CopyReply))
            .shortcut("cmd-c"),
    )
    .separator()
    .label("Display")
    .menu_with_check("Show sources", sources, Box::new(ToggleSources))
    .separator()
    .menu_destructive_with_icon("Delete", IconName::Delete, Box::new(DeleteReply))
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `PopupMenu::item` | `impl Into<PopupMenuItem>` | none | Adds the next row. |
| `context_menu` | builder closure | none | The area that opens the menu on a right click or long press. |
| `dropdown_menu_with_anchor` | `impl Into<Anchor>` | `Anchor::TopLeft` | Placement against the trigger. |
| `on_open_change` | `Fn(&bool, &mut Window, &mut App)` | none | Reports when the menu opens and closes. |
