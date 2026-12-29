# Memory manager panel

Everything an assistant has kept about a person or a workspace, in one card
to look after. Search narrows the list as you type, scope tabs filter it,
and every item can be edited in place, paused or forgotten, with Undo in the
footer for a few seconds afterwards.

## When to use

- Assistants and agents that carry facts from one conversation to the next:
  the place to see what was kept, fix it and remove it
- Inside settings, or in a pane beside the conversation, so a mistaken
  memory gets fixed the moment an answer reveals it
- Products that need to let people stop one memory from being used without
  throwing it away

## When not to use

- What the model holds in this one conversation: use [`ContextUsageGrid`]
  or [`ContextTreemap`]
- Hundreds of records that need sorting and bulk actions: a `DataTable`
  serves better
- Account preferences unrelated to anything learned: an ordinary list of
  settings is simpler

[`ContextUsageGrid`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/context_usage_grid.rs
[`ContextTreemap`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/context_treemap.rs

## Usage

The panel is an entity. Create it with the items, subscribe to its
`MemoryEvent`s, apply each change to your own list and hand the list back
with `set_items`: the panel always shows what you pass it.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::memory_manager_panel::{MemoryEvent, MemoryItem, MemoryManagerPanel};

struct AssistantMemory {
    panel: Entity<MemoryManagerPanel>,
    kept: Vec<MemoryItem>,
    _events: Subscription,
}

impl AssistantMemory {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let kept = vec![
            MemoryItem::new("tz", "Works from Nairobi, three hours ahead of UTC.", "Intro chat")
                .updated("last week"),
            MemoryItem::new("tone", "Wants replies short and without emoji.", "Feedback")
                .updated("2 days ago"),
        ];
        let panel = cx.new(|cx| MemoryManagerPanel::new(kept.clone(), window, cx));
        let _events = cx.subscribe(&panel, |this: &mut Self, panel, event, cx| {
            match event {
                MemoryEvent::Edited { id, text } => {
                    if let Some(item) = this.kept.iter_mut().find(|item| &item.id == id) {
                        item.text = text.clone();
                    }
                }
                MemoryEvent::Paused { id, paused } => {
                    if let Some(item) = this.kept.iter_mut().find(|item| &item.id == id) {
                        item.paused = *paused;
                    }
                }
                MemoryEvent::Removed(id) => this.kept.retain(|item| &item.id != id),
                _ => {}
            }
            let kept = this.kept.clone();
            panel.update(cx, |panel, cx| panel.set_items(kept, cx));
        });
        Self {
            panel,
            kept,
            _events,
        }
    }
}

impl Render for AssistantMemory {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w_full().child(self.panel.clone())
    }
}
```

## Examples

### Wired to your backend

Keep what was removed until Undo can no longer bring it back, then delete it
on the server. `UNDO_WINDOW` is how long the panel offers Undo.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::memory_manager_panel::{
    MemoryEvent, MemoryItem, MemoryManagerPanel, UNDO_WINDOW,
};

struct SyncedMemory {
    panel: Entity<MemoryManagerPanel>,
    kept: Vec<MemoryItem>,
    /// The last removed item and where it was, until Undo expires.
    pending: Option<(usize, MemoryItem)>,
    _events: Subscription,
}

fn delete_on_server(_id: &SharedString) {}

impl SyncedMemory {
    fn on_event(&mut self, event: &MemoryEvent, cx: &mut Context<Self>) {
        match event {
            MemoryEvent::Removed(id) => {
                if let Some(at) = self.kept.iter().position(|item| &item.id == id) {
                    self.pending = Some((at, self.kept.remove(at)));
                    let id = id.clone();
                    cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(UNDO_WINDOW).await;
                        let _ = this.update(cx, |this, _| {
                            if this.pending.as_ref().is_some_and(|(_, item)| item.id == id) {
                                this.pending = None;
                                delete_on_server(&id);
                            }
                        });
                    })
                    .detach();
                }
            }
            MemoryEvent::Undo(_) => {
                if let Some((at, item)) = self.pending.take() {
                    self.kept.insert(at.min(self.kept.len()), item);
                }
            }
            _ => {}
        }
        let kept = self.kept.clone();
        self.panel.update(cx, |panel, cx| panel.set_items(kept, cx));
    }
}
```

