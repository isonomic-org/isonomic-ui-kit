# Empty state panel

The stand-in for content that is not there, telling the reader why:
nothing added yet, nothing matching, a failed load, or no access. Each
reason gets its own mark on a soft tile, a title, a line of explanation and
up to two buttons for what to do next, inside a dashed outline or without
one.

## When to use

- A list, board or table that is still empty: say what will appear here
  and offer the step that adds the first item
- A search or filter that left nothing: offer to clear it
- A load that failed, or content the reader may not open: say so plainly
  and offer a retry or a way to ask for access

## When not to use

- While data is still on its way: show a [`LoadingPlaceholder`] first, and
  the empty state only if nothing arrives
- A setup made of several steps: use a [`GroupedSetupChecklist`]

[`LoadingPlaceholder`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/loading_placeholder.rs
[`GroupedSetupChecklist`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/grouped_setup_checklist.rs

## Usage

Show the panel in place of the list while the list is empty, with the step
that fills it.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::empty_state_panel::{EmptyReason, EmptyStatePanel};

struct Reminder {
    when: SharedString,
}

fn reminders(items: &[Reminder]) -> AnyElement {
    if items.is_empty() {
        return EmptyStatePanel::new(
            "no-reminders",
            EmptyReason::Fresh,
            "No reminders set",
            "Ask for a nudge on any task and it will wait here until it is due.",
        )
        .primary("Add a reminder", |_window, _cx| println!("open the reminder form"))
        .into_any_element();
    }
    div()
        .children(items.iter().map(|item| item.when.clone()))
        .into_any_element()
}
```

## Examples

### Without the outline, inside a panel

`bare(true)` drops the dashed outline so the panel can sit inside a card or
pane that already has an edge.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::empty_state_panel::{EmptyReason, EmptyStatePanel};

fn nothing_selected() -> impl IntoElement {
    div().h(px(240.)).child(
        EmptyStatePanel::new(
            "no-selection",
            EmptyReason::Fresh,
            "No order selected",
            "Choose an order on the left to see its lines and payments.",
        )
        .bare(true),
    )
}
```

## API reference

### EmptyStatePanel

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `EmptyStatePanel::new` | `(id, EmptyReason, title, body)` | none | A panel with its reason, a title naming what is empty and a line on what comes next. |
| `EmptyStatePanel::of` | `(id, EmptyReason)` | none | The same, with plain words for the reason filled in. |
| `primary` | `(label, Fn(&mut Window, &mut App))` | none | The main action, such as the first step or a retry. |
| `secondary` | `(label, Fn(&mut Window, &mut App))` | none | A quieter second action beside it. |
| `detail` | `impl Into<SharedString>` | none | A line in mono under the body, such as an error code or a request reference. |
| `busy` | `bool` | `false` | Shows the main action as running: it spins and cannot be pressed again. |
| `icon` | `impl IconNamed` | the reason's own | Another icon, from the catalog (`isonomic_ui::assets::IconName`) or the component set. The reason still sets its tint. |
| `bare` | `bool` | `false` | Leaves out the dashed outline. |
| `compact` | `bool` | `false` | A one-line row for an empty list inside a panel. |
| `Styled` methods | `w`, `h`, `mt_4`, ... | none | Size and place the panel. |

`EmptyReason` is `Fresh`, `NoMatches`, `Failed` or `Locked`; each picks its
own icon and tint (`icon` replaces the icon), and `default_words` returns the stock title and line.

## Accessibility

- The panel is plain text and the buttons you give it; only the icon is
  decoration
- A `Failed` panel is announced as an alert; the others form a group read
  as title, body, then detail
- The buttons keep their own focus rings; the panel itself takes no focus

## Responsive behavior

- Centered and as wide as its parent, with the text held to a readable
  measure
- A long title, or a word with no break in it, wraps onto the next line
- Light and dark follow the active theme

## Related

- [`Button`]: the actions inside the panel
- [`GroupedSetupChecklist`]: first-run tasks in groups, ticked off as done
- [`NoticeStack`]: short messages stacked at the edge of the window
- [`LoadingPlaceholder`]: what to show while content is still loading

[`Button`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/button
[`NoticeStack`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/notice_stack.rs

## Overview

Empty, no-results, error and no-access states, each with its own icon,
message and actions, at full size or as a compact row.

## Usage with your data

Pick the reason from what your data says, and let a failure carry its
retry and a reference to quote to support.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::empty_state_panel::{EmptyReason, EmptyStatePanel};

enum History {
    Loaded(usize),
    Error(SharedString),
}

fn history_empty(history: &History, retrying: bool) -> Option<EmptyStatePanel> {
    match history {
        History::Loaded(0) => Some(
            EmptyStatePanel::new(
                "history-none",
                EmptyReason::Fresh,
                "No conversations yet",
                "Start a chat and it will be kept here.",
            )
            .primary("New chat", |_window, _cx| println!("start a chat")),
        ),
        History::Loaded(_) => None,
        History::Error(code) => Some(
            EmptyStatePanel::of("history-error", EmptyReason::Failed)
                .detail(code.clone())
                .busy(retrying)
                .primary("Try again", |_window, _cx| println!("reload the history")),
        ),
    }
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` / `of` | title and body / stock words | none | One line saying what is empty or what failed, and what to do next. |
| reason | `EmptyReason` | none | Picks the icon and tint; `Failed` tints it red and is announced as an alert. |
| `primary` / `secondary` | `(label, Fn(&mut Window, &mut App))` | none | A main button and a quieter one. |
| `busy` | `bool` | `false` | Shows a retry in progress. |
| `compact` | `bool` | `false` | Lays the panel out as one row, for a list that sits inside a pane. |
