# Select-all checklist

A list of the kit's checkboxes under one parent box that ticks or clears them
all. The parent shows a tick when every item is picked, a dash when only some
are, and a running count such as "3 of 5". Items can carry a note on the
right, such as an amount, and locked items stay as they are.

## When to use

- Picking several items of one list before acting on them: invoices to pay,
  files to import, people to invite
- A Select all over that list, where the part-way dash tells people that
  only some are picked
- Lists where a few items must not change, such as payments already sent

## When not to use

- A setting that takes effect the moment it is flipped: use a switch
- One choice out of several: use a radio group, a segmented switcher or a
  select
- A single yes or no, such as agreeing to terms: use one checkbox

## Usage

The checklist holds no state of its own. Keep the items in your view and
apply the changes `on_change` reports: one pair for an item's own box, or
every item that should flip when the parent is pressed.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::select_all_checklist::{ChecklistItem, SelectAllChecklist};

struct Invites {
    people: Vec<ChecklistItem>,
}

impl Invites {
    fn new() -> Self {
        Self {
            people: vec![
                ChecklistItem::new("ana", "Ana Ruiz")
                    .note("Design")
                    .checked(true),
                ChecklistItem::new("tomas", "Tomas Berg").note("Support"),
                ChecklistItem::new("nora", "Nora Finch")
                    .note("Owner")
                    .checked(true)
                    .locked(),
            ],
        }
    }
}

impl Render for Invites {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        SelectAllChecklist::new("invites", "Invite to the review", self.people.clone()).on_change(
            move |changes, _window, cx| {
                view.update(cx, |this, cx| {
                    for (id, checked) in changes {
                        for person in this.people.iter_mut().filter(|person| person.id == id) {
                            person.checked = checked;
                        }
                    }
                    cx.notify();
                })
            },
        )
    }
}
```

## API reference

### SelectAllChecklist

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, impl Into<SharedString>, Vec<ChecklistItem>)` | none | An id, the label of the parent box, and the items in order. |
| `on_change` | `Fn(Vec<(SharedString, bool)>, &mut Window, &mut App)` | none | Called with each item id and its new state, after a press on an item or on the parent. |
| `ChecklistItem::new` | `(id, label)` | unticked | One item, with the label shown beside its box. |
| `ChecklistItem::note` | `impl Into<SharedString>` | none | A quiet note at the end of the row, such as an amount. |
| `ChecklistItem::checked` | `bool` | `false` | Whether the item is ticked. |
| `ChecklistItem::locked` | none | unlocked | Turns the item's box off, adds a lock mark and a "Locked" tooltip; the parent leaves it alone. |

The checklist implements `Styled`; it fills its container up to 480px.

Two helpers work on the items without drawing anything:

- `parent_state(&items)` returns `ParentState::None`, `Some` or `All`
- `toggle_all(&items)` returns what pressing the parent would change: every
  unlocked item set to ticked, or to clear when all are ticked already

```rust
use isonomic_ui_extra::select_all_checklist::{
    ChecklistItem, ParentState, parent_state, toggle_all,
};

fn pay_button_label(items: &[ChecklistItem]) -> String {
    match parent_state(items) {
        ParentState::None => "Pick invoices to pay".into(),
        ParentState::Some => format!("{} more could be picked", toggle_all(items).len()),
        ParentState::All => "Pay every invoice".into(),
    }
}
```

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves from one item's checkbox to the next; each is its own stop |
| `Space` | Ticks or clears the focused item |

## Accessibility

- Each item is the kit's checkbox with its label, so it is read as a
  checkbox and its state
- The parent is exposed as a checkbox named with its label and the count,
  such as "Invite to the review, 2 of 3 ticked"
- Locked items are disabled and explain themselves in a tooltip
- Put the question the list answers in the parent's label, so it is heard
  with the count

## Motion

- Rows and the parent tint briefly when pressed
- Ticks change at once; nothing else moves

## Responsive behavior

- Fills its container up to 480px; items sit indented under the parent
- Notes stay at the end of each row, whatever the width
- Colours follow the active theme, light or dark

## Related

- Checkbox: a single box with a label
- Switch: a setting that takes effect as soon as it flips
- Select: one option out of a list
- Segmented switcher: two to six named options side by side
