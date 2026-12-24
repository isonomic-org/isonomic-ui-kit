# Verification code field

A row of boxes for a one-time code, one digit in each. Typing fills the
next box, Backspace empties the last one, and pasting drops in every digit
from the clipboard while spaces and dashes are skipped. When every box is
full the field reports the code. While your app checks it the boxes lock;
a refused code shows its message in red and the boxes clear for another
try, and a resend link can count down before it opens.

## When to use

- Two-step sign-in, confirming an email address or a phone number, or
  approving a sensitive action with a code sent to the person.
- Any short numeric code people copy from a message: a single paste
  fills all the boxes.

## When not to use

- Codes longer than about eight characters, or codes with letters: a plain
  text input is simpler to check and fix.
- Secrets such as passwords or PINs: every digit stays visible in its box.

## Usage

The field is a view. Create it with the number of digits, keep the entity
and render it as a child. Subscribe to `CodeEvent`: on `Complete`, lock the
boxes with `set_checking(true)` and check the code; if it is refused, call
`set_error` with a message, which also clears the boxes and unlocks them.
`Resend` comes from the resend link.

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::verification_code_field::{CodeEvent, VerificationCodeField};

struct ConfirmPhone {
    code: Entity<VerificationCodeField>,
    tries_left: u32,
    confirmed: bool,
    _events: Subscription,
}

fn code_is_right(code: &str) -> bool {
    code == "507913"
}

impl ConfirmPhone {
    fn new(cx: &mut Context<Self>) -> Self {
        let code = cx.new(|cx| {
            let mut field = VerificationCodeField::new(6, cx).groups(vec![3, 3]);
            field.set_resend_in(Some(45), cx);
            field
        });
        let events = cx.subscribe(&code, |this, field, event: &CodeEvent, cx| {
            match event {
                CodeEvent::Complete(entered) => {
                    field.update(cx, |field, cx| field.set_checking(true, cx));
                    if code_is_right(entered) {
                        this.confirmed = true;
                        field.update(cx, |field, cx| field.set_checking(false, cx));
                    } else {
                        this.tries_left = this.tries_left.saturating_sub(1);
                        let message = format!("Wrong code, {} tries left.", this.tries_left);
                        field.update(cx, |field, cx| field.set_error(Some(message.into()), cx));
                    }
                }
                CodeEvent::Resend => {
                    // Ask your server for a new code, then restart the countdown.
                    field.update(cx, |field, cx| field.set_resend_in(Some(45), cx));
                }
            }
            cx.notify();
        });
        Self {
            code,
            tries_left: 3,
            confirmed: false,
            _events: events,
        }
    }
}

impl Render for ConfirmPhone {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child("Enter the code we texted you.")
            .child(self.code.clone())
            .child(if self.confirmed {
                "Phone confirmed."
            } else {
                ""
            })
    }
}
```

The resend link does not count by itself: call `set_resend_in` again
every second with the seconds left, from a timer on your view. At `0` it
becomes a link that reads "Resend code".

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::verification_code_field::VerificationCodeField;

fn count_down(field: &Entity<VerificationCodeField>, from: u32, cx: &mut App) -> Task<()> {
    // A weak handle lets the countdown stop once the field is gone.
    let field = field.downgrade();
    cx.spawn(async move |cx: &mut AsyncApp| {
        for left in (0..from).rev() {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let updated = field.update(cx, |field, cx| field.set_resend_in(Some(left), cx));
            if updated.is_err() {
                break;
            }
        }
    })
}
```

To put the cursor in the boxes as soon as they are shown, focus the field:
it is `Focusable`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::verification_code_field::VerificationCodeField;

fn focus_code(field: &Entity<VerificationCodeField>, window: &mut Window, cx: &mut App) {
    field.focus_handle(cx).focus(window, cx);
}
```

## API Reference

### VerificationCodeField

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(usize, &mut Context<Self>)` | none | Boxes for a code of that many digits, at least one. |
| `groups` | `Vec<usize>` | one group | Splits the boxes, such as `vec![3, 3]`, with a short dash between groups; ignored unless the sizes add up to the length. |
| `heading` | `impl Into<SharedString>` | none | A heading over the boxes, which then sit on a card. |
| `sent_to` | `impl Into<SharedString>` | none | The address the code went to, named under the heading. |
| `icon` | `impl Into<Icon>` | an envelope | An icon above the heading. |
| `footer` | `impl Into<SharedString>` | none | A quiet line under everything. |
| `code` | returns `&str` | empty | The digits typed so far. |
| `set_code` | `(&str, cx)` | empty | Fills the boxes, such as from a message the app read. |
| `set_checking` | `bool` | `false` | Locks and dims the boxes and shows "Checking…" under them. |
| `set_error` | `Option<SharedString>` | `None` | Shows the message in red under red boxes and clears the digits; `None` removes it. Typing again also removes it. |
| `set_resend_in` | `Option<u32>` | `None` | Shows the resend line with the seconds left, such as "Resend in 0:45"; `Some(0)` makes it a link, `None` hides it. |
| `CodeEvent::Complete` | `String` | none | Every box is full; carries the code. |
| `CodeEvent::Resend` | event | none | The resend link was pressed; the boxes clear. |
| `focus_handle` | `FocusHandle` | none | From `Focusable`, to focus the field. |

Two helpers are public for tests: `accept_digits` keeps only digits up to
the length, and `resend_label` writes the resend line for a number of
seconds.

Source: [`verification_code_field.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/verification_code_field.rs)

## Keyboard interactions

| Key | Action |
| --- | --- |
| `0`–`9` | Fills the next empty box |
| `Backspace` | Empties the last filled box |
| `Ctrl-V` / `Cmd-V` | Pastes a whole code; anything but digits is skipped |
| `Esc` | Clears every box |

## Accessibility

- The boxes are one text input for screen readers, named with how far it
  is filled, such as "Verification code, 4 of 6 digits", rather than six
  separate fields.
- A refused code is shown in words with an alert icon, not only by the red
  edges.
- Clicking anywhere on the boxes focuses the field.

## Motion

- The box that takes the next digit gets a thicker edge in the focus
  colour while the field has focus.
- Checking dims the boxes; nothing slides, shakes or fades.

## Responsive behavior

- Each box is 40 px square; six boxes with a group dash need about 290 px.
- Colours come from the theme, so dark mode follows the app.

## Related

- [Combobox](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/combobox.rs): pick one or more options from a searchable list.
- [Segmented switcher](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/segmented_switcher.rs): switch between a few options.
- [Button](https://github.com/isonomic-org/isonomic-ui-kit/tree/main/crates/component/src/button): the kit's buttons.
- [Notification](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/notification.rs): a short message from anywhere in the app.
