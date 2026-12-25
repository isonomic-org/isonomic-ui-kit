# Overlay caption

A small line of text over a picture, a map or a video, on a surface of its own
so that it reads whatever is under it. Use it for a title, a credit or a side's
name.

## Usage

```rust
use isonomic_ui::component::overlay_caption::OverlayCaption;
use isonomic_ui::*;

fn harbour() -> impl IntoElement {
    div()
        .relative()
        .child(img("images/harbour.png"))
        .child(
            OverlayCaption::new()
                .absolute()
                .bottom_2()
                .left_2()
                .child("Harbour, 1962"),
        )
}
```

## Long text

The caption wraps where its width ends. Set the width with `max_w`, and add
`truncate` to cut the text instead. The text takes any colour that reads on the
page's background, such as `look::ink::subtle` for a credit.

```rust
use isonomic_ui::component::look::ink;
use isonomic_ui::component::overlay_caption::OverlayCaption;
use isonomic_ui::*;

fn credit(cx: &App) -> impl IntoElement {
    OverlayCaption::new()
        .max_w(px(220.))
        .truncate()
        .text_color(ink::subtle(cx))
        .child("Survey data from the regional mapping office")
}
```

## Notes

- A press on the caption goes to what is under it. Wrap it in an element that
  blocks the mouse when it should not.
- For a distance on a map, use a scale bar, which sits on the same surface.
