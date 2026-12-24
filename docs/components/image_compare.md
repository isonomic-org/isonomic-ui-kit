# Image compare

Two pictures in one frame with a line to drag between them, for a before and an
after. The first picture shows before the line and the second after it, both in
the same place, so what changed stands out as the line moves.

## Usage

```rust
use isonomic_ui::component::image_compare::ImageCompare;
use isonomic_ui::*;

struct Edited;

impl Render for Edited {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        ImageCompare::new(
            "edited",
            ("images/harbour.png", "The harbour as it was"),
            ("images/harbour-edited.png", "The harbour with a clear sky"),
        )
        .labels("Before", "After")
        .ratio(16. / 9.)
    }
}
```

## Shape

The frame is as wide as its container and has the shape of the first picture.
Give the shape with `ratio` when you know it: the frame is otherwise square
until the first picture is loaded. Both pictures fill the frame and are cropped
if their shape differs, so use two pictures of the same shape for their details
to line up. A height set on it, such as with `h`, wins over the shape.

Pictures are read and decoded away from the window's thread. A picture that
cannot be opened leaves its side empty, with an icon.

## Mouse and keyboard

Press anywhere to bring the line there, or drag. A finger that starts on the
pictures moves the line and does not scroll the page.

| Press this | To |
|---|---|
| Arrow keys | Move the line a hundredth of the width |
| Page Up and Page Down | Move it a tenth |
| Home and End | Show all of the second or all of the first picture |

In a layout that reads from right to left the first picture is on the right.

## Options

| Method | What it does |
|---|---|
| `labels` | Words over the corners of the two pictures. |
| `ratio` | How many times as wide as high the frame is. |
| `default_position` | Where the line starts, from 0 to 1. Default the middle. |
| `on_change` | Called with where the line is, from 0 to 1, when it is moved. |
| `accessibility_label` | Names the control for screen readers. |

## Accessibility

It is a slider from 0 to 100, named after the descriptions of both pictures
unless you give it another name.
