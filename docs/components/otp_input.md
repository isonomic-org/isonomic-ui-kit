# OtpInput

An input for one-time codes, drawn as a row of single-digit cells. It suits
verification codes sent by text message, codes from an authenticator app,
PINs and any other short numeric code that is typed digit by digit.

## Import

```rust
use isonomic_ui::component::input::{OtpEvent, OtpInput, OtpState};
use isonomic_ui::component::{Disableable as _, Sizable as _, button::Button, v_flex};
use isonomic_ui::prelude::FluentBuilder as _;
use isonomic_ui::*;
```

## Usage

The code lives in an `OtpState` entity created with the number of digits.
Create it once, in a view's constructor, and draw it with `OtpInput`.

### Basic OTP Input

```rust
use isonomic_ui::component::input::{OtpInput, OtpState};
use isonomic_ui::*;

struct SignInCode {
    code: Entity<OtpState>,
}

impl SignInCode {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            code: cx.new(|cx| OtpState::new(6, window, cx)),
        }
    }
}

impl Render for SignInCode {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        OtpInput::new(&self.code)
    }
}
```

### With Default Value

```rust
use isonomic_ui::component::input::OtpState;
use isonomic_ui::*;

fn prefilled(window: &mut Window, cx: &mut App) -> Entity<OtpState> {
    cx.new(|cx| OtpState::new(6, window, cx).default_value("482019"))
}
```

### Masked OTP Input

A masked state draws an asterisk icon in each filled cell instead of the digit.

```rust
use isonomic_ui::component::input::OtpState;
use isonomic_ui::*;

fn hidden_digits(window: &mut Window, cx: &mut App) -> Entity<OtpState> {
    cx.new(|cx| OtpState::new(6, window, cx).masked(true))
}
```

### Different Sizes

The cells take the kit's shared sizes through `Sizable`, or an exact cell
size in pixels.

```rust
use isonomic_ui::component::input::{OtpInput, OtpState};
use isonomic_ui::component::{Sizable as _, v_flex};
use isonomic_ui::*;

fn sizes(code: &Entity<OtpState>) -> impl IntoElement {
    v_flex()
        .gap_3()
        .child(OtpInput::new(code).small())
        .child(OtpInput::new(code))
        .child(OtpInput::new(code).large())
        .child(OtpInput::new(code).with_size(px(52.)))
}
```

### Grouped Layout

`groups` splits the cells into that many runs with a short dash between them. Two
groups is the default; the count never exceeds the number of digits.

```rust
use isonomic_ui::component::input::{OtpInput, OtpState};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

fn groupings(code: &Entity<OtpState>) -> impl IntoElement {
    v_flex()
        .gap_3()
        .child(OtpInput::new(code).groups(1))
        .child(OtpInput::new(code).groups(2))
        .child(OtpInput::new(code).groups(3))
}
```

### Disabled State

```rust
use isonomic_ui::component::Disableable as _;
use isonomic_ui::component::input::{OtpInput, OtpState};
use isonomic_ui::*;

fn locked(code: &Entity<OtpState>) -> impl IntoElement {
    OtpInput::new(code).disabled(true)
}
```

### Different Length Codes

```rust
use isonomic_ui::component::input::{OtpInput, OtpState};
use isonomic_ui::*;

struct Codes {
    pin: Entity<OtpState>,
    text_message: Entity<OtpState>,
    authenticator: Entity<OtpState>,
}

impl Codes {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            pin: cx.new(|cx| OtpState::new(4, window, cx)),
            text_message: cx.new(|cx| OtpState::new(6, window, cx)),
            authenticator: cx.new(|cx| OtpState::new(8, window, cx)),
        }
    }

    fn pin_field(&self) -> impl IntoElement {
        OtpInput::new(&self.pin).groups(1)
    }

    fn text_message_field(&self) -> impl IntoElement {
        OtpInput::new(&self.text_message)
    }

    fn authenticator_field(&self) -> impl IntoElement {
        OtpInput::new(&self.authenticator).groups(2)
    }
}
```

### Handle OTP Events

The state emits an `OtpEvent`. Keep the `Subscription` from `cx.subscribe`
in the view: dropping it ends the subscription at once.

```rust
use isonomic_ui::component::input::{OtpEvent, OtpInput, OtpState};
use isonomic_ui::*;

struct ConfirmEmail {
    code: Entity<OtpState>,
    typed: usize,
    _events: Subscription,
}

impl ConfirmEmail {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let code = cx.new(|cx| OtpState::new(6, window, cx));
        let _events = cx.subscribe(&code, |this, code, event: &OtpEvent, cx| match event {
            OtpEvent::Change => {
                this.typed = code.read(cx).value().len();
                cx.notify();
            }
            OtpEvent::Complete => {
                let entered = code.read(cx).value().clone();
                this.confirm(entered, cx);
            }
            OtpEvent::Focus | OtpEvent::Blur => {}
        });
        Self {
            code,
            typed: 0,
            _events,
        }
    }

    fn confirm(&mut self, entered: SharedString, cx: &mut Context<Self>) {
        println!("checking {entered}");
        cx.notify();
    }
}

impl Render for ConfirmEmail {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        OtpInput::new(&self.code)
    }
}
```

