# Filter menu

A card of filter groups for narrowing a list, table or board. What is
picked sits on top as chips you can remove one by one or all at once, each
group folds open to its options as checkboxes, and the whole list works
from the keyboard.

## When to use

- Narrowing a list, table or board by a handful of groups of options, such
  as status, owner or region
- A side panel or popover where several filters get combined and every
  active one should stay in view

## When not to use

- One choice out of a short list: use a select or a
  [`SegmentedSwitcher`]
- Free text or number ranges: this menu only offers options you list in
  advance

[`SegmentedSwitcher`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/segmented_switcher.rs

## Usage

Describe the groups and their options, then keep the selection in your
view: `value` shows it and `on_change` hands you the new one.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::filter_menu::{FilterGroup, FilterMenu, FilterSelection};

struct TicketFilters {
    picked: FilterSelection,
}

impl Render for TicketFilters {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        FilterMenu::new("ticket-filters")
            .group(
                FilterGroup::new("priority", "Priority")
                    .option("urgent", "Urgent")
                    .option("normal", "Normal")
                    .option("low", "Low"),
            )
            .group(
                FilterGroup::new("age", "Age")
                    .chip_prefix("Age: ")
                    .option("day", "Today")
                    .option("week", "This week")
                    .option("older", "Older"),
            )
            .value(self.picked.clone())
            .on_change(move |picked, _window, cx| {
                let picked = picked.clone();
                view.update(cx, |this, cx| {
                    this.picked = picked;
                    cx.notify();
                })
            })
    }
}
```

## API reference

### FilterMenu

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `FilterMenu::new` | `impl Into<ElementId>` | none | A menu with no groups. |
| `group` | `FilterGroup` | none | Adds the next group. |
| `value` | `FilterSelection` | none | The picked options when you hold them yourself; pair it with `on_change`. |
| `default_value` | `FilterSelection` | empty | The starting selection when the menu holds it. |
| `on_change` | `Fn(&FilterSelection, &mut Window, &mut App)` | none | Runs after every change with the new selection. |
| `default_open` | `IntoIterator<Item = impl Into<SharedString>>` | the first group | The ids of the groups that start open. |
| `title` | `impl Into<SharedString>` | `"Filters"` | The heading. |
| `hints` | `bool` | `true` | Shows the keyboard hints as the card's last row. |
| `Styled` methods | `w`, `mt_2`, ... | none | Size and place the card. |

### FilterGroup and FilterSelection

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `FilterGroup::new` | `(id, label)` | none | A group with no options yet. |
| `FilterGroup::option` | `(id, label)` | none | Adds the next option. |
| `FilterGroup::chip_prefix` | `impl Into<SharedString>` | none | Put in front of the option on its chip, for options that need context: "Age: " makes "Age: Today". |
| `FilterSelection::with` | `(group id, option id)` | none | Adds a picked option. |
| `contains` / `in_group` | by ids | none | Whether an option is picked, and the picked options of one group. |
| `iter` / `len` / `is_empty` | none | none | Walk the picked `(group, option)` pairs, or count them. |

## Keyboard interactions

The Tab order starts with Clear all when enabled, then each chip's
remove button. The options form one Tab stop. Shift+Tab follows the
reverse order. Returning to the options restores the active row.

| Key | Action |
| --- | --- |
| Up or Down | Move one row among headers and visible options, stopping at either end |
| `Enter` or `Space` | Toggle the active checkbox or expand or collapse the active group |
| Right | Expand the active header |
| Left | Collapse the group and move to its header |
| `Home` or `End` | Move to the first or last visible row |

## Accessibility

- Each group header is a button that announces its name, option count,
  expansion state and the number of filters selected when any are active.
- Options are checkboxes named for their group and option, such as
  “Priority: Urgent”. Collapsed groups hide their checkboxes.
- Each chip has a named remove button, such as “Remove filter Urgent”.
  Clear all stays visible and is disabled when the last chip disappears.

## Motion

- Expanding or collapsing a group animates the height of the options
  panel and rotates the chevron. Closing options stop accepting input
  as soon as the group collapses.

## Responsive behavior

- The menu fills its container up to 432 px, including the tray.
- Chips follow group and option order and wrap onto new lines. Long
  labels truncate and show the full name on hover. The selection's
  `iter` method still returns filters in the order they were picked.
- Each options panel scrolls vertically when its content exceeds 340 px.
  Arrow navigation scrolls the active option into view.
- Light and dark colors follow the active theme.
