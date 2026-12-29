# Invoice and credit note

An invoice with its credit note lying behind it like a second sheet of
paper. A switch on top brings either sheet forward. On the credit note you
tick the lines to refund, lower an amount where only part of a line is
refunded, and issue the note; the view reports what was credited.

## When to use

- Billing settings and back-office tools where a team reads an invoice and
  refunds part or all of it.
- Product tours of invoicing software, where a document that looks like the
  real thing and can be tried out says more than a screenshot.

## When not to use

- Printing or exporting to PDF: build a layout meant for paper instead.
- Invoices with many dozens of lines: the credit list is sized for a short
  list of items.

## Usage

`InvoiceCredit` is a view: create it inside `cx.new`, fill it with the
builder methods, then render the entity. `lines` needs the window and the
view's context because every line gets its own amount field. Subscribe to
`InvoiceCreditEvent` to hear when a note is issued.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::invoice_credit::{
    InvoiceCredit, InvoiceCreditEvent, InvoiceLine, InvoiceParty,
};

struct Billing {
    invoice: Entity<InvoiceCredit>,
    _issued: Subscription,
}

impl Billing {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let invoice = cx.new(|cx| {
            InvoiceCredit::new("march-invoice", window, cx)
                .seller(InvoiceParty::new(
                    "Harbour Analytics",
                    &["12 Quay Street", "Bristol"],
                ))
                .buyer(InvoiceParty::new(
                    "Fernhill Bakery",
                    &["3 Orchard Row", "Bath"],
                ))
                .numbers("HA-1187", "HC-0093")
                .dates("1 Apr 2026", "30 Apr 2026", "March 2026")
                .currency("GBP")
                .lines(
                    vec![
                        InvoiceLine::new("base", "Analytics plan", 1., 480., 20.),
                        InvoiceLine::new("extra", "Extra dashboards", 4., 25., 20.),
                        InvoiceLine::new("promo", "Spring offer", 1., -50., 20.),
                        InvoiceLine::new("events", "Tracked events (per 1k)", 920., 0.1, 20.)
                            .group("Metered"),
                    ],
                    window,
                    cx,
                )
        });
        let issued = cx.subscribe(&invoice, |_, _, event: &InvoiceCreditEvent, _| {
            if let InvoiceCreditEvent::Issued { credits, total } = event {
                println!("refunded {total:.2} over {} lines", credits.len());
            }
        });
        Self {
            invoice,
            _issued: issued,
        }
    }
}

impl Render for Billing {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().max_w(px(720.)).child(self.invoice.clone())
    }
}
```

Every line starts ticked for its full total, so issuing straight away
refunds the whole invoice.

## API reference

### InvoiceCredit

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<SharedString>, &mut Window, &mut Context<Self>)` | none | Creates an empty invoice with this id. |
| `seller` / `buyer` | `InvoiceParty` | empty | The From and To blocks: a name and its address lines. |
| `numbers` | `(invoice, credit)` as `impl Into<SharedString>` | empty | The invoice and credit note numbers shown with the terms. |
| `dates` | `(invoice, due, period)` as `impl Into<SharedString>` | empty | Dates shown on both sheets; a blank date is skipped. |
| `lines` | `(Vec<InvoiceLine>, &mut Window, &mut Context<Self>)` | none | The invoice lines. A line with a `group` is listed under that heading; a negative rate is a discount. |
| `currency` | `impl Into<SharedString>` | `"$"` | A symbol written before amounts (`"$"`, `"£"`) or a three-letter code (`"EUR"`, `"JPY"`), which also sets the decimals and is shown after the applied total. |
| `set_sheet` / `sheet` | `Sheet` | `Sheet::Invoice` | Brings a sheet to the front, or reads which one is in front. |
| `set_picked` | `(&str, bool, &mut Context<Self>)` | every line picked | Ticks or clears a line by id, while the note is not issued. |
| `credits` / `credit_total` | `Vec<(SharedString, f64)>` / `f64` | none | The amount per picked line and the credit with tax, as the fields stand. |
| `issue` / `reopen` / `issued` | methods | not issued | Issue locks the note and emits `Issued`; reopen unlocks it and emits `Reopened`. |

`InvoiceCreditEvent` carries `Issued { credits, total }`, `Reopened`,
`PayOnline` and `Pdf(Sheet)`. `InvoiceLine::new(id, name, qty, rate, tax)`
takes the tax in percent. The module also exports `money`, `parse_amount`
and `totals` for formatting and adding up amounts the same way the view
does.

[`InvoiceCredit`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/invoice_credit.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the sheet switch, the actions, each line's box and each amount. |
| `Left`, `Right`, `Up` or `Down` | Steps between the two sheets while the switch has focus. |
| `Home` or `End` | With the switch focused, goes to the first or last sheet. |
| `Space` | Ticks or clears the focused line. |
| `Enter` | Confirms the typed amount. |
| `Escape` | In an amount field: puts back the last confirmed amount. |

## Accessibility

- The switch is a tab bar and the sheet below it is a tab panel. The sheet
  that sits behind is only drawn as an edge, so it is neither announced nor
  focusable.
- Each credit line is a checkbox with the line's name as its label, and each
  amount field is labelled "Credit for" plus the line name. An amount can
  never go past the line's total.
- The applied total and the issued notice are status regions, so screen
  readers read them out when they change.

## Motion

- Switching sheets slides them: the chosen one comes forward and the other
  drops behind with just its top edge in view.
- The switch's indicator glides between Invoice and Credit note.
- If reduced motion is turned on, the kit's transitions finish at once and
  the sheets swap without sliding.

## Responsive behavior

- The layout follows the component's own width: under 560 px, From and To
  are stacked, rate and tax are hidden, and the credit list leaves out its
  total column.
- Colours come from the active theme, so light and dark themes need no extra
  work.
