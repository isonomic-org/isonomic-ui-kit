# Command

A searchable list of commands, arranged in groups, with key hints taken
from real actions and full keyboard navigation. Place it inline in a view,
or inside a dialog opened with a shortcut. A virtual list draws only the
rows in view, so long lists stay quick.

The work is split in two. `Command` holds the entries and how they look.
`CommandState` holds what the person is doing with them: the query, focus,
the highlighted row, scrolling and the loading spinner.

## Import

```rust
use isonomic_ui::component::command::{
    Command, CommandEntry, CommandGroup, CommandItem, CommandState,
};
```

## Composition

Describe the palette on `Command` each render. Create one `CommandState` and
keep it for as long as the palette is shown.

```text
Command
├── CommandItem            ungrouped
├── CommandGroup
│   ├── CommandItem
│   └── CommandItem
├── separator
└── CommandGroup
    └── CommandItem

CommandState               query, focus, highlight, scrolling, loading
```

## Usage

### Inline

Declare actions and their key bindings while the application starts. The
default row looks up the active binding of an item's action, first inside the
palette's key context and then for the whole application, and shows it as a
key hint when one exists.

```rust
use isonomic_ui::component::command::{Command, CommandGroup, CommandItem, CommandState};
use isonomic_ui::component::{Disableable as _, Icon, IconName, v_flex};
use isonomic_ui::*;

actions!(notes_app, [NewNote, ShowStarred]);

fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-n", NewNote, Some("Command")),
        KeyBinding::new("cmd-s", ShowStarred, Some("Command")),
    ]);
}

struct Launcher {
    state: Entity<CommandState>,
}

impl Launcher {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| CommandState::new(window, cx));
        Self { state }
    }
}

impl Render for Launcher {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        Command::new(&self.state)
            .group(
                CommandGroup::new()
                    .label("Notes")
                    .item(
                        CommandItem::new()
                            .label("New note")
                            .icon(IconName::Plus)
                            .action(Box::new(NewNote)),
                    )
                    .item(
                        CommandItem::new()
                            .label("Starred")
                            .icon(IconName::Star)
                            .action(Box::new(ShowStarred)),
                    ),
            )
            .separator()
            .group(
                CommandGroup::new()
                    .label("Sync")
                    .item(
                        CommandItem::new()
                            .label("Sync now")
                            .icon(IconName::RefreshCw),
                    )
                    .item(CommandItem::new().label("Export all").disabled(true)),
            )
            .placeholder("Search notes and commands")
            .empty(|_, _, _| {
                v_flex()
                    .items_center()
                    .gap_2()
                    .child(Icon::new(IconName::Search).size_8())
                    .child("Nothing matches.")
            })
            .w(px(400.))
    }
}
```

Never type a shortcut out by hand: `action` supplies both what runs and the
hint shown. A custom row draws its own hint.

### Quick actions without search

`searchable(false)` gives a compact menu of actions with no search field.
Every entry stays visible, and `state.focus(window, cx)` focuses the palette
itself so the arrow keys, Enter and Escape still work.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::command::{Command, CommandItem, CommandState};
use isonomic_ui::*;

fn row_menu(state: &Entity<CommandState>) -> impl IntoElement {
    Command::new(state)
        .searchable(false)
        .items([
            CommandItem::new().label("Rename").icon(IconName::Replace),
            CommandItem::new().label("Copy link").icon(IconName::Copy),
            CommandItem::new().label("Remove").icon(IconName::Delete),
        ])
        .w(px(260.))
}
```

In a searchable palette `state.focus` targets the search field instead.
Without search, `on_query` never runs.

### In a dialog

Open the palette with `WindowExt::open_dialog`. `header` draws above the
search field and list; `footer` sits underneath. Escape first empties a
typed query. When there is nothing to empty (or the palette has no search
field), it calls `on_cancel` and passes Cancel on, so the dialog can close
itself; do not close it a second time from `on_cancel`.

```rust
use isonomic_ui::component::command::{Command, CommandItem, CommandState};
use isonomic_ui::component::{ActiveTheme as _, WindowExt as _, h_flex};
use isonomic_ui::*;

