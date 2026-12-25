# Wallet

Parts for a wallet in an app: an address with copy, an amount field, the sheet
that asks a person to approve a signature, and its fingerprint or face row.
They only show what the owner gives them: keys, balances, fees and the
system's fingerprint check stay with the owner.

## Address

```rust
use isonomic_ui::component::wallet::AddressChip;
use isonomic_ui::*;

fn address(address: SharedString) -> impl IntoElement {
    AddressChip::new("address", address)
}
```

- Shortened in the middle, "0x7c41e9…a4c2e0", with the whole address in a
  tooltip. `keep(head, tail)` sets how much of each end stays.
  `shorten_address` gives the same text for a label of your own.
- `full(true)` shows all of it in groups of four, "0x7c41 e9a2 d05b …", which
  can wrap. Use it wherever a person checks where money goes, such as the
  signing sheet: someone can make an address that shares a few characters at
  each end with another.
- The copy button copies the whole address. `copyable(false)` hides it and
  `on_copied` is called once it is on the clipboard.
- A screen reader hears "Address ending in C2E0", with the whole address as
  its description, and "Copy address".

## Amount

```rust
use isonomic_ui::component::{input::InputState, wallet::AmountField};
use isonomic_ui::*;

fn amount(state: &Entity<InputState>, error: Option<SharedString>) -> impl IntoElement {
    AmountField::new("amount", state)
        .unit("ETH")
        .available("0.4182 ETH")
        .error(error)
        .on_max(|_window, _cx| { /* fill in the most that can be sent */ })
}
```

- Read the text with `parse_amount(text, decimals)`: a whole number of the
  smallest unit, never rounded. The point is the decimal mark; commas or
  spaces may only group the whole part in threes, so "0,25" is refused, not
  read as 25. Turn a decimal comma into a point first where people write one.
  It also refuses an empty field, anything that is not a plain number, more
  places than the unit has, and more than 128 bits. `format_amount` writes
  one back.
- `error` puts the field in the danger colour and replaces "Available: …"
  with the text, read out as an alert.

## Fingerprint row

```rust
use isonomic_ui::component::wallet::{BiometricPrompt, BiometricState};
use isonomic_ui::*;

fn touch(state: BiometricState) -> impl IntoElement {
    BiometricPrompt::new("touch")
        .method("Touch ID")
        .state(state)
        .on_retry(|_window, _cx| { /* ask the system again */ })
        .fallback("Use password", |_window, _cx| { /* ask for the password */ })
}
```

- `Waiting` ("Use Touch ID to approve"), `Checking`, `Approved`, `Failed` and
  `Unavailable`. Without `method` it says "your fingerprint".
- "Try again" shows only after a failure; the fallback after a failure or
  when the check can't be made.
- The text is a status, so a screen reader says each new state.

## Signing sheet

```rust
use isonomic_ui::component::wallet::{AddressChip, BiometricPrompt, SigningSheet};
use isonomic_ui::*;

fn sheet(to: SharedString, busy: bool) -> impl IntoElement {
    SigningSheet::new("sign")
        .requester("Ledgerly")
        .title("Send 0.25 ETH")
        .description("To the account ending in 0E71, on the test network.")
        .row("To", AddressChip::new("to", to).full(true))
        .fee("Paid by the network")
        .prompt(BiometricPrompt::new("touch").method("Touch ID"))
        .approve_label("Send")
        .busy(busy)
        .on_cancel(|_window, _cx| { /* refuse */ })
        .on_approve(|_window, _cx| { /* ask for the fingerprint, then sign */ })
}
```

- The content only, 400 px wide: put it in a dialog or a window of its own.
  Draw it in the app that holds the keys, never in the one that asks, so a
  page can't imitate it.
- `warning` adds a warning above the buttons. `busy(true)` spins the approve
  button and turns both buttons off; `approve_disabled` turns off only
  approve.
- A screen reader hears a group named "Approve: Send 0.25 ETH" with the title
  as its heading.