### Programmatic Control

```rust
use isonomic_ui::component::input::OtpState;
use isonomic_ui::*;

fn fill_from_clipboard(code: &Entity<OtpState>, text: String, window: &mut Window, cx: &mut App) {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    code.update(cx, |state, cx| {
        state.set_value(digits, window, cx);
        state.set_masked(false, window, cx);
        state.focus(window, cx);
    });
}

fn current(code: &Entity<OtpState>, cx: &App) -> String {
    code.read(cx).value().to_string()
}
```

Clone the value out, as `current` does, before using `cx` mutably again.

## API Reference

### OtpState

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(usize, &mut Window, &mut Context<Self>)` | none | A state for a code of that many digits. |
| `default_value` | `impl Into<SharedString>` | empty | The starting value. |
| `masked` | `bool` | `false` | Draws an asterisk in each filled cell instead of the digit. |
| `set_value` | `(impl Into<SharedString>, window, cx)` | none | Replaces the value. |
| `value` | returns `&SharedString` | empty | The digits typed so far. |
| `len` / `is_empty` | returns `usize` / `bool` | none | Length of the value, and whether it is empty. |
| `is_masked` / `set_masked` | `bool` | `false` | Reads or changes masking. |
| `focus` | `(window, cx)` | none | Moves keyboard focus to the input. |
| `focus_handle` | returns `FocusHandle` | none | The input's focus handle, from `Focusable`. |

### OtpInput

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `&Entity<OtpState>` | none | Draws the state. |
| `groups` | `usize` | `2` | Number of runs the cells are split into. |
| `disabled` | `bool` | `false` | Dims the cells, ignores input, leaves the Tab order and reports the field disabled to assistive technology. |
| `accessibility_label` | `impl Into<SharedString>` | the form field's label | The name of the code field, read with its typed digits; a masked code is a password field that never reads them. |
| `small` / `large` | none | medium | The kit's shared sizes. |
| `with_size` | `impl Into<Size>` | medium | A shared size or an exact cell size in pixels. |
| `focus_ring` | `bool` | `true` | Shows the focus ring, from `FocusableExt`. |

### OtpEvent

| Event | Description |
| --- | --- |
| `Change` | Sent after every accepted edit. |
| `Complete` | Sent when the last digit is typed. |
| `Focus` | The input gained focus. |
| `Blur` | The input lost focus. |

## Examples

### SMS Verification

```rust
use isonomic_ui::component::input::{OtpEvent, OtpInput, OtpState};
use isonomic_ui::component::v_flex;
use isonomic_ui::prelude::FluentBuilder as _;
use isonomic_ui::*;

struct PhoneCheck {
    code: Entity<OtpState>,
    phone: SharedString,
    checking: bool,
    _events: Subscription,
}

impl PhoneCheck {
    fn new(phone: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let code = cx.new(|cx| OtpState::new(6, window, cx));
        let _events = cx.subscribe(&code, |this, _, event: &OtpEvent, cx| {
            if matches!(event, OtpEvent::Complete) {
                this.checking = true;
                cx.notify();
            }
        });
        Self {
            code,
            phone,
            checking: false,
            _events,
        }
    }
}

impl Render for PhoneCheck {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_3()
            .child(format!("We texted a code to {}.", self.phone))
            .child(OtpInput::new(&self.code))
            .when(self.checking, |this| this.child("Checking the code..."))
    }
}
```

### Two-Factor Authentication

A button switches between showing and hiding the digits.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::input::{OtpInput, OtpState};
use isonomic_ui::component::v_flex;
use isonomic_ui::*;

struct SecondFactor {
    code: Entity<OtpState>,
}

impl SecondFactor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            code: cx.new(|cx| OtpState::new(6, window, cx).masked(true)),
        }
    }
}

impl Render for SecondFactor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hidden = self.code.read(cx).is_masked();
        v_flex()
            .gap_3()
            .child("Type the code from your authenticator app")
            .child(OtpInput::new(&self.code))
            .child(
                Button::new("reveal-code")
                    .label(if hidden { "Show digits" } else { "Hide digits" })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.code.update(cx, |state, cx| {
                            let masked = state.is_masked();
                            state.set_masked(!masked, window, cx);
                        });
                    })),
            )
    }
}
```

### PIN Entry