fn open_palette(palette: Entity<CommandState>, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _, _| {
        let palette = palette.clone();
        let dialog = dialog.close_button(false).p_0();
        dialog.content(move |content, _, _| {
            content.child(
                Command::new(&palette)
                    .bordered(false)
                    .placeholder("Jump to a project")
                    .items([
                        CommandItem::new().label("Website"),
                        CommandItem::new().label("Mobile app"),
                    ])
                    .on_confirm(|index, window, cx| {
                        window.push_notification(format!("Opening row {}", index.row), cx);
                    })
                    .on_cancel(|_window, _cx| println!("palette dismissed"))
                    .header(|state, _, cx| {
                        h_flex()
                            .justify_between()
                            .px_3()
                            .py_2()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .child("Projects")
                            .child(format!("{} shown", state.matched_count()))
                    })
                    .footer(|_, _, cx| {
                        h_flex()
                            .gap_4()
                            .px_3()
                            .py_2()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .child("Enter to open")
                            .child("Esc to close")
                    }),
            )
        })
    });
}
```

### Callbacks and actions

The callbacks are set on `Command`, not subscribed from the state.

```rust
use isonomic_ui::component::command::{Command, CommandItem, CommandState};
use isonomic_ui::*;

fn wired(state: &Entity<CommandState>, entries: Vec<CommandItem>) -> impl IntoElement {
    Command::new(state)
        .items(entries)
        .on_query(|query, _window, _cx| println!("searching for {query}"))
        .on_select(|index, _window, _cx| println!("previewing {index:?}"))
        .on_confirm(|index, _window, _cx| println!("chosen {index:?}"))
        .on_cancel(|_window, _cx| println!("closing"))
}
```

An `IndexPath` points into the entries of the latest render, before any
filtering: `items` live in section 0 at their list position, and groups use
their group and item positions after it. Filtering never changes a path.

`on_query` fires only on a real change of the typed text; if filtering
moved the highlight, `on_select` runs just before it. Moving the highlight
never runs an action. Confirming an enabled item runs its action, then
`on_confirm` while the window is still open, even for items without one.

### Dynamic entries

Keep results that arrive later, or change over time, in the view that owns
the palette, and build `Command` from them every time that view renders.

```rust
use isonomic_ui::component::command::{Command, CommandItem, CommandState};
use isonomic_ui::*;

struct CitySearch {
    state: Entity<CommandState>,
    found: Vec<CommandItem>,
}

impl CitySearch {
    fn lookup(&mut self, query: &str, cx: &mut Context<Self>) {
        self.found = ["Lisbon", "Lima", "Lyon"]
            .into_iter()
            .filter(|city| city.to_lowercase().contains(&query.to_lowercase()))
            .map(|city| CommandItem::new().label(city))
            .collect();
        cx.notify();
    }
}

impl Render for CitySearch {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        Command::new(&self.state)
            .filterable(false)
            .items(self.found.clone())
            .on_query(move |query, _window, cx| {
                let _ = owner.update(cx, |this, cx| this.lookup(query, cx));
            })
    }
}
```

Typing, highlighting and scrolling need no render of the owner. Its next
render installs the new entries and keeps the highlighted path if it still
exists.

## Searching

By default the palette matches the query as a substring of each item's label
and keywords, ignoring case; an empty query matches everything. A group
whose items are all filtered away hides its heading, and a separator left at
either end or next to another separator is not drawn. `highlight_matches(true)`
marks the matching part of each label, except in custom `child` rows and
in palettes that turned filtering off.

```rust
use isonomic_ui::component::command::CommandItem;

fn invoices() -> CommandItem {
    CommandItem::new()
        .label("Invoices")
        .keywords(["billing", "receipts"])
}
```

For your own or remote search, answer `on_query` by updating the entries in
your view, and switch the spinner on with `set_loading` while you wait: it
shows and the empty message stays hidden until the results arrive.

## Custom rows and virtualization

`CommandItem::child` replaces the icon and label of a row with a builder.
The builder may run several times, so it must have no side effects. A screen
reader does not see what it draws: keep a `label` on the item, and put any
note drawn beside it in `description`.

Every row is measured when the entries change, so custom rows may differ
in height while only the visible ones are drawn. Build them for the list's
width and keep them steady until the entries change.

```rust
use isonomic_ui::component::command::{Command, CommandItem, CommandState};
use isonomic_ui::component::{ActiveTheme as _, h_flex, v_flex};
use isonomic_ui::*;

