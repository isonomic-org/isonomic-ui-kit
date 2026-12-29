# Assignment board

Work laid out in one column per assignee, assistants and people side by
side. Each column shows who owns it, whether they are free, and how many
points of work they hold against what they can take. Cards are dragged from
one column to another to hand work over, and a column that would go past
its limit warns while a card hovers over it.

## Overview

The board is a stateless element: you give it the columns and the items,
and it reports every hand-over, selection and open through callbacks. It
never moves a card on its own, so your state stays the single source of
truth. Three kinds of column exist: an unassigned pile, an assistant and a
person.

## When to use

- A team of assistants and people shares a queue, and someone needs to see
  at a glance who is free and who is full.
- Rebalancing work: moving a waiting item to a column with room to spare.
- Spotting overload before it happens, with a points limit per column.
- Mixed teams, where some of the work is better done by a person and some
  by an automated helper.

## When not to use

- Following what each worker is doing moment by moment: a timeline shows
  progress over time better.
- Approving or rejecting one result at a time: use a list of approval rows.
- Tracking a single person's to-do list, where columns add nothing.

## Usage

Keep the items in your view, render the board from them, and update the
item's `lane` when the board reports a hand-over.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::assignment_board::{
    AssigneeKind, AssigneeLane, AssignmentBoard, Availability, WorkItem, WorkPriority,
};

struct SupportQueue {
    items: Vec<WorkItem>,
    selected: Option<SharedString>,
}

fn columns() -> Vec<AssigneeLane> {
    vec![
        AssigneeLane::new("inbox", "Waiting", AssigneeKind::Unassigned),
        AssigneeLane::new("triage", "Triage helper", AssigneeKind::Agent)
            .capacity(6)
            .availability(Availability::Busy("Sorting new tickets".into())),
        AssigneeLane::new("lena", "Lena Novak", AssigneeKind::Person)
            .capacity(4)
            .availability(Availability::Free),
    ]
}

impl SupportQueue {
    fn new() -> Self {
        Self {
            items: vec![
                WorkItem::new("t1", "Refund a double charge", "inbox").points(2),
                WorkItem::new("t2", "Reset a locked account", "triage")
                    .priority(WorkPriority::Urgent)
                    .tag("Access"),
                WorkItem::new("t3", "Answer the export question", "lena").points(3),
            ],
            selected: None,
        }
    }
}

impl Render for SupportQueue {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let moved = cx.entity();
        let picked = cx.entity();
        AssignmentBoard::new("support", columns(), self.items.clone())
            .selected(self.selected.clone())
            .on_select(move |id, _window, cx| {
                picked.update(cx, |this, cx| {
                    this.selected = Some(id.clone());
                    cx.notify();
                })
            })
            .on_assign(move |id, lane, _window, cx| {
                moved.update(cx, |this, cx| {
                    if let Some(item) = this.items.iter_mut().find(|item| &item.id == id) {
                        item.lane = lane.clone();
                    }
                    cx.notify();
                })
            })
    }
}
```

## Examples

### Refusing a hand-over that overloads a column

The board already tints a full column red while a card hovers over it. To
go further and refuse the drop, check `would_overload` in `on_assign`
before you move the item.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::assignment_board::{
    AssigneeLane, AssignmentBoard, WorkItem, would_overload,
};

struct GuardedBoard {
    lanes: Vec<AssigneeLane>,
    items: Vec<WorkItem>,
}

impl Render for GuardedBoard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        AssignmentBoard::new("guarded", self.lanes.clone(), self.items.clone()).on_assign(
            move |id, lane, _window, cx| {
                view.update(cx, |this, cx| {
                    if would_overload(&this.lanes, &this.items, id, lane) {
                        return;
                    }
                    if let Some(item) = this.items.iter_mut().find(|item| &item.id == id) {
                        item.lane = lane.clone();
                    }
                    cx.notify();
                })
            },
        )
    }
}
```

### Opening a card

`on_open` runs on a double click or when Enter is pressed on the selected
card. Use it to show the item's details.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::assignment_board::{AssigneeLane, AssignmentBoard, WorkItem};

fn with_details(lanes: Vec<AssigneeLane>, items: Vec<WorkItem>) -> impl IntoElement {
    AssignmentBoard::new("details", lanes, items).on_open(|id, _window, _cx| {
        println!("show the detail sheet for {id}");
    })
}
```

### Blocked and tagged work

A card can carry a short tag and a note on what it waits for; urgent and
low-priority cards are marked, and urgent ones sort to the top of their
column.

```rust
use isonomic_ui_extra::assignment_board::{WorkItem, WorkPriority};

