# Amount stepper

A single number field for money, hours or quantities, flanked by a minus
and a plus button. It understands amounts the way people paste them, such
as "1,250.50", "$1 250" or "(40)" for a negative, keeps the value inside a
floor and a ceiling, and tidies the text into grouped thousands with a
fixed number of decimals as soon as focus leaves the field.

## Overview

The stepper is an entity: it owns its text field, its settled value and its
bounds, and it emits an `AmountEvent::Change` each time the value settles.
A unit can sit before the number ("$") or after it ("hrs"), and the arrow
keys step the value while the field has focus.

## When to use

- Quantities that people nudge up or down in small increments: seats,
  retries, hours on an invoice line, a spending cap, a percentage.
- Settings with hard limits, where a value outside the floor or ceiling
  must never be stored.

## When not to use

- Digits that are identifiers rather than quantities, such as phone or
  account numbers: a plain `Input` suits them better.
- Choosing a rough point in a wide range where the exact figure barely
  matters: reach for the `Slider`.
- A short list of fixed values: offer them in a `Select` or a segmented
  group of buttons instead.

## Usage

Create each stepper with `cx.new`, configure it with the builder methods,
and subscribe to its events to react when a value settles. This form keeps
a seat count and a monthly cap side by side.

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::amount_stepper::{AmountEvent, AmountStepper};

struct PlanLimits {
    seats: Entity<AmountStepper>,
    monthly_cap: Entity<AmountStepper>,
    _subscriptions: Vec<Subscription>,
}

impl PlanLimits {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let seats = cx.new(|cx| {
            AmountStepper::new("Seats", 4.0, window, cx)
                .range(1.0, 50.0, window, cx)
                .decimals(0, window, cx)
        });
        let monthly_cap = cx.new(|cx| {
            AmountStepper::new("Monthly cap", 300.0, window, cx)
                .range(0.0, 5_000.0, window, cx)
                .step(25.0)
                .prefix_unit("$")
        });
        let _subscriptions = vec![
            cx.subscribe(&seats, |_, _, event: &AmountEvent, cx| {
                let AmountEvent::Change(count) = event else {
                    return;
                };
                println!("seats now {count}");
                cx.notify();
            }),
            cx.subscribe(&monthly_cap, |_, _, _: &AmountEvent, cx| cx.notify()),
        ];
        Self {
            seats,
            monthly_cap,
            _subscriptions,
        }
    }
}

impl Render for PlanLimits {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let fields = v_flex().gap_3();
        fields
            .child(self.seats.clone())
            .child(self.monthly_cap.clone())
    }
}
```

## API reference

### AmountStepper

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `AmountStepper::new` | `(label, f64, &mut Window, &mut Context<Self>)` | none | Creates the stepper with a starting value; the label names the field and its buttons for screen readers. |
| `range` | `(f64, f64, &mut Window, &mut Context<Self>)` | unbounded | The lowest and highest allowed values; the current value is clamped into them. |
| `step` | `f64` | `1.0` | How far one press of a button or an arrow key moves the value; steps snap to multiples of it. |
| `decimals` | `(usize, &mut Window, &mut Context<Self>)` | `2` | How many decimal places the tidied text shows. |
| `prefix_unit` | `impl Into<SharedString>` | none | A quiet unit shown before the number, such as "$". |
| `suffix_unit` | `impl Into<SharedString>` | none | A quiet unit shown after the number, such as "hrs" or "%". |
| `value` | `fn(&self) -> f64` | none | The last settled value. |
| `set_value` | `(f64, &mut Window, &mut Context<Self>)` | none | Replaces the value, clamped, without emitting an event. |
| `set_disabled` | `(bool, &mut Context<Self>)` | `false` | Turns the field and both buttons off or on. |
| `AmountEvent::Change` | `f64` | none | Emitted after a step, and after leaving the field or pressing Enter when the typed value differs. |
| `skippable` | `bool` | `false` | Escape in the stepper declines to answer: it emits `AmountEvent::Skipped`, drops what was typed and not settled, says it was skipped and takes no input. |
| `set_moved_on` | `(bool, &mut Context<Self>)` | `false` | Shows that the person sent a new message instead of answering: the stepper says it was not answered and takes no input. `false` brings a moved-on stepper back; a skipped one stays skipped. |
| `unanswered` | `-> Option<Unanswered>` | `None` | `Skipped` or `MovedOn` once the stepper takes no input. |
| `set_answered` | `(bool, &mut Context<Self>)` | `false` | Freezes the stepper on its value as the answer given: read-only and marked answered. Set the value first with `set_value`. |
| `set_unanswered` | `(Option<Unanswered>, &mut Context<Self>)` | `None` | Shows why the stepper takes no answer any more, including `Expired` and `Withdrawn`. |
| `frozen` | `-> bool` | `false` | Whether the stepper is answered or not answered for a reason; a frozen stepper takes no input and reports nothing. |

## More props

The module also exposes the three pure functions the stepper is built on,
handy for validating or showing amounts elsewhere in a form.

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `parse_amount` | `fn(&str) -> Option<f64>` | none | Reads grouped, currency-marked or bracketed amounts; `None` when the text is not a number. |
| `format_amount` | `fn(f64, usize) -> String` | none | Writes a value with comma-grouped thousands and the given decimals. |
| `step_amount` | `fn(f64, f64, i32, f64, f64) -> f64` | none | Moves a value by a number of steps, snaps it and clamps it. |

```rust
use isonomic_ui_extra::amount_stepper::{format_amount, parse_amount, step_amount};

fn tidy(typed: &str) -> Option<String> {
    let value = parse_amount(typed)?;
    Some(format_amount(value, 2))
}

fn next_tier(current: f64) -> f64 {
    step_amount(current, 50.0, 1, 0.0, 1_000.0)
}
```

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Up` / `Down` | Moves the value one step up or down. |
| `Shift` + `Up` / `Down` | Moves ten steps at once. |
| `Enter` | Settles what was typed: reads it, clamps it and tidies the text. |
| `Tab` | Moves focus into the field, then on to the step buttons. |
| `Escape` | On a stepper made `skippable`, skips. |

## Accessibility

- The text field carries the stepper's label as its accessible name.
- The minus and plus buttons are announced as "Decrease" and "Increase"
  followed by that label.
- At the floor the minus button is disabled, and at the ceiling the plus
  button is, so a press can never push the value out of range.
- Only digits, separators, signs, brackets and common currency marks can be
  typed; anything else is refused as it is entered.

## Motion

- The value changes in place on every step; nothing slides or fades, so the
  field stays calm under rapid presses.

## Responsive behavior

- The stepper is 200 px wide: the field takes the space between the two
  buttons and the unit stays attached to the number.
- Colours come from the active theme, so light and dark modes follow the
  rest of the application.

## Related

- [`AmountStepper` source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/amount_stepper.rs)
- `Input`: the kit's text field, for free text and identifiers.
- `NumberInput`: the kit's general number field.
- `Slider`: a value picked by dragging along a range.
- `Select`: one choice from a fixed list.
