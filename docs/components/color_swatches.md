# Color swatches

A row of colors to choose one from, such as the fill of a shape. For any color
at all, use a color picker.

## Usage

The owner keeps which color is chosen, and gives each one a name for its tooltip
and for screen readers.

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::component::color_swatches::{ColorSwatches, Swatch};
use isonomic_ui::*;

struct Fill {
    chosen: Option<usize>,
}

impl Render for Fill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        ColorSwatches::new("fill")
            .accessibility_label("Fill")
            .child(Swatch::none("None"))
            .child(Swatch::new("Blue", theme.info))
            .child(Swatch::new("Red", theme.danger))
            .selected_index(self.chosen)
            .on_click(cx.listener(|fill, index: &usize, _, cx| {
                fill.chosen = Some(*index);
                cx.notify();
            }))
    }
}
```

## Swatches

| Method | What it draws |
| --- | --- |
| `Swatch::new(name, color)` | A dot of the color, with a hairline edge |
| `Swatch::none(name)` | An empty dot with a line across it |
| `edge(color)` | Another color for the dot's edge |
| `outline()` | The color as a thick ring, for the color of an outline |

`selected_index(None)` rings none of them, such as when what is selected has
several colors. `disabled(true)` fades the row and ignores presses.

## Keyboard

`Tab` stops at the row once, on the chosen color. The arrow keys, `Home` and
`End` move the choice along the row, and `on_click` runs for each step.
