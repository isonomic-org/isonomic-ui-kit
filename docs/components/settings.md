# Settings

A full settings screen: a searchable sidebar of pages on the left, and the
chosen page's groups of settings on the right. Typing in the search box
filters by title, description and extra keywords, so people find a setting
without knowing which page holds it.

## Import

```rust
use isonomic_ui::component::setting::{
    SettingField, SettingGroup, SettingItem, SettingPage, Settings,
};
```

## Usage

### Building blocks

- [`Settings`]: the whole screen, holding the pages and the search
- [`SettingPage`]: one entry in the sidebar, with groups of settings
- [`SettingGroup`]: a titled block of settings drawn as a [`GroupBox`]
- [`SettingItem`]: one row with a title, an optional description and a field
- [`SettingField`]: the control itself: switch, checkbox, input, dropdown,
  number input or your own element

They nest like this:

```text
Settings
  SettingPage
    SettingGroup
      SettingItem
        title, description, SettingField
```

### A first settings screen

Each field takes two closures: one reads the current value from the app,
the other stores a new one.

```rust
use isonomic_ui::component::setting::{
    SettingField, SettingGroup, SettingItem, SettingPage, Settings,
};
use isonomic_ui::*;

fn preferences() -> impl IntoElement {
    let sync = SettingItem::new(
        "Sync over mobile data",
        SettingField::switch(|_| false, |on, _| println!("sync on mobile: {on}")),
    );
    Settings::new("preferences")
        .page(SettingPage::new("Network").group(SettingGroup::new().title("Syncing").item(sync)))
}
```

### Several pages

The first page is shown until people pick another. `default_selected_index`
opens on a different one.

```rust
use isonomic_ui::component::setting::{
    SelectIndex, SettingGroup, SettingItem, SettingPage, Settings,
};
use isonomic_ui::*;

fn workspace(general: Vec<SettingItem>, billing: Vec<SettingItem>) -> impl IntoElement {
    Settings::new("workspace")
        .pages([
            SettingPage::new("General").group(SettingGroup::new().items(general)),
            SettingPage::new("Billing").group(SettingGroup::new().items(billing)),
        ])
        .default_selected_index(SelectIndex {
            page_ix: 1,
            group_ix: None,
        })
}
```

### Searching

- While a search runs, the page on display stays selected as long as it
  still holds a match; otherwise the first page with a match is shown
- A chosen group stays chosen while it matches, and falls back to its page
  when it does not
- With no matches no page is shown, and the earlier selection comes back
  once results do
- Escape clears a query that is not empty; with an empty box it goes on to
  the dialog or window around the settings

### Group look

All groups share the variant set with `with_group_variant`. One group can
choose its own, for instance `Normal` to show its rows without a card.

```rust
use isonomic_ui::component::group_box::GroupBoxVariant;
use isonomic_ui::component::setting::{SettingGroup, SettingPage, Settings};
use isonomic_ui::*;

fn outlined(pages: Vec<SettingPage>) -> Settings {
    Settings::new("outlined")
        .with_group_variant(GroupBoxVariant::Outline)
        .pages(pages)
}

fn bare_group(group: SettingGroup) -> SettingGroup {
    group.variant(GroupBoxVariant::Normal)
}
```

### Window layout

`panel(true)` lays the pages on a sheet in the page colour (white in light) inset 8 px from the window's
grey, with a 1 px border and radius 12. `column_width` keeps each page's
header and groups to a centred column; `SETTINGS_COLUMN_WIDTH` is 696 px.
`breadcrumb(true)` heads a sub-page with the pages it opens from, each one
a way back. `flat_sidebar(true)` lists only the pages, with no group rows
or arrows under them, and `search_hint` puts a hint such as a shortcut at
the end of the search field.

```rust
use isonomic_ui::component::key_hint::KeyHint;
use isonomic_ui::component::setting::{SETTINGS_COLUMN_WIDTH, SettingPage, Settings};
use isonomic_ui::*;

fn windowed(pages: Vec<SettingPage>) -> Settings {
    Settings::new("windowed")
        .panel(true)
        .column_width(SETTINGS_COLUMN_WIDTH)
        .breadcrumb(true)
        .flat_sidebar(true)
        .search_hint(|_, _| KeyHint::new(Keystroke::parse("cmd-f").unwrap()))
        .pages(pages)
}
```

