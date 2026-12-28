# Stepper

A row or column of numbered stages that shows where someone is in a longer
task and lets them jump between stages. Steps before the current one are
marked done, the current one is highlighted, and the rest wait their turn.
It lays out across or down, takes an icon per step and comes in the kit's
shared sizes.

## Import

```rust
use isonomic_ui::component::stepper::{Stepper, StepperItem};
```

## Usage

### Basic stepper

Give the stepper an id and its items. `selected_index` picks the current
step, counted from zero; without it the first step is current.

```rust
use isonomic_ui::component::stepper::{Stepper, StepperItem};
use isonomic_ui::*;

fn checkout_progress() -> impl IntoElement {
    Stepper::new("checkout")
        .selected_index(1)
        .items([
            StepperItem::new().child("Cart"),
            StepperItem::new().child("Address"),
            StepperItem::new().child("Pay"),
        ])
        .on_click(|step, _window, _cx| {
            println!("pressed step {step}");
        })
}
```

### With icons

`icon` replaces the step number with an icon from the kit's set.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::component::stepper::{Stepper, StepperItem};
use isonomic_ui::*;

fn onboarding() -> impl IntoElement {
    Stepper::new("onboarding").items([
        StepperItem::new().icon(IconName::User).child("Profile"),
        StepperItem::new()
            .icon(IconName::Settings)
            .child("Preferences"),
        StepperItem::new().icon(IconName::Bell).child("Alerts"),
        StepperItem::new().icon(IconName::Check).child("Done"),
    ])
}
```

### Vertical layout

`vertical()` stacks the steps top to bottom, which leaves room for a
description under each title. Items are styled elements, so padding on an
item spaces the column out.

```rust
use isonomic_ui::component::stepper::{Stepper, StepperItem};
use isonomic_ui::component::{IconName, v_flex};
use isonomic_ui::*;

fn release_plan() -> impl IntoElement {
    let stage = |title: &'static str, note: &'static str| v_flex().child(title).child(note);
    Stepper::new("release").vertical().selected_index(1).items([
        StepperItem::new()
            .pb_6()
            .icon(IconName::FileText)
            .child(stage("Draft notes", "Collect what changed.")),
        StepperItem::new()
            .pb_6()
            .icon(IconName::Eye)
            .child(stage("Review", "A second reader checks them.")),
        StepperItem::new()
            .icon(IconName::Globe)
            .child(stage("Publish", "The notes go live.")),
    ])
}
```

The layout can also be chosen with `layout(Axis::Vertical)` or
`layout(Axis::Horizontal)` when it comes from a setting.

### Centered text

`text_center(true)` centers each step's label under its marker, which suits
labels of two lines.

```rust
use isonomic_ui::component::stepper::{Stepper, StepperItem};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

fn centered() -> impl IntoElement {
    let label =
        |title: &'static str, hint: &'static str| v_flex().items_center().child(title).child(hint);
    Stepper::new("survey").text_center(true).items([
        StepperItem::new().child(label("About you", "Two questions")),
        StepperItem::new().child(label("Your team", "Five questions")),
        StepperItem::new().child(label("Wrap up", "One question")),
    ])
}
```

### Sizes

The stepper takes the shared sizes through the `Sizable` trait.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::component::stepper::{Stepper, StepperItem};
use isonomic_ui::*;

fn steps() -> [StepperItem; 3] {
    [
        StepperItem::new().child("One"),
        StepperItem::new().child("Two"),
        StepperItem::new().child("Three"),
    ]
}

fn tiny() -> impl IntoElement {
    Stepper::new("tiny").xsmall().items(steps())
}

fn compact() -> impl IntoElement {
    Stepper::new("compact").small().items(steps())
}

fn roomy() -> impl IntoElement {
    Stepper::new("roomy").large().items(steps())
}
```

### Disabled

A disabled stepper shows its progress but ignores presses.

```rust
use isonomic_ui::component::stepper::{Stepper, StepperItem};
use isonomic_ui::*;

fn locked() -> impl IntoElement {
    Stepper::new("locked")
        .disabled(true)
        .selected_index(1)
        .items([
            StepperItem::new().child("Upload"),
            StepperItem::new().child("Processing"),
        ])
}
```

### Handling presses

The stepper does not move on its own: `on_click` receives the index of the
pressed step, and the view stores it and renders again.

```rust
use isonomic_ui::component::stepper::{Stepper, StepperItem};
use isonomic_ui::*;

struct Wizard {
    step: usize,
}

impl Render for Wizard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Stepper::new("wizard")
            .selected_index(self.step)
            .items([
                StepperItem::new().child("Choose"),
                StepperItem::new().child("Configure"),
                StepperItem::new().child("Confirm"),
            ])
            .on_click(cx.listener(|this, step: &usize, _window, cx| {
                this.step = *step;
                cx.notify();
            }))
    }
}
```

## API Reference

- [`Stepper`]: the row or column of steps. It holds the current index, the
  layout and the press callback.
- [`StepperItem`]: one step, with an optional icon and any content as its
  label.

### Sizing

Both types implement `Sizable`:

- `xsmall()`: the smallest size
- `small()`: a compact size
- `medium()`: the default
- `large()`: a roomier size

[`Stepper`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/stepper/stepper.rs
[`StepperItem`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/stepper/item.rs

## Examples

### A form split into steps

Keep the step index in the view that owns the form and show the matching
fields under the stepper.

```rust
use isonomic_ui::component::stepper::{Stepper, StepperItem};
use isonomic_ui::component::{IconName, v_flex};
use isonomic_ui::*;

struct SignUp {
    step: usize,
}

impl Render for SignUp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.step {
            0 => "Name and email",
            1 => "Choose a plan",
            _ => "All set",
        };
        v_flex()
            .gap_4()
            .child(
                Stepper::new("sign-up")
                    .w_full()
                    .selected_index(self.step)
                    .items([
                        StepperItem::new()
                            .icon(IconName::CircleUser)
                            .child("Account"),
                        StepperItem::new().icon(IconName::Star).child("Plan"),
                        StepperItem::new()
                            .icon(IconName::CircleCheck)
                            .child("Finish"),
                    ])
                    .on_click(cx.listener(|this, step: &usize, _window, cx| {
                        this.step = *step;
                        cx.notify();
                    })),
            )
            .child(body)
    }
}
```

### Disabling single steps

`disabled(true)` on an item locks only that step, whatever the stepper's own
state.

```rust
use isonomic_ui::component::stepper::{Stepper, StepperItem};
use isonomic_ui::*;

fn partly_locked() -> impl IntoElement {
    Stepper::new("import").items([
        StepperItem::new().child("Pick a file"),
        StepperItem::new().disabled(true).child("Map columns"),
        StepperItem::new().child("Import"),
    ])
}
```

### Bars

`bars()` draws one thin bar to a step, filled up to and including the
selected one, as a setup flow's sidebar shows how far along it is. The
items' labels are not drawn; screen readers hear one progress indicator,
"Step 2 of 5". With no items it draws nothing. Bars only show progress:
`disabled` and `on_click` are ignored. The onboarding frame's step block
uses it.

```rust
use isonomic_ui::component::stepper::{Stepper, StepperItem};
use isonomic_ui::*;

fn setup_progress(step: usize) -> impl IntoElement {
    Stepper::new("setup-bars")
        .bars()
        .selected_index(step)
        .items((0..5).map(|_| StepperItem::new()))
}
```
