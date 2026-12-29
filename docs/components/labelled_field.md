# Labelled field

The frame that goes around a control: a label with a Required or Optional
mark, an optional description, a hint under the control that an error
replaces while there is one, and a character count against a limit. Text
fields and text areas handed to it are wired up for screen readers too.

## When to use

- Controls that bring no label, hint or error line of their own: a slider,
  a number input, a group of radios, a picker you built
- Forms built from different kinds of control, so the words around each one
  are spaced and styled alike regardless of the control
- A text field or text area that should take its spoken name and
  description from the words around it

## When not to use

- One checkbox or one switch: each already carries its label at its side
  ([`Checkbox`], [`Switch`])
- A heading over a set of fields: reach for a `GroupBox` or a section title,
  with one labelled field per control inside it

[`Checkbox`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/checkbox.rs
[`Switch`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/switch.rs

## Usage

Keep the input states in your view, read their values when rendering, and
pass the error as `Some` only while it applies. Controls other than text go
in as children.

```rust
use isonomic_ui::component::input::{Input, InputEvent, InputState};
use isonomic_ui::component::slider::{Slider, SliderState};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::labelled_field::LabelledField;

struct HelperForm {
    title: Entity<InputState>,
    spend: Entity<InputState>,
    effort: Entity<SliderState>,
    _subscriptions: Vec<Subscription>,
}

impl HelperForm {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Research helper"));
        let spend = cx.new(|cx| InputState::new(window, cx).placeholder("25"));
        let effort = cx.new(|_| SliderState::new().min(1.).max(5.).step(1.).default_value(3.));
        let _subscriptions = vec![
            cx.subscribe(&title, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&spend, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        Self {
            title,
            spend,
            effort,
            _subscriptions,
        }
    }
}

impl Render for HelperForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title_len = self.title.read(cx).value().chars().count();
        let spend = self.spend.read(cx).value().parse::<f32>().unwrap_or(0.);
        let spend_error: Option<SharedString> =
            (spend > 200.).then(|| "The workspace caps a run at 200 credits".into());
        v_flex()
            .w(px(360.))
            .gap_4()
            .child(
                LabelledField::new("helper-title", "Helper title")
                    .required(true)
                    .count(title_len, 32)
                    .input(Input::new(&self.title)),
            )
            .child(
                LabelledField::new("helper-spend", "Credits per run")
                    .hint("The run halts once they are used up")
                    .error(spend_error)
                    .input(Input::new(&self.spend)),
            )
            .child(
                LabelledField::new("helper-effort", "Thinking effort")
                    .hint("Higher levels take longer")
                    .child(Slider::new(&self.effort).accessibility_label("Thinking effort")),
            )
    }
}
```

## API reference

### LabelledField

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `LabelledField::new` | `(impl Into<ElementId>, impl Into<SharedString>)` | none | A field with its id and the label shown above the control. |
| `required` | `bool` | unset | `true` shows "Required" in the danger color; `false` shows a quiet "Optional". Leave it out for no mark. |
| `description` | `impl Into<SharedString>` | none | A quiet line under the label, above the control. |
| `hint` | `impl Into<SharedString>` | none | Muted help below the control, replaced by the error whenever one is set. |
| `error` | `Option<SharedString>` | `None` | An alert icon and the message in place of the hint, in the danger color; a wired text field gets the danger ring. |
| `count` | `(usize, usize)` | none | Used and limit, shown as "12 / 40" on the right of the help line; red once past the limit. |
| `input` | `Input` | none | A text field to label and wire up; it goes before any children. |
| `textarea` | `Textarea` | none | A text area, wired the same way. |
| `child` / `children` | `impl IntoElement` | none | Any other control, placed under the label. |
| `Styled` methods | `w`, `mt_2`, ... | full width | Size and place the field. |

### Helpers

| Function | Returns | Description |
| --- | --- | --- |
| `count_words(used, limit)` | `(String, bool)` | The count's words and whether it is over the limit. |
| `field_name(label, required, hint, error)` | `String` | The name the whole field is announced with. |
| `control_name(label, required)` | `String` | The name a wired text control takes. |
| `control_description(description, hint, error)` | `Option<String>` | What a wired text control reads after its name. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Lands on the control itself; the words around it never take focus |

## Accessibility

- The field is a group named after its label, the Required or Optional mark,
  and then the error, or the hint when there is no error
- A text field or text area passed with `input` or `textarea` takes the
  label as its own name, and the error, or the description and hint, as its
  description
- An error marks a wired text control invalid, and adds an alert icon so it
  does not rely on color alone
- The words "Required" and "Optional" are written out, so they read the same
  to everyone
- A control passed as a child should still carry a name of its own, such as
  `Slider::accessibility_label`

## Motion

- The error swaps in for the hint at once; the lines below do not move
- Under the pointer the field's edge firms and its fill takes a light tint;
  while it is pressed both step up once more. A field with an error keeps
  its own fill

## Responsive behavior

- Takes the full width it is given; lengthy labels and messages break onto
  more lines instead of stretching it
- The count holds its spot on the right while a long hint folds onto more
  lines next to it
- Light and dark follow the active theme

## Related

- [`CheckedTextField`]: a text field that checks what was typed and says so
- `Input` and `Textarea`: the kit's text controls, which the field wires up
- `NumberInput`: a field for one number with step buttons
- `Select`: pick one option from a list

[`CheckedTextField`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/checked_text_field.rs

## Overview

One frame for every form control, so labels, descriptions and errors look
the same and reach screen readers the same way, whether the control is a
plain text field, a search field or a text area.

## Usage with your data

Pass the text controls with their kit options: a search field with its clear
button, a text area that grows, a field with a description above it.

```rust
use isonomic_ui::component::input::{Input, InputState, Textarea, TextareaState};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::labelled_field::LabelledField;

struct Instructions {
    query: Entity<InputState>,
    brief: Entity<TextareaState>,
    name_error: Option<SharedString>,
}

impl Render for Instructions {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_4()
            .child(
                LabelledField::new("trace-search", "Search traces")
                    .input(Input::new(&self.query).search(true).cleanable(true)),
            )
            .child(
                LabelledField::new("helper-brief", "Instructions")
                    .description("Read by the helper before every task")
                    .error(self.name_error.clone())
                    .textarea(Textarea::new(&self.brief)),
            )
    }
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `LabelledField::new` | label: `impl Into<SharedString>` | none | The visible label, given to the wired control as its name. |
| `description` | `impl Into<SharedString>` | none | Help text under the label, read as the control's description. |
| `error` | `Option<SharedString>` | `None` | The error text; marks the control invalid and replaces the hint in its description. |
| `Input::search` / `cleanable` | `bool` | `false` | A search field with a clear button while it holds text. |
| `Textarea` options | `TextareaState::auto_grow(min, max)` | fixed | A text area that grows between a number of lines. |