fn tall_and_short(state: &Entity<CommandState>) -> impl IntoElement {
    Command::new(state)
        .item(
            CommandItem::new()
                .label("Short row")
                .child(|_, _| h_flex().w_full().py_1().child("One line")),
        )
        .item(CommandItem::new().label("Tall row").child(|_, cx| {
            v_flex().w_full().py_3().child("Weekly report").child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child("Sent every Monday at nine"),
            )
        }))
}
```

## Scroll bounce

```rust
use isonomic_ui::component::command::{Command, CommandState};
use isonomic_ui::*;

fn bouncy(state: &Entity<CommandState>) -> impl IntoElement {
    Command::new(state).scroll_bounce(true)
}
```

With `scroll_bounce(true)` the list stretches past its first or last row
under precise trackpad scrolling and springs back, just like `List`. The
search field and footer stay where they are. macOS, iOS and Android turn it
on by default; other systems leave it off, and reduced motion removes the
stretch.

## Command

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `&Entity<CommandState>` | none | A palette for that state. |
| `item` / `items` | `CommandItem` / `impl IntoIterator<Item = CommandItem>` | none | Adds ungrouped entries. |
| `group` / `separator` | `CommandGroup` / none | none | Adds a group, or a divider. |
| `searchable` | `bool` | `true` | Shows the search field and filters locally. |
| `filterable` | `bool` | `true` | `false` keeps every entry visible while the query still reaches `on_query`. |
| `highlight_matches` | `bool` | `false` | Marks the matching part of each label. |
| `on_query` | `Fn(&str, &mut Window, &mut App)` | none | The typed text changed. |
| `on_select` | `Fn(IndexPath, &mut Window, &mut App)` | none | Another row is highlighted. |
| `on_confirm` | `Fn(IndexPath, &mut Window, &mut App)` | none | Runs after a confirmed item's action, while the window is open. |
| `on_cancel` | `Fn(&mut Window, &mut App)` | none | Runs before Cancel is passed on, when Escape has no query to clear. |
| `placeholder` | `impl Into<SharedString>` | none | Text in the empty search field. |
| `empty` | `Fn(&CommandState, &mut Window, &mut App) -> impl IntoElement` | none | Content shown when nothing matches. |
| `max_h` | `impl Into<DefiniteLength>` | `18.75rem` | Tallest the list grows. |
| `bordered` | `bool` | `true` | Draws the outer border and rounding. |
| `header` / `footer` | `Fn(&CommandState, &mut Window, &mut App) -> impl IntoElement` | none | Content above the search field, or below the list. |
| `scroll_bounce` | `bool` | per platform | Lets the list stretch at its ends. |

Its frame takes any GPUI style method, as `Command` is `Styled`.

## CommandItem

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `fn() -> CommandItem` | none | An item; the palette gives it an identity of its own. |
| `label` | `impl Into<SharedString>` | none | The visible name and the default search text. |
| `icon` | `impl Into<Icon>` | none | The leading icon of the default row. |
| `action` | `Box<dyn Action>` | none | What a press or Enter dispatches; the default row shows its binding. |
| `checked` | `bool` | `false` | A trailing check; a key hint takes that place when there is one. |
| `keywords` | `impl IntoIterator<Item = impl Into<SharedString>>` | none | Extra words the default search matches. |
| `description` | `impl Into<SharedString>` | none | What a screen reader says after the label. Neither drawn nor searched. |
| `disabled` | `bool` | `false` | Not interactive, and skipped by the arrow keys. |
| `child` | `Fn(&mut Window, &mut App) -> impl IntoElement` | none | Replaces the content of the default row. |

## CommandGroup

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `fn() -> CommandGroup` | none | A group without a heading. |
| `label` | `impl Into<SharedString>` | none | The heading, hidden when every item is filtered away. |
| `item` / `items` | `CommandItem` / iterator | none | Adds items to the group. |
| `heading` | `Option<&SharedString>` | none | Reads the heading back. |

`CommandEntry` is an enum of `Item`, `Group` and `Separator`. It helps when
your view stores a mixed list of entries: add each one back onto a new
`Command` when rendering.

## CommandState

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(&mut Window, &mut Context<Self>)` | none | Empty state. |
| `query` / `set_query` | `SharedString` / `(query, window, cx)` | empty | Reads the query, or sets it as if it had been typed. |
| `selected_index` / `set_selected_index` | `Option<IndexPath>` | none | The highlighted item's path before filtering, or highlights one from code. |
| `matched_count` | `usize` | none | How many items match. |
| `focus` | `(&self, &mut Window, &mut App)` | none | Focuses the search field, or the palette when it has none. |
| `set_loading` / `is_loading` | `bool` | `false` | Shows the spinner and holds back the empty message. |

