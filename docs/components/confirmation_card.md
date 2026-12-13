# Confirmation card

`ConfirmationCard` sums up what an assistant is about to do, item by item,
with fees and a total, so a person can confirm it or change it before
anything happens. Once confirmed it folds into a single row with a
reference and, for a while, an undo.

## Usage

Your view owns the items and the status. The card reports a changed
quantity or a removal, and you render it again with the result. When the
person confirms, move to `Confirming` while the work runs, then to `Done`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::confirmation_card::{
    ConfirmationCard, ConfirmationItem, ConfirmationStatus,
};

struct Line {
    id: SharedString,
    name: SharedString,
    price: f64,
    count: u32,
}

struct CateringOrder {
    lines: Vec<Line>,
    status: ConfirmationStatus,
}

impl Render for CateringOrder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_qty = cx.entity();
        let on_drop = cx.entity();
        let on_go = cx.entity();
        let items = self
            .lines
            .iter()
            .map(|line| {
                ConfirmationItem::new(line.id.clone(), line.name.clone(), line.price)
                    .quantity(line.count)
                    .editable()
                    .removable()
            })
            .collect();
        ConfirmationCard::new("catering", "Order lunch for the offsite")
            .subtitle("Delivered Friday at 12:00")
            .items(items)
            .fee("Delivery", 15.0)
            .warning("The caterer cannot change orders after Thursday noon")
            .reference("Order 5521")
            .currency("€")
            .status(self.status)
            .confirm_label("Place order")
            .done_label("Ordered")
            .on_quantity(move |id, count, _window, cx| {
                on_qty.update(cx, |this, cx| {
                    if let Some(line) = this.lines.iter_mut().find(|line| line.id == *id) {
                        line.count = count;
                    }
                    cx.notify();
                })
            })
            .on_remove(move |id, _window, cx| {
                on_drop.update(cx, |this, cx| {
                    this.lines.retain(|line| line.id != *id);
                    cx.notify();
                })
            })
            .on_confirm(move |_window, cx| {
                on_go.update(cx, |this, cx| {
                    this.status = ConfirmationStatus::Confirming;
                    cx.notify();
                })
            })
            .on_cancel(|_window, _cx| println!("order dropped"))
    }
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ConfirmationCard::new` | `(impl Into<ElementId>, impl Into<SharedString>)` | none | A card in review, with the action as its title. |
| `subtitle` | `impl Into<SharedString>` | none | A quieter line under the title. |
| `items` | `Vec<ConfirmationItem>` | empty | The line items; the subtotal is each price times its quantity. |
| `fee` | `(label, f64)` | none | A fee or tax added to the subtotal; call once per fee. |
| `warning` | `impl Into<SharedString>` | none | Something to know before confirming; call once per warning. |
| `reference` | `impl Into<SharedString>` | none | Shown once done, such as an order number. |
| `done_note` | `impl Into<SharedString>` | none | Shown once done in place of the total, such as when it happened. |
| `status` | `ConfirmationStatus` | `Review` | `Review` with editable items, `Confirming` with a busy button, the folded `Done` row, or the folded `Cancelled` row once the person cancelled. Done without an undo window, and Cancelled, are read-only. |
| `unanswered` | `Option<Unanswered>` | `None` | Shows that nobody decided, `Expired` or `Withdrawn`: one quiet row with the cause, never drawn as a cancellation, taking no input. |
| `on_quantity` | `Fn(&SharedString, u32, &mut Window, &mut App)` | none | An item's id and its new quantity. |
| `on_remove` | `Fn(&SharedString, &mut Window, &mut App)` | none | The id of an item to take out. |
| `on_confirm` | `Fn(&mut Window, &mut App)` | none | The primary button, whose label includes the total. |
| `on_edit` / `on_cancel` | `Fn(&mut Window, &mut App)` | none | Show Edit and Cancel buttons beside Confirm. |
| `on_undo` | `Fn(&mut Window, &mut App)` | none | Undo for a finished action. |
| `undo_window` | `(u32, u32)` | none | Seconds left and seconds allowed for undo; you count down and stop passing it when time is up. |
| `currency` | `impl Into<SharedString>` | `"$"` | The currency symbol for every amount. |
| `confirm_label` / `done_label` | `impl Into<SharedString>` | `"Confirm"` / `"Done"` | Verbs that fit your domain, such as "Book" and "Booked". |
| `Styled` methods | `StyleRefinement` | none | Size and place the card like any other element. |

Each line item is built with `ConfirmationItem`. Keep your own records and
build the items from them on every render, as above.

```rust
use isonomic_ui_extra::confirmation_card::ConfirmationItem;

fn lunch_items() -> Vec<ConfirmationItem> {
    vec![
        ConfirmationItem::new("wraps", "Vegetable wraps", 6.5)
            .detail("Box of ten")
            .quantity(3)
            .editable()
            .removable(),
        ConfirmationItem::new("juice", "Orange juice", 2.25)
            .quantity(12)
            .editable(),
        ConfirmationItem::new("setup", "Table setup", 40.0).detail("Once per order"),
    ]
}

fn line_sum(items: &[ConfirmationItem]) -> f64 {
    items.iter().map(ConfirmationItem::line_total).sum()
}
```

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ConfirmationItem::new` | `(id, label, f64)` | none | An item with the price of one unit. |
| `detail` | `impl Into<SharedString>` | none | A quieter second line. |
| `quantity` | `u32` | `1` | How many. |
| `editable` | none | off | Shows a quantity stepper. |
| `removable` | none | off | Shows a remove button. |
| `line_total` | `-> f64` | none | The unit price times the quantity. |

[`ConfirmationCard`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/confirmation_card.rs