### Scopes, pins and new items

Give items a scope and tabs appear above the list, one per scope with its
count, and the rows sit under a heading for each scope. Editing then offers to move an item to another scope, and a chosen
scope can be forgotten as a whole after a confirm step.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::memory_manager_panel::{MemoryEvent, MemoryItem};

fn scoped_items() -> Vec<MemoryItem> {
    vec![
        MemoryItem::new("brand", "Headlines use sentence case.", "Style guide")
            .scope("Workspace")
            .pinned(true),
        MemoryItem::new("owner", "Dara signs off on pricing pages.", "Launch thread")
            .scope("Team"),
        MemoryItem::new("draft", "The spring campaign is still a draft.", "Today's chat")
            .scope("Project")
            .fresh(true),
    ]
}

fn apply_scope_events(items: &mut Vec<MemoryItem>, event: &MemoryEvent) {
    match event {
        MemoryEvent::Rescoped { id, scope } => {
            if let Some(item) = items.iter_mut().find(|item| &item.id == id) {
                item.scope = scope.clone();
            }
        }
        MemoryEvent::ForgotScope { ids, .. } => items.retain(|item| !ids.contains(&item.id)),
        _ => {}
    }
}
```

## API reference

### MemoryManagerPanel

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `MemoryManagerPanel::new` | `(Vec<MemoryItem>, &mut Window, &mut Context<Self>)` | none | A panel showing these items. |
| `set_items` | `(Vec<MemoryItem>, &mut Context<Self>)` | none | Shows a new list; rows that left fold away, new rows grow in. |
| `set_scope` | `(Option<SharedString>, &mut Context<Self>)` | `None` | Filters to one scope, or `None` for every item. |
| `set_in_use` | `(bool, &mut Context<Self>)` | `true` | Whether the assistant uses its memory at all; the switch in the header shows it and the list dims when it is off. |
| events | `MemoryEvent` | none | Subscribe with `cx.subscribe` to hear every change. |

### MemoryItem

| Field / method | Type | Default | Description |
| --- | --- | --- | --- |
| `MemoryItem::new` | `(id, text, source)` | none | An item in use; the source is shown as given, such as a conversation's name. |
| `updated` | `impl Into<SharedString>` | empty | When it last changed, written the way you want it shown. |
| `paused` | `bool` | `false` | Kept but not used; the text dims and a Paused tag shows. |
| `scope` | `impl Into<SharedString>` | empty | Who or what it applies to; any scope turns on the tabs. |
| `pinned` | `bool` | `false` | Shows a pin under its text. |
| `fresh` | `bool` | `false` | Added in this session; shows a New tag. |

### MemoryEvent

| Variant | Fields | When |
| --- | --- | --- |
| `Edited` | `id`, `text` | An edit was saved. |
| `Paused` | `id`, `paused` | An item was paused or put back in use. |
| `Removed` | id | An item was forgotten; Undo is offered for `UNDO_WINDOW`. |
| `Undo` | id | The last removal was taken back. |
| `Added` | `text`, `scope` | Something was written in the New memory row; the scope is the one being shown, if any. |
| `Used` | `bool` | The memory was switched on or off as a whole. |
| `Rescoped` | `id`, `scope` | An item was moved to another scope while editing. |
| `ForgotScope` | `scope`, `ids` | A whole scope was forgotten after the confirm step. |

### Helpers

- `scopes_of(&items)`: the scopes in first-seen order with their counts
- `matches_search(&item, query)`: the panel's own search rule, by text or
  source, ignoring case
- `memory_words(&item)`: the name a row is announced with
- `count_words(n)`: "memory" or "memories"
- `edit_key(key, secondary)` and `edit_key_with_shift(key, shift,
  secondary)`: what a key does while editing

[`MemoryManagerPanel`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/memory_manager_panel.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | The Use memory switch, the scope tabs, Search, then each item's Edit, Pause and Forget, New memory, and Undo when it shows |
| Left or Right | Moves between scope tabs; `Home` and `End` go to the first and last |
| `Down` | From the scope tabs, moves to the first item's Edit |
| `Enter` | Saves an edit; with Shift it starts a new line |
| `Escape` | Cancels the edit; leaving the edit box cancels it too. Closes the field for a new memory. On the scope tabs it goes back to All; otherwise it lets go of focus |

An item scrolled out of sight scrolls into view when one of its actions
takes keyboard focus.

## Accessibility

- Each row is a list item announced by its text, scope and state, such as
  "Year end is December, for Workspace, paused"
- Every action is named after its item, such as "Forget: Headlines use
  sentence case."; the actions show on hover and whenever one of them has
  focus, and are always in the tab order
- Pause and its counterpart read "Pause" or "Use again" to match what they
  will do
- Undo is named after the item it brings back
- The edit box is labelled "Edit memory", with the save and cancel keys
  written under it

## Motion

- Rows rise in one after another on the first paint
- Forgetting folds a row away and slides it toward the start edge; Undo
  grows it back at its old place
- The count in the header rolls to its new value

## Responsive behavior

- Fills its container up to 512 px wide
- The scope tabs and the search box share a row and wrap onto two lines when
  there is no room
- The list scrolls past 400 px tall
- Light and dark follow the active theme

## Implementation notes

- Write `source` and `updated` the way they should read; the panel shows
  them as given
- `Removed` arrives at once; if your store cannot restore an item, keep it
  until `UNDO_WINDOW` has passed before deleting it
- Paused items stay in the list and in the count; leave them out yourself
  when sending memories to the model
- The panel never changes its own list: apply each event and call
  `set_items`, or the change will not show

## Related

- [`ContextUsageGrid`]: what fills the model's context right now
- [`PromptComposer`]: the box people type their requests into
- [`IntegrationSettingsCard`]: a settings card for one connected service
- [`FilterMenu`]: grouped filters with removable chips

[`PromptComposer`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/prompt_composer.rs
[`IntegrationSettingsCard`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/integration_settings_card.rs
[`FilterMenu`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/filter_menu.rs

## Guides

- [`ContextTreemap`]: how much of the context each part takes, next to the
  memories that are fed into it

## Overview

What the agent knows about the person and the project, with search, scope
filters, in-place editing and forgetting, in one panel.

## Usage with your data

Build the items from your store, scoped the way your product thinks of them,
and send edits and deletions to it as the events arrive.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::memory_manager_panel::{MemoryEvent, MemoryItem, MemoryManagerPanel};

struct StoredMemory {
    id: u64,
    text: String,
    learned_in: String,
    scope: String,
    learned_this_session: bool,
}

fn to_items(stored: &[StoredMemory]) -> Vec<MemoryItem> {
    stored
        .iter()
        .map(|memory| {
            MemoryItem::new(memory.id.to_string(), memory.text.clone(), memory.learned_in.clone())
                .scope(memory.scope.clone())
                .fresh(memory.learned_this_session)
        })
        .collect()
}

fn update_text(_id: &str, _text: &str) {}

fn watch(panel: &Entity<MemoryManagerPanel>, cx: &mut App) -> Subscription {
    cx.subscribe(panel, |_panel, event: &MemoryEvent, _cx| {
        if let MemoryEvent::Edited { id, text } = event {
            update_text(id, text);
        }
    })
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `MemoryManagerPanel::new` / `set_items` | `Vec<MemoryItem>` | none | The items in display order; mark ones learned this session with `fresh`. |
| `MemoryEvent::Edited` | `{ id, text }` | none | An edit saved with `Enter`; `Escape` cancels it. |
| `MemoryEvent::Removed` | `SharedString` | none | The row goes at once and Undo shows in the footer. |
| `MemoryEvent::Undo` | `SharedString` | none | The item was restored within the undo window. |
| `UNDO_WINDOW` | `Duration` | 5 s | How long Undo stays in the footer. |
| `MemoryItem::scope` | `impl Into<SharedString>` | empty | A scope such as a person, a project or a session; tabs filter by it. |
| `MemoryItem::pinned` | `bool` | `false` | Marks an item that should stay. |