## Keyboard Shortcuts

| Key | Action |
| --- | --- |
| `Up` / `Down` | Moves the highlight, wrapping at the ends and skipping disabled items. |
| `Enter` | Confirms the highlighted item. |
| `Escape` | Clears a typed query first; with nothing to clear, calls `on_cancel` and passes Cancel on. |

## Best Practices

1. Describe fixed entries, groups, separators and search settings on
   `Command`.
2. Keep changing entries and late results in the view that owns the
   palette, and rebuild `Command` from them as it renders.
3. Bind real actions rather than writing shortcut text, so the hints and
   what runs never drift apart.
4. Keep `child` builders free of side effects, and use them for rows that
   need their own look or height.
5. Let the hosting dialog close itself after `on_cancel`; use the header and
   footer for status and hints of your own.
6. Give every palette that renders on its own a `CommandState` of its own.

## Overview

A single field to find and run anything in the application: everyday
commands with icons, grouped by purpose, with the shortcut of each shown
beside it.

## When to use

- A palette, opened with a shortcut, that runs actions from any part of the
  application
- People who live on the keyboard and want to reach any screen or command
  without the pointer

## When not to use

- As the only way to reach a feature: keep the regular navigation in view
  too
- For a handful of actions, where plain buttons are easier to discover

## Usage with your data

Group your own commands by purpose and run them by their position when one
is confirmed.

```rust
use isonomic_ui::component::IndexPath;
use isonomic_ui::component::command::{Command, CommandGroup, CommandItem, CommandState};
use isonomic_ui::*;

struct Tool {
    group: &'static str,
    name: &'static str,
}

fn tools_palette(state: &Entity<CommandState>, tools: &'static [Tool]) -> impl IntoElement {
    let mut palette = Command::new(state).placeholder("Type a command or search");
    for group in ["Create", "Go to"] {
        let items = tools
            .iter()
            .filter(|tool| tool.group == group)
            .map(|tool| CommandItem::new().label(tool.name));
        palette = palette.group(CommandGroup::new().label(group).items(items));
    }
    palette.on_confirm(move |index: IndexPath, _window, _cx| {
        println!("run group {} item {}", index.section, index.row);
    })
}
```

## API reference

The menu is the `Command` described above: groups through `Command::group`,
rows through `CommandItem` with `label`, `icon`, `keywords` and `action`,
the field's text through `placeholder`, a run command through `on_confirm`,
and Escape in an empty field through `on_cancel`, where your dialog closes.
`CommandState::focus` puts the caret in the field when the palette appears.

Source: [`Command`], [`CommandItem`] and [`CommandState`].

[`Command`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/command/command.rs
[`CommandItem`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/command/item.rs
[`CommandState`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/command/state.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Up` / `Down` | Moves one row at a time across every group. |
| `Enter` | Runs the highlighted command. |
| `Escape` | Empties the field, then closes. |

## Accessibility

- The search field is a combo box that opens the list below it. Focus stays
  in the field: the arrow keys name the highlighted row as the field's active
  one, so a screen reader reads each row as it is reached
- Opening the palette names the field, and typing returns to it. How many
  rows the query found is then read out as it changes
- Each row is an option in a list box, inside a group named by its heading,
  with its label, its `description` and its place among the rows shown
- Without a search field the palette itself holds focus, and the highlighted
  row is read out in the same way
- Disabled commands stay visible but are skipped by the keyboard

## Motion

- The highlight moves straight to the next row as the keys or the pointer
  move it
- With reduced motion requested, the list's scroll bounce is turned off

## Responsive behavior

- The palette takes the width you give it, and the list scrolls once it
  reaches its maximum height
- Colours come from the theme, so light and dark modes follow it
