# Billing phase editor

Lays out the phases of a contract, one card per phase: when it starts, how
many months it runs, the items it bills with quantity and unit price, a
percentage discount and a monthly minimum. Totals follow every edit, per
month, per phase and for the whole contract.

## When to use

- Quoting and contract screens where a plan is assembled from phases, such
  as a pilot followed by full service
- Subscription admin with recurring line items, a negotiated discount and a
  minimum monthly commitment

## When not to use

- Letting a customer choose between ready-made plans: use the pricing plans
  block
- Prices that change with usage in tiers: the editor bills a fixed unit
  price per item each month

## Usage

The editor is a view. Build the starting phases, create it with `cx.new`,
and subscribe to `BillingPhaseEvent::Changed`, which carries the whole plan
after every edit. Amounts are in cents.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::billing_phase_editor::{
    BillingPhase, BillingPhaseEditor, BillingPhaseEvent, LineItem, money,
};

struct Quote {
    editor: Entity<BillingPhaseEditor>,
    contract_total: i64,
    _changes: Subscription,
}

impl Quote {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let phases = vec![
            BillingPhase::new("setup", "Set-up", "2027-02-01", 2).item(LineItem::new(
                "onboard",
                "Onboarding workshop",
                1,
                120_000,
            )),
            BillingPhase::new("run", "Running", "2027-04-01", 10)
                .item(LineItem::new("licence", "Team licences", 12, 3_900))
                .item(LineItem::new("care", "Priority support", 1, 25_000))
                .discount(10)
                .minimum(60_000),
        ];
        let editor = cx.new(|cx| BillingPhaseEditor::new(phases, window, cx));
        let changes = cx.subscribe(&editor, |this, _editor, event: &BillingPhaseEvent, cx| {
            let BillingPhaseEvent::Changed(phases) = event;
            this.contract_total = phases.iter().map(|phase| phase.totals().total).sum();
            cx.notify();
        });
        Self {
            editor,
            contract_total: 0,
            _changes: changes,
        }
    }
}

impl Render for Quote {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.editor.clone())
            .child(format!("Quoted: ${}", money(self.contract_total)))
    }
}
```

To use another currency sign, or to load a saved plan, call the editor's
methods through `update`:

```rust
use isonomic_ui::*;
use isonomic_ui_extra::billing_phase_editor::{BillingPhase, BillingPhaseEditor};

fn load_saved(
    editor: &Entity<BillingPhaseEditor>,
    saved: Vec<BillingPhase>,
    window: &mut Window,
    cx: &mut App,
) {
    editor.update(cx, |editor, cx| {
        editor.set_currency("\u{20ac}", cx);
        editor.set_phases(saved, window, cx);
    });
}
```

## API reference

### BillingPhaseEditor

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `BillingPhaseEditor::new` | `(Vec<BillingPhase>, &mut Window, &mut Context<Self>)` | none | Creates the editor for these phases. |
| `set_currency` | `(impl Into<SharedString>, &mut Context<Self>)` | `"$"` | The sign written before every amount. |
| `set_phase_controls` | `(bool, &mut Context<Self>)` | `true` | Shows the header's pager, remove and add phase, and the all-phases total; off, the shown phase is edited alone. |
| `set_phases` | `(Vec<BillingPhase>, &mut Window, &mut Context<Self>)` | none | Replaces every phase, such as after loading a plan. |
| `phases` | `fn(&self) -> &[BillingPhase]` | | The phases as they now stand. |
| `BillingPhaseEvent::Changed` | `Vec<BillingPhase>` | | Emitted after every change, with the whole plan. |

### BillingPhase and LineItem

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `BillingPhase::new` | `(id, name, start, months: u32)` | none | An empty phase; `start` is written as `YYYY-MM-DD`; at least one month. |
| `BillingPhase::item` | `LineItem` | none | Adds a line item. |
| `BillingPhase::discount` | `u32` | `0` | Percentage off the items, capped at 100. |
| `BillingPhase::minimum` | `i64` | `0` | The least billed each month, in cents; zero for none. |
| `BillingPhase::totals` | `fn(&self) -> PhaseTotals` | | Subtotal, discount, top-up to the minimum, monthly and phase total. |
| `LineItem::new` | `(id, name, quantity: u32, unit_cents: i64)` | none | One item billed each month. |

`parse_cents` reads money as typed ("1,250", "$1,250.00") into cents, and
`money` writes cents back with thousands separators:

```rust
use isonomic_ui_extra::billing_phase_editor::{money, parse_cents};

fn tidy_amount(typed: &str) -> Option<String> {
    parse_cents(typed).map(money)
}
```

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the start dates, the item fields, the steppers and the buttons. |
| `Enter` / `Space` | Presses the focused button: add or remove an item or phase, step a quantity, the months or the discount. |
| `Escape` | Closes an open menu; with none open, lets go of focus. |

## Accessibility

- The item list has column headings for the item, its quantity and its
  amount
- Every stepper button is named for what it changes, such as "More
  discount", and every remove button names the item or phase it removes
- An amount that does not read as money is outlined and a warning line
  counts the fields to fix; the totals keep the last good value meanwhile

## Motion

- New items and phases appear in place, and the totals change as soon as a
  value is valid; nothing animates
- Every field tints under the pointer and holds a deeper tint while it is
  typed in

## Responsive behavior

- The editor fills its container up to 640 pixels
- The discount and minimum row wraps onto two lines when space is short
- Colours come from the active theme, so light and dark follow the
  application