A wrong PIN clears the cells; after three misses the input is locked.

```rust
use isonomic_ui::component::Disableable as _;
use isonomic_ui::component::input::{OtpEvent, OtpInput, OtpState};
use isonomic_ui::component::v_flex;
use isonomic_ui::prelude::FluentBuilder as _;
use isonomic_ui::*;

const TRIES: usize = 3;

struct Unlock {
    pin: Entity<OtpState>,
    misses: usize,
    _events: Subscription,
}

impl Unlock {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let pin = cx.new(|cx| OtpState::new(4, window, cx).masked(true));
        let _events = cx.subscribe_in(&pin, window, |this, pin, event: &OtpEvent, window, cx| {
            if !matches!(event, OtpEvent::Complete) {
                return;
            }
            if pin.read(cx).value().as_ref() != "0000" {
                this.misses += 1;
                pin.update(cx, |state, cx| state.set_value("", window, cx));
            }
            cx.notify();
        });
        Self {
            pin,
            misses: 0,
            _events,
        }
    }
}

impl Render for Unlock {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let locked = self.misses >= TRIES;
        v_flex()
            .gap_3()
            .child("Enter your PIN")
            .child(OtpInput::new(&self.pin).groups(1).disabled(locked))
            .when(locked, |this| this.child("Locked. Try again in an hour."))
            .when(self.misses > 0 && !locked, |this| {
                this.child(format!("Wrong PIN, {} tries left.", TRIES - self.misses))
            })
    }
}
```

## Behavior

### Input Handling

- **Digits only**: anything that is not a digit is ignored. Full-width
  digits are accepted and stored as plain ones
- **Next cell**: each digit fills the next empty cell
- **Backspace**: removes the last digit
- **Length limit**: once every cell is full, further digits are ignored
- **Completion**: typing the last digit sends `Complete`

`OtpState` sends:

- `Change` after every accepted edit
- `Complete` when the last digit is typed
- `Focus` and `Blur` as keyboard focus arrives and leaves

### Visual Feedback

- **Focus**: the cell being typed into is outlined and shows a blinking
  cursor
- **Masking**: filled cells show an asterisk icon instead of the digit
- **Grouping**: a short dash separates the runs of cells, which makes long codes
  easier to read back
- **Disabled**: the cells are dimmed and take no input

### Keyboard Navigation

- **Tab**: moves focus to the next control. All the cells share one focus
  target
- **Shift+Tab**: moves focus to the previous control
- **Backspace**: deletes the last digit
- **Arrow keys and Delete**: not handled by the input

## Common Patterns

### Auto-Submit on Complete

```rust
use isonomic_ui::component::input::{OtpEvent, OtpState};
use isonomic_ui::*;

struct Checkout {
    code: Entity<OtpState>,
    submitted: Option<SharedString>,
    _events: Subscription,
}

impl Checkout {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let code = cx.new(|cx| OtpState::new(6, window, cx));
        let _events = cx.subscribe(&code, |this, code, event: &OtpEvent, cx| {
            if let OtpEvent::Complete = event {
                this.submitted = Some(code.read(cx).value().clone());
                cx.notify();
            }
        });
        Self {
            code,
            submitted: None,
            _events,
        }
    }
}
```

### Clear on Focus

When the callback needs the window, use `subscribe_in`:

```rust
use isonomic_ui::component::input::{OtpEvent, OtpState};
use isonomic_ui::*;

fn clear_on_focus(code: &Entity<OtpState>, window: &mut Window, cx: &mut App) -> Subscription {
    window.subscribe(code, cx, |code, event: &OtpEvent, window, cx| {
        if let OtpEvent::Focus = event {
            code.update(cx, |state, cx| state.set_value("", window, cx));
        }
    })
}
```

### Resend Code Timer

Start a timer task when a code is sent and allow a new one when it ends.

```rust
use std::time::Duration;

use isonomic_ui::component::button::Button;
use isonomic_ui::component::input::{OtpInput, OtpState};
use isonomic_ui::component::{Disableable as _, v_flex};
use isonomic_ui::*;

struct ResendableCode {
    code: Entity<OtpState>,
    can_resend: bool,
    _cooldown: Option<Task<()>>,
}

impl ResendableCode {
    fn send_code(&mut self, cx: &mut Context<Self>) {
        self.can_resend = false;
        self._cooldown = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(30))
                .await;
            _ = this.update(cx, |this, cx| {
                this.can_resend = true;
                cx.notify();
            });
        }));
    }
}

impl Render for ResendableCode {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex().gap_3().child(OtpInput::new(&self.code)).child(
            Button::new("resend")
                .label("Send a new code")
                .disabled(!self.can_resend)
                .on_click(cx.listener(|this, _, _, cx| this.send_code(cx))),
        )
    }
}
```
