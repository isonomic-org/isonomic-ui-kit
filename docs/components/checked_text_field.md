# Checked text field

A single-line field with its label, hint and error message built in. It
checks what is typed against a few simple rules and only speaks up once the
person has left the field, so nobody is scolded halfway through typing.

## When to use

- Form fields whose value has a known shape: email addresses, web addresses,
  account numbers, names with a length limit
- Sign-up, onboarding and settings screens, where every field should explain
  its own mistakes in the same way

## When not to use

- Text that spans several lines: reach for a multi-line input instead
- A choice from a fixed set of values: a select or combobox fits better
- Short one-time codes: the verification code field handles typing and
  pasting them

## Usage

The field is a view: create it with `cx.new`, hand it a label and the
`FieldRules` it enforces, and render the entity as a child. Call `check_now`
when the form is submitted to show every message at once.

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::checked_text_field::{CheckedTextField, FieldRules, ValueShape};

struct SignupForm {
    team: Entity<CheckedTextField>,
    contact: Entity<CheckedTextField>,
}

impl SignupForm {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let team = cx.new(|cx| {
            let rules = FieldRules {
                required: true,
                max_len: Some(24),
                ..FieldRules::default()
            };
            CheckedTextField::new("Team name", rules, window, cx)
                .placeholder("Late shift", window, cx)
                .hint("Shown on every shared board.")
        });
        let contact = cx.new(|cx| {
            let rules = FieldRules {
                required: true,
                shape: ValueShape::Email,
                ..FieldRules::default()
            };
            CheckedTextField::new("Contact email", rules, window, cx)
        });
        Self { team, contact }
    }
}

impl Render for SignupForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .w_full()
            .gap_4()
            .child(self.team.clone())
            .child(self.contact.clone())
            .child(
                Button::new("create-team")
                    .primary()
                    .label("Create team")
                    .on_click(cx.listener(|this, _, _, cx| {
                        let team_ok = this.team.update(cx, |field, cx| field.check_now(cx));
                        let contact_ok = this.contact.update(cx, |field, cx| field.check_now(cx));
                        if team_ok && contact_ok {
                            println!("team created");
                        }
                    })),
            )
    }
}
```

## API Reference

### [`CheckedTextField`]

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `CheckedTextField::new` | `(label, FieldRules, &mut Window, &mut Context<Self>)` | none | Creates the field with the label shown above it and the rules it checks. |
| `hint` | `impl Into<SharedString>` | none | A muted line under the field; an error message replaces it while there is one. |
| `placeholder` | `(impl Into<SharedString>, &mut Window, &mut Context<Self>)` | none | Text shown inside the field while it is empty. |
| `value` | `&App -> SharedString` | `""` | Reads the current text. |
| `is_valid` | `&App -> bool` | none | Whether the current text follows every rule, without showing anything. |
| `check_now` | `&mut Context<Self> -> bool` | none | Marks the field as visited, shows any message and returns whether the value is valid. |
| `focus_handle` | `&App -> FocusHandle` | none | The field is `Focusable`, so a form can move focus into it. |

[`CheckedTextField`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/checked_text_field.rs

## More props

### FieldRules

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `required` | `bool` | `false` | An empty value is an error; the label gains a red asterisk. |
| `min_len` | `Option<usize>` | `None` | Fewest characters allowed once something is typed. |
| `max_len` | `Option<usize>` | `None` | Most characters allowed; also shows a running count such as `7/24` beside the label. |
| `shape` | `ValueShape` | `ValueShape::Any` | `Any`, `Email`, `WebAddress` (starting with `http://` or `https://`) or `Digits`. |

The same rules can be checked outside the view with `check_value`, which
returns the message of the first rule a value breaks:

```rust
use isonomic_ui_extra::checked_text_field::{FieldRules, ValueShape, check_value};

fn postcode_problem(input: &str) -> Option<String> {
    let rules = FieldRules {
        required: true,
        min_len: Some(5),
        max_len: Some(5),
        shape: ValueShape::Digits,
    };
    check_value(input, &rules)
}
```

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves focus into the field, and leaving it with `Tab` starts the checking |
| `Shift` + `Tab` | Moves focus back to the previous control, also counting as leaving the field |

## Accessibility

- The input carries the label as its accessible name, with "(required)"
  added when the value is required
- The error appears as text under the field together with an alert icon, so
  it never relies on colour alone
- A valid value shows a check mark inside the field, next to the text
- Surrounding whitespace is ignored by the rules, so a stray space does not
  turn a correct value into an error

## Motion

- Nothing moves while the person types for the first time
- After the first visit, each change is checked straight away, so fixing a
  mistake removes its message on the very next keystroke
- The error message takes the place of the hint, so the content below keeps
  its position

## Feedback states

- Before the first visit: only the label, the hint and the field
- After a visit with a problem: a red border and the first broken rule in
  red under the field
- After a visit with a good, non-empty value: a green check inside the field
  and the hint back under it

## Responsive behavior

- The field fills the width it is given; set a width on the parent to make a
  narrower form
- Colours come from the active theme (`cx.theme()`): the hint uses the muted
  foreground, the error the danger colour and the check the success colour,
  so light and dark themes both work without changes

## Related

- [`Input`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/input):
  the plain field the checked field is built on
- [`VerificationCodeField`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/verification_code_field.rs):
  for one-time codes
- [`Combobox`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/combobox.rs):
  for picking one or several values from a searchable list
- [`StepFormWizard`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/step_form_wizard.rs):
  for forms split into several steps
