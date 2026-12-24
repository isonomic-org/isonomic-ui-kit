# Scale bar

A line of a known length with what it stands for, such as "500 m", for a map,
a floor plan or a microscope picture.

## Usage

The owner works out a round distance and how many pixels it takes at the
present zoom, and gives both.

```rust
use isonomic_ui::component::scale_bar::ScaleBar;
use isonomic_ui::*;

fn scale(metres_per_pixel: f32) -> impl IntoElement {
    ScaleBar::new("scale", px(500. / metres_per_pixel), "500 m")
        .absolute()
        .bottom_2()
        .left_2()
}
```

## Notes

- The line is exactly as long as it is told. A longer name widens the surface
  around it, not the line.
- A length that is not a number, or shorter than a pixel, draws as one pixel.
- A screen reader hears it as "Scale: 500 m".
