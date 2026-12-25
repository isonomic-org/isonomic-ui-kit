# QR code

A code another device scans, such as a phone wallet scanning a pairing link.

## Usage

```rust
use isonomic_ui::component::{copy_button::CopyButton, h_flex, qr_code::QrCode};
use isonomic_ui::*;

fn pairing(link: SharedString) -> impl IntoElement {
    h_flex()
        .gap_4()
        .child(QrCode::new("pairing", link.clone()).size(px(200.)))
        .child(CopyButton::new("copy-link").value(link).label("Copy link"))
}
```

When the code runs out, cover it so it can't be scanned by mistake:

```rust
use isonomic_ui::component::{button::{Button, ButtonVariants as _}, qr_code::QrCode};
use isonomic_ui::*;

fn expired(link: SharedString) -> impl IntoElement {
    QrCode::new("pairing", link)
        .cover(Button::new("again").primary().label("New code"))
}
```

## Notes

- It is always dark on a white tile, in light and dark themes alike, because
  many readers can't read a code the other way round.
- `size` is the side of the tile, the four-square quiet zone included. Each
  square is a whole number of device pixels and the code is centred in what
  is left.
- `error_correction` sets how much can be lost and still be read: `Low`,
  `Medium` (the default), `Quartile` or `High`. More makes a denser code.
- Text too long for any QR code shows "Too long for a QR code" in place of
  the code. `QrModules::encode` returns `None` for it, so an owner can check
  first.
- A screen reader hears it as a picture named "QR code", or the
  `accessibility_label` given; text too long for a code is named "Too long
  for a QR code". No one can read a code by ear, so put the same text beside
  it as a "Copy link" button.
- `cover` fades the code and puts its element in the middle on a small card
  in the theme's colours, so it reads in dark themes too. While covered the
  code is a group, not a picture, so a screen reader reaches the cover's
  buttons, which stay clickable.