A page can put its own action at the right end of its header with
`SettingPage::header_end`, before the Reset button.

[`Settings`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/setting/settings.rs
[`SettingPage`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/setting/page.rs
[`SettingGroup`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/setting/group.rs
[`SettingItem`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/setting/item.rs
[`SettingField`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/setting/fields/mod.rs
[`GroupBox`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/group_box.rs

## Setting Page

### Basic page

```rust
use isonomic_ui::component::setting::{SettingGroup, SettingPage};

fn privacy(group: SettingGroup) -> SettingPage {
    SettingPage::new("Privacy").group(group)
}
```

### Several groups

```rust
use isonomic_ui::component::setting::{SettingGroup, SettingPage};

fn editor(text: SettingGroup, cursor: SettingGroup) -> SettingPage {
    SettingPage::new("Editor").groups([text, cursor])
}
```

### Icon and description

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::setting::SettingPage;

fn alerts() -> SettingPage {
    SettingPage::new("Alerts")
        .icon(IconName::Bell)
        .description("What reaches you, and when.")
}
```

### After the title

`title_suffix` draws an element after the page title, such as a help
button.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::setting::SettingPage;
use isonomic_ui::component::{IconName, Sizable as _};

fn with_help() -> SettingPage {
    SettingPage::new("Backups").title_suffix(|_window, _cx| {
        Button::new("backup-help")
            .icon(IconName::Info)
            .ghost()
            .xsmall()
            .on_click(|_, _window, cx| cx.open_url("https://example.com/backups"))
    })
}
```

### Open in the sidebar

`default_open(true)` shows the page's groups under its entry in the sidebar
from the start.

```rust
use isonomic_ui::component::setting::SettingPage;

fn expanded() -> SettingPage {
    SettingPage::new("Accounts").default_open(true)
}
```

### Reset

Pages offer a reset button once a field with a default has changed. Turn it
off with `resettable(false)`.

```rust
use isonomic_ui::component::setting::SettingPage;

fn no_reset() -> SettingPage {
    SettingPage::new("About").resettable(false)
}
```

## Setting Group

### Basic group

```rust
use isonomic_ui::component::setting::{SettingGroup, SettingItem};

fn display(brightness: SettingItem, night: SettingItem) -> SettingGroup {
    SettingGroup::new()
        .title("Display")
        .description("Applies to every window.")
        .items([brightness, night])
}
```

### One item, or no title

```rust
use isonomic_ui::component::setting::{SettingGroup, SettingItem};

fn single(item: SettingItem) -> SettingGroup {
    SettingGroup::new().title("Language").item(item)
}

fn untitled(items: Vec<SettingItem>) -> SettingGroup {
    SettingGroup::new().items(items)
}
```

### Footer below the group

`footer` puts small muted text under the group's card, lined up with its
title. It scrolls and filters with the group but is not searched on its own,
and a group still needs one item to be shown.

```rust
use isonomic_ui::component::setting::{SettingField, SettingGroup, SettingItem};

fn storage() -> SettingGroup {
    SettingGroup::new()
        .item(SettingItem::new(
            "Cache location",
            SettingField::render(|_, _, _| "~/Library/Caches"),
        ))
        .footer(|_window, _cx| "Clearing the cache signs nobody out.")
}
```

## Setting Item

### Basic item

```rust
use isonomic_ui::component::setting::{SettingField, SettingItem};

fn reminders() -> SettingItem {
    SettingItem::new("Daily reminder", SettingField::switch(|_| true, |_, _| {}))
        .description("A nudge at nine in the morning.")
}
```

### A row of your own

`SettingItem::render` draws the whole row. `RenderOptions` carries the size
and disabled state to pass on.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::setting::SettingItem;
use isonomic_ui::component::{Disableable as _, Sizable as _, h_flex};
use isonomic_ui::*;

fn export_row() -> SettingItem {
    SettingItem::render(|options, _window, _cx| {
        h_flex()
            .w_full()
            .justify_between()
            .child("Export all data")
            .child(
                Button::new("export")
                    .label("Export")
                    .with_size(options.size())
                    .disabled(options.is_disabled()),
            )
    })
    .keywords(["download", "archive"])
}
```

### Stacked layout

Rows put the field beside the title. `layout(Axis::Vertical)` puts it
underneath, which suits wide inputs.

```rust
use isonomic_ui::component::setting::{SettingField, SettingItem};
use isonomic_ui::*;

fn home_folder() -> SettingItem {
    SettingItem::new(
        "Projects folder",
        SettingField::input(|_| "~/Projects".into(), |path, _| println!("{path}")),
    )
    .layout(Axis::Vertical)
    .description("New projects are created here.")
}
```

### Markdown description

```rust
use isonomic_ui::component::setting::{SettingField, SettingItem};
use isonomic_ui::component::text::markdown;

fn telemetry() -> SettingItem {
    SettingItem::new("Crash reports", SettingField::checkbox(|_| true, |_, _| {}))
        .description(markdown("Sent **without** file names or contents."))
}
```

### Disabled

A disabled row is dimmed and its built-in field stops responding. Its
description keeps its full strength, so use it to say why. A row
drawn with `render` is dimmed too; read `options.is_disabled()` to turn its
own controls off.

```rust
use isonomic_ui::component::setting::{SettingField, SettingItem};

fn managed() -> SettingItem {
    SettingItem::new(
        "Automatic updates",
        SettingField::switch(|_| true, |_, _| {}),
    )
    .description("Set by your organisation.")
    .disabled(true)
}
```

### Search keywords

`keywords` adds words that search matches but the screen never shows.

```rust
use isonomic_ui::component::setting::{SettingField, SettingItem};

fn passkeys() -> SettingItem {
    SettingItem::new(
        "Sign in with a passkey",
        SettingField::switch(|_| false, |_, _| {}),
    )
    .keywords(["webauthn", "fido", "biometric"])
}
```

## Setting Fields

### Switch

An on or off value. `default_value` is what reset returns to.

```rust
use isonomic_ui::component::setting::SettingField;

fn compact_mode() -> SettingField<bool> {
    SettingField::switch(|_| false, |on, _| println!("compact: {on}")).default_value(false)
}
```

### Checkbox

The same value as a switch, drawn as a checkbox.

```rust
use isonomic_ui::component::setting::SettingField;

fn spell_check() -> SettingField<bool> {
    SettingField::checkbox(|_| true, |on, _| println!("spelling: {on}")).default_value(true)
}
```

### Input

A single line of text.

```rust
use isonomic_ui::component::setting::SettingField;
use isonomic_ui::*;

fn display_name() -> SettingField<SharedString> {
    SettingField::input(|_| "Sam".into(), |name, _| println!("name: {name}")).default_value("Sam")
}
```

### Dropdown

Options are pairs of a stored value and a label. Use `scrollable_dropdown`
for long lists, so the menu scrolls.

```rust
use isonomic_ui::component::setting::SettingField;
use isonomic_ui::*;

fn week_start() -> SettingField<SharedString> {
    SettingField::dropdown(
        vec![
            ("mon".into(), "Monday".into()),
            ("sat".into(), "Saturday".into()),
            ("sun".into(), "Sunday".into()),
        ],
        |_| "mon".into(),
        |day, _| println!("week starts {day}"),
    )
}
```

### Number input

```rust
use isonomic_ui::component::setting::{NumberFieldOptions, SettingField};

fn tab_width() -> SettingField<f64> {
    let limits = NumberFieldOptions {
        min: 1.0,
        max: 16.0,
        step: 1.0,
    };
    SettingField::number_input(limits, |_| 4.0, |width, _| println!("tabs: {width}"))
        .default_value(4.0)
}
```

### Field from a closure

`SettingField::render` builds the field from a closure that returns any
element.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::setting::{SettingField, SettingItem};

fn licences() -> SettingItem {
    SettingItem::new(
        "Open-source licences",
        SettingField::render(|options, _window, _cx| {
            Button::new("licences")
                .outline()
                .label("View")
                .with_size(options.size())
                .on_click(|_, _window, _cx| println!("show licences"))
        }),
    )
}
```

### A reusable field

For a field you use in several places, implement `SettingFieldElement` on a
struct of your own and pass it to `SettingField::element`.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::setting::{RenderOptions, SettingField, SettingFieldElement};
use isonomic_ui::*;

struct LinkField {
    caption: SharedString,
    address: SharedString,
}

impl SettingFieldElement for LinkField {
    type Element = Button;

    fn render_field(&self, options: &RenderOptions, _: &mut Window, _: &mut App) -> Button {
        let address = self.address.clone();
        Button::new(self.caption.clone())
            .outline()
            .label(self.caption.clone())
            .with_size(options.size())
            .on_click(move |_, _window, cx| cx.open_url(&address))
    }
}

fn status_page() -> SettingField<SharedString> {
    SettingField::element(LinkField {
        caption: "Service status".into(),
        address: "https://example.com/status".into(),
    })
}
```

## A Larger Settings Window

A window with many pages needs more than a list: headed sections in the
sidebar, pages opened from code, pages that lead to their own sub-pages,
pages split into tabs, rows that open a dialog, and blocks that are not rows.

### Sections

`Settings::section` puts pages under one heading in the sidebar.
`SettingPage::section` does the same for a single page; pages next to each
other with the same section share a heading.

```rust
use isonomic_ui::component::setting::{SettingGroup, SettingItem, SettingPage, Settings};
use isonomic_ui::*;

fn sectioned(profile: Vec<SettingItem>, models: Vec<SettingItem>) -> impl IntoElement {
    Settings::new("app-settings")
        .section(
            "Personal",
            [SettingPage::new("Profile").group(SettingGroup::new().items(profile))],
        )
        .section(
            "Engine",
            [SettingPage::new("Models").group(SettingGroup::new().items(models))],
        )
}
```

### Opening a page from code

Hand the screen a `SettingsSelection` the app holds. Update it to open a page,
by position or by the key set with `SettingPage::key`, and observe it to
follow what people pick.

```rust
use isonomic_ui::component::setting::{
    SettingGroup, SettingItem, SettingPage, Settings, SettingsSelection,
};
use isonomic_ui::*;

fn open_billing(selection: &Entity<SettingsSelection>, cx: &mut App) {
    selection.update(cx, |selection, cx| selection.select_page_key("billing", cx));
}

fn keyed(selection: &Entity<SettingsSelection>, billing: Vec<SettingItem>) -> impl IntoElement {
    Settings::new("app-settings").selection(selection).page(
        SettingPage::new("Billing")
            .key("billing")
            .group(SettingGroup::new().items(billing)),
    )
}
```

### Sub-pages

`SettingPage::sub_page` adds a page that opens in place of its parent, with a
Back button. A `SettingItem::link` row usually opens it: a full-width row with
a chevron that runs a closure when pressed. Sub-pages can hold sub-pages of
their own. The search covers the pages in the sidebar, not sub-pages.

```rust
use isonomic_ui::component::setting::{
    SettingGroup, SettingItem, SettingPage, SettingsSelection,
};
use isonomic_ui::*;

fn workspace(selection: &Entity<SettingsSelection>, members: Vec<SettingItem>) -> SettingPage {
    let open_members = SettingItem::link("Members", {
        let selection = selection.clone();
        move |_, cx| selection.update(cx, |selection, cx| selection.open_sub_page("members", cx))
    })
    .description("Who can open this workspace");

    SettingPage::new("Workspace")
        .group(SettingGroup::new().item(open_members))
        .sub_page(
            SettingPage::new("Members")
                .key("members")
                .group(SettingGroup::new().items(members)),
        )
}
```

### Tabs

`SettingPage::tabs` splits a page into tabs shown under its title, and
`SettingGroup::tab` puts a group on one of them. A search shows the matching
groups of every tab together. `SettingsSelection::select_tab` picks a tab
from code.

```rust
use isonomic_ui::component::setting::{SettingGroup, SettingItem, SettingPage};

fn engine(models: Vec<SettingItem>, limits: Vec<SettingItem>) -> SettingPage {
    SettingPage::new("Engine").tabs(["Models", "Limits"]).groups([
        SettingGroup::new().title("Models").items(models),
        SettingGroup::new().title("Limits").tab(1).items(limits),
    ])
}
```

### Rows in a search of your own

`SettingPage::rows` lists every row of a page, so a search elsewhere in the
application can offer "Reduce motion" and not only "Appearance". Give each row
an `id`, and open the one that is picked with
`SettingsSelection::select_item_id`: it shows the row's page, on its tab,
scrolled to the row, and clears a query in the settings' own search box that
would hide it. `select_item` does the same by position. Rows of sub-pages are
not listed.

```rust
use isonomic_ui::component::command::CommandItem;
use isonomic_ui::component::setting::{SettingPage, SettingsSelection};
use isonomic_ui::*;

fn setting_commands(pages: &[SettingPage]) -> Vec<(ElementId, CommandItem)> {
    pages
        .iter()
        .flat_map(|page| page.rows())
        .filter_map(|row| {
            let command = CommandItem::new()
                .label(row.item.title()?.clone())
                .description(row.page_title.clone())
                .keywords(row.item.search_keywords().to_vec());
            Some((row.item.element_id()?.clone(), command))
        })
        .collect()
}

fn open_setting(selection: &Entity<SettingsSelection>, id: ElementId, cx: &mut App) {
    selection.update(cx, |selection, cx| selection.select_item_id(id, cx));
}
```

### Dialogs and other blocks

A row opens a dialog the same way it opens a sub-page: its closure calls
`window.open_dialog`. A field built with `SettingField::render` can hold a
button that does the same. Blocks that are not rows, such as a table, a
chart, a storage bar, choice cards, filters or an empty state, go in a
`SettingItem::render` item; give it `keywords` so the search finds it, and
`on_reset` if it holds values the page's reset should restore.

```rust
use isonomic_ui::component::WindowExt as _;
use isonomic_ui::component::setting::SettingItem;

fn delete_row() -> SettingItem {
    SettingItem::link("Delete workspace", |window, cx| {
        window.open_dialog(cx, |dialog, _, _| dialog.title("Delete workspace?"))
    })
}
```

## API Reference

- [`Settings`], [`SettingPage`], [`SettingGroup`], [`SettingItem`],
  [`SettingField`]
- `NumberFieldOptions`: `min`, `max` and `step` for a number input
- `SelectIndex`: a page index and an optional group index
- `SettingsSelection`: the page, tabs and sub-pages on display, held by the
  app through `Settings::selection`: `select_page`, `select_page_key`,
  `select_group`, `select_item`, `select_item_id`, `select_tab`,
  `open_sub_page` and `back`
- `SettingRow`: a row listed by `SettingPage::rows`, with `page_title`,
  `group_title`, `group_ix`, `item_ix` and the `item` itself
- `SettingItem` can be read back with `title`, `description_text`,
  `search_keywords` and `element_id`
- `SettingPage` also takes `key`, `section`, `tabs` and `sub_page`;
  `SettingGroup` takes `tab`; `SettingItem::link` makes a row that leads
  somewhere
- `Settings` also takes `sidebar_width` (272px by default, `SETTINGS_SIDEBAR_WIDTH`),
  `sidebar_size_range` (160px to 360px, the sidebar can be dragged),
  `sidebar_style` and `header_style`

### Sizing

`Settings` implements `Sizable`:

- `xsmall()`, `small()`, `medium()` (the default) and `large()`
- `with_size(Size)` for a size chosen at run time

## Examples

### A complete screen

Keep the values in a global of your own so every field reads and writes the
same place.

```rust
use isonomic_ui::component::setting::{
    NumberFieldOptions, SettingField, SettingGroup, SettingItem, SettingPage, Settings,
};
use isonomic_ui::component::{Sizable as _, group_box::GroupBoxVariant};
use isonomic_ui::*;

#[derive(Default)]
struct Reader {
    serif: bool,
    font_size: f64,
}

impl Global for Reader {}

fn reader_settings() -> impl IntoElement {
    let serif = SettingItem::new(
        "Serif type",
        SettingField::switch(
            |cx: &App| cx.global::<Reader>().serif,
            |on, cx: &mut App| cx.global_mut::<Reader>().serif = on,
        )
        .default_value(false),
    );
    let size = SettingItem::new(
        "Text size",
        SettingField::number_input(
            NumberFieldOptions {
                min: 10.0,
                max: 32.0,
                step: 1.0,
            },
            |cx: &App| cx.global::<Reader>().font_size,
            |value, cx: &mut App| cx.global_mut::<Reader>().font_size = value,
        )
        .default_value(16.0),
    );
    Settings::new("reader")
        .small()
        .with_group_variant(GroupBoxVariant::Outline)
        .page(
            SettingPage::new("Reading")
                .default_open(true)
                .group(SettingGroup::new().title("Type").items([serif, size])),
        )
}
```
