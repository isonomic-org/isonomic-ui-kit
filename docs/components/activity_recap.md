# Activity recap

What the agents got through while the person was away. A small stacked bar
chart shows the stretch of time, each bar split into done, failed and
waiting for review; below it, three lanes list what needs the person, what
went wrong and what is finished, with review items one click from opening.

## When to use

- The opening view for someone returning to agents that carried on without
  them, whether overnight, over lunch or across a few days off.
- A summary that puts the few items waiting on a decision first and lets
  the person open them straight from the card.
- Proving the agents got plenty done, while sparing the reader every step.

## When not to use

- A live view of what the agents are doing right now: use the agent fleet
  or the agent timeline lanes.
- A full record of changes, each with its own undo: use the change ledger.
- Only the decisions, without the rest of the period: use the quick
  decision list.

## Usage

Group what happened into `RecapBucket`s, one per stretch of time in order,
and list the items themselves as `RecapItem`s in whichever lane they belong
to. Hand both to [`ActivityRecap`] with a title.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::activity_recap::{ActivityRecap, RecapBucket, RecapItem, RecapLane};

fn overnight() -> impl IntoElement {
    let hours = vec![
        RecapBucket::new("10 pm", 4, 0, 0),
        RecapBucket::new("12 am", 11, 1, 0),
        RecapBucket::new("2 am", 6, 0, 1),
        RecapBucket::new("4 am", 9, 2, 1),
        RecapBucket::new("6 am", 3, 0, 0),
    ];
    let items = vec![
        RecapItem::new(
            "refund",
            RecapLane::Review,
            "Refund 240 to a duplicate order",
            "Billing, 4:12 am",
        ),
        RecapItem::new(
            "copy",
            RecapLane::Review,
            "Approve the new pricing page text",
            "Writer, 2:05 am",
        ),
        RecapItem::new(
            "sync",
            RecapLane::Failed,
            "Sync stock levels: the store timed out",
            "Stock, 4:40 am",
        ),
        RecapItem::new(
            "tickets",
            RecapLane::Done,
            "Closed 31 support tickets",
            "Support, all night",
        ),
    ];
    ActivityRecap::new("overnight", "While you were away", hours, items)
}
```

## Examples

### Opening a review item

Items in the review lane carry an Open button. `on_open` gets the item's id,
so you can take the person to the place where it is decided.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::activity_recap::{ActivityRecap, RecapBucket, RecapItem, RecapLane};

fn with_open(buckets: Vec<RecapBucket>) -> impl IntoElement {
    let items = vec![RecapItem::new(
        "invoice-88",
        RecapLane::Review,
        "Send invoice 88 to the new address?",
        "Accounts, 7:30 am",
    )];
    ActivityRecap::new("weekend", "Over the weekend", buckets, items)
        .on_open(|id, _window, _cx| println!("open the decision for {id}"))
}
```

### Picking out a stretch of time

Pointing at a bar reports its index through `on_pick`, and `None` when the
pointer leaves the chart. Keep it in your view and pass it back to `picked`
to highlight that bar and write its counts under the chart.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::activity_recap::{ActivityRecap, RecapBucket, RecapItem};

struct Recap {
    buckets: Vec<RecapBucket>,
    items: Vec<RecapItem>,
    picked: Option<usize>,
}

impl Render for Recap {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let recap = cx.entity();
        ActivityRecap::new("day", "Today", self.buckets.clone(), self.items.clone())
            .picked(self.picked)
            .on_pick(move |bar, _, cx| {
                recap.update(cx, |this, cx| {
                    this.picked = bar;
                    cx.notify();
                })
            })
    }
}
```

## API reference

### ActivityRecap

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ActivityRecap::new` | `(id, title, Vec<RecapBucket>, Vec<RecapItem>)` | required | The heading, the bars from left to right and every item, in any order. |
| `picked` | `Option<usize>` | `None` | The bar to highlight; its counts are written under the chart. |
| `on_pick` | `Fn(Option<usize>, &mut Window, &mut App)` | none | Runs when the pointer moves onto a bar, or off the chart with `None`. |
| `on_open` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs with the item's id when a review item's Open button is pressed. |
| `RecapBucket::new` | `(label, done: u32, failed: u32, review: u32)` | required | One stretch of time and its counts by outcome. |
| `RecapItem::new` | `(id, RecapLane, title, meta)` | required | One item: its lane, what it is, and who did it and when, as written. |
| `RecapLane` | `Review`, `Failed`, `Done` | | The lane an item sits in. |

The recap also takes `Styled` methods for its outer box. `recap_totals`
adds up the buckets as done, failed and review counts.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the Open buttons of the review items. |
| `Enter` or `Space` | Runs `on_open` for the focused item. |
| `Left` / `Right` | On the timeline: picks the stretch before or after. |
| `Escape` | On the timeline: lets go of the picked stretch, or leaves the timeline when none is picked. |

## Accessibility

- Every bar is announced with its label and counts, such as "2 am: 6 done,
  0 failed, 1 to review", so the chart is not only colour.
- Each lane heading shows its icon, its name and how many items it holds;
  an empty lane says "Nothing here." in words.
- Every Open button names its item, so a screen reader never hears a row of
  bare "Open" buttons.

## Motion

- The recap does not animate. Pointing at a bar picks it out, dims the
  others and writes its counts under the chart; the picked bar follows the
  value you pass to `picked`.

## Responsive behavior

- The lanes sit side by side and wrap under each other when there is no
  room for three of at least 200 px.
- Bars share the width of the chart and keep a 14 px minimum.
- Colours come from the active theme, so light and dark themes need no
  extra setup.

## Implementation notes

- Give every item a unique id; `on_open` reports it.
- Bars are drawn in the order given; put them in time order yourself.
- Merge many small finished events into one item, such as "Closed 31
  support tickets", rather than thirty-one items.
- Store when the person was last active, and build the buckets from then
  until now.

## More notes

- Write `meta` ready for display, including the time in the person's own
  format; the recap does not format times.
- Colours come from the theme's tones for success, danger and warning.

## Related

- [Quick decision list](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/quick_decision_list.rs):
  open questions, each with two one-click answers.
- [Task inbox board](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/task_inbox_board.rs):
  background tasks in one list with their live status.
- [Change ledger](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/change_ledger.rs):
  everything an agent changed, each change with an undo.
- [Notice stack](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/notice_stack.rs):
  notices stacked behind each other, dismissed one at a time.
- [Source of the recap](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/activity_recap.rs).