fn waiting_items() -> Vec<WorkItem> {
    vec![
        WorkItem::new("r1", "Publish the pricing update", "inbox")
            .points(3)
            .tag("Web")
            .blocked_by("legal sign-off"),
        WorkItem::new("r2", "Rotate the staging keys", "inbox").priority(WorkPriority::Urgent),
        WorkItem::new("r3", "Tidy old drafts", "inbox").priority(WorkPriority::Low),
    ]
}
```

## API reference

### AssignmentBoard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `AssignmentBoard::new` | `(impl Into<ElementId>, Vec<AssigneeLane>, Vec<WorkItem>)` | none | Creates the board from its columns, in order, and the items they hold. |
| `selected` | `Option<SharedString>` | `None` | The id of the selected card, drawn with a ring. |
| `on_assign` | `Fn(&SharedString, &SharedString, &mut Window, &mut App)` | none | Called with an item id and the column it was dropped on or moved to. |
| `on_select` | `Fn(&SharedString, &mut Window, &mut App)` | none | Called when a card is clicked or reached with the arrow keys. |
| `on_open` | `Fn(&SharedString, &mut Window, &mut App)` | none | Called on a double click or Enter. |
| `Styled` methods | `StyleRefinement` | none | Width, margins and other layout on the board's frame. |

### AssigneeLane

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `AssigneeLane::new` | `(id, name, AssigneeKind)` | none | A column with no limit. |
| `capacity` | `u32` | none | The points of work the column can hold; adds a load meter. Points show on cards and rows only once some column has a capacity. |
| `availability` | `Availability` | `Free` | `Free`, `Busy(note)` or `Away(note)`, shown under the name. |
| `rate` | `f64` | none | What a minute of the column's work costs, in dollars. Once any column has a rate, the board shows what the queued work will cost, as "$1.72 in queues". |

### WorkItem

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `WorkItem::new` | `(id, title, lane)` | none | A one-point item of normal priority in the given column. |
| `points` | `u32` | `1` | How much work the item is. |
| `minutes` | `u32` | none | About how long the item takes, for costing it against a column's rate; writes "~N min" on the card unless `estimate` says otherwise. |
| `priority` | `WorkPriority` | `Normal` | `Low`, `Normal` or `Urgent`. |
| `tag` | `impl Into<SharedString>` | none | A short label such as the area of work. |
| `blocked_by` | `impl Into<SharedString>` | none | What the item is waiting on. |
| `app` | `isonomic_ui::assets::IconName` | none | Adds the mark of an app the item touches, shown small on its card. |

### Helpers

- `lane_load(items, lane)`: the points a column holds.
- `would_overload(lanes, items, item, lane)`: whether a hand-over would push
  a column past its capacity.
- `lane_cards(items, lane)`: a column's cards in display order, most urgent
  first.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves focus onto the board; the first arrow press selects the first card. |
| `Up` / `Down` | Selects the card above or below in the same column. |
| `Left` / `Right` | Selects a card in the nearest column that has any. |
| `Alt` + `Left` / `Right` | Hands the selected card to the neighbouring column. |
| `Enter` | Opens the selected card. |

## Accessibility

- The board is a labelled group that says how many columns it has.
- Each column is a group named after its owner, with their availability and
  card count.
- Each card is a list item whose name includes its points, its priority and
  what it waits on.
- Dragging is never required: Alt with an arrow key hands work over from the
  keyboard.

## Motion

- The dragged card follows the pointer as a raised copy with a shadow.
- The column under it lights up in the accent colour, or in the danger
  colour when the drop would overload it.
- Cards move only when your state changes, so there is no glide between
  columns.

## Responsive behavior

- The board fills its container's width; columns are 220 px wide and the
  row scrolls sideways when they do not fit.
- Long titles and notes are cut with an ellipsis.
- Colours come from the active theme, so light and dark modes follow the
  rest of the application.

## Notes

- Points are unitless: use them for minutes, hours or effort, as long as a
  column's capacity uses the same unit.
- A board where no column has a capacity hides points altogether: cards,
  rows and the header show no point counts.
- Load is counted from the items you pass, so the meter is always in step
  with your state.

## Related

- [`AssignmentBoard` source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/assignment_board.rs)
- `Timeline`: work laid out along time instead of by owner.
- `List`: a single column of rows with selection.

## Guides

- Build the lanes from your team roster and the items from your task store,
  then re-render the board whenever either changes.
- To suggest an owner automatically, pick the column with the lowest
  `lane_load` that `would_overload` accepts, and move the item yourself.
