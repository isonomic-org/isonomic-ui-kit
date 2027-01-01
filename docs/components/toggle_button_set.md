# Toggle button set

A row of buttons that each stay pressed or released. Depending on its mode
any number of them can be pressed together, at most one can be, or exactly
one must be. A button shows either a word or an icon, and an icon button
carries a label that names it for screen readers and appears as its
tooltip.

## When to use

- Filters that can be combined, such as Open, Assigned to me and Overdue,
  with `PressMode::Many`.
- A toolbar of view or layout switches: which panes are shown, which
  columns are visible, which layers are drawn.
- One optional choice that may also be none, such as grouping by person,
  project or week, with `PressMode::One`: pressing the pressed button
  releases it.

## When not to use

- A single setting that is on or off: use a
  [switch](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/switch.rs),
  or one button with `selected(true)` for a lone tool.
- Many options or long labels: use a
  [select](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/select.rs)
  or the
  [filter menu](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/filter_menu.rs).
- Choices that are only saved when a form is sent: use
  [checkboxes](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/checkbox.rs).

## Usage

The set does not hold its own state. Keep one `bool` per button on your
view, pass them in on each render, and store the list `on_change` hands
back. The list is in the order of the buttons.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::toggle_button_set::{ToggleButtonSet, ToggleItem};

struct TicketFilters {
    pressed: Vec<bool>,
}

impl Render for TicketFilters {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        ToggleButtonSet::new(
            "ticket-filters",
            vec![
                ToggleItem::text("Open"),
                ToggleItem::text("Mine"),
                ToggleItem::text("Overdue"),
                ToggleItem::text("Closed"),
            ],
            self.pressed.clone(),
        )
        .label("Filter tickets")
        .on_change(move |next, _window, cx| {
            view.update(cx, |this, cx| {
                this.pressed = next;
                cx.notify();
            })
        })
    }
}
```

## Examples

### One or none

`PressMode::One` releases the other buttons when one is pressed, and
releases the pressed one when it is pressed again, leaving none.
`PressMode::ExactlyOne` keeps the last one pressed instead.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::toggle_button_set::{PressMode, ToggleButtonSet, ToggleItem};

struct Grouping {
    by: Vec<bool>,
}

impl Render for Grouping {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        ToggleButtonSet::new(
            "group-by",
            ["Person", "Project", "Week"].map(ToggleItem::text).to_vec(),
            self.by.clone(),
        )
        .mode(PressMode::One)
        .label("Group by")
        .on_change(move |next, _window, cx| {
            view.update(cx, |this, cx| {
                this.by = next;
                cx.notify();
            })
        })
    }
}

fn which(by: &[bool]) -> Option<&'static str> {
    let names = ["person", "project", "week"];
    by.iter().position(|on| *on).map(|ix| names[ix])
}
```

### Icon toolbar

`ToggleItem::icon` takes an `IconName` and the label that names the
button and shows as its tooltip.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::toggle_button_set::{ToggleButtonSet, ToggleItem};

fn panes(
    shown: [bool; 3],
    on_change: impl Fn(Vec<bool>, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    ToggleButtonSet::new(
        "panes",
        vec![
            ToggleItem::icon(IconName::PanelLeft, "Sidebar"),
            ToggleItem::icon(IconName::PanelBottom, "Console"),
            ToggleItem::icon(IconName::PanelRight, "Inspector"),
        ],
        shown.to_vec(),
    )
    .label("Panes")
    .on_change(on_change)
}
```

## API Reference

### ToggleButtonSet

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, Vec<ToggleItem>, Vec<bool>)` | none | The id, the buttons and whether each is pressed; a missing state counts as released. |
| `mode` | `PressMode` | `Many` | `Many`: any number pressed. `One`: at most one, pressing it again releases it. `ExactlyOne`: always one. |
| `on_change` | `Fn(Vec<bool>, &mut Window, &mut App)` | none | Called with every button's new state after a press. |
| `label` | `impl Into<SharedString>` | none | Names the whole set for screen readers. |
| Styled methods | `StyleRefinement` | none | Any extra style on the row, applied last. |
| `ToggleItem::text` | `impl Into<SharedString>` | none | A button with a word. |
| `ToggleItem::icon` | `(IconName, impl Into<SharedString>)` | none | An icon button; the label names it and is its tooltip. |
| `press` | `(&[bool], usize, PressMode) -> Vec<bool>` | none | The states after pressing a button, for tests or your own controls. |

The buttons are small ghost buttons inside a thin rounded outline; a
pressed button takes the selected style.

Source: [`toggle_button_set.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/toggle_button_set.rs)

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` / `Shift-Tab` | Enters or leaves the group as one stop. Returning to the group restores the last focused button. |
| `Right` / `Down` | Moves focus to the next button, wrapping at the end. |
| `Left` / `Up` | Moves focus to the previous button, wrapping at the start. |
| `Home` / `End` | Moves focus to the first or last button. |
| `Space` or `Enter` | Changes the focused button's pressed state according to the set's mode. |

When focus first enters, it lands on the first pressed button or, if
none are pressed, the first button. Moving focus leaves the current
choices unchanged.

## Accessibility

- `label` gives the group its accessible name.
- Each button keeps the same name as its state changes. Screen readers
  announce its pressed state separately. Tests can find the button by
  label and read `checked()` to verify the state.
- Icon buttons need their label, which is both their spoken name and
  their tooltip.

## Motion

- The pressed fill comes from the kit's button styles and changes as soon
  as the new state is rendered; the set adds no animation of its own.

## Responsive behavior

- The row keeps its natural width and does not shrink inside a flex layout.
- Colours come from the theme, so dark mode follows the app.

## Related

- [Segmented switcher](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/segmented_switcher.rs): pick one of a few views, always exactly one.
- [Button](https://github.com/isonomic-org/isonomic-ui-kit/tree/main/crates/component/src/button): a single button with `selected` for one toggle tool.
- [Filter menu](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/filter_menu.rs): grouped filters in a menu.
- [Switch](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/switch.rs): one setting that applies straight away.
- [Checkbox](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/checkbox.rs): a choice with a label, for forms.
