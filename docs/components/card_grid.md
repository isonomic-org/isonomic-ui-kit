# Card grid

Use `CardGrid` to lay out cards in a resizable pane. The grid takes the
width its parent gives it. Each row grows to fit its tallest card, so the
page can scroll normally. Let each card fill its column.

```rust
use isonomic_ui::component::card_grid::CardGrid;
use isonomic_ui::*;

fn seasons() -> impl IntoElement {
    CardGrid::new()
        .min_column(px(240.))
        .max_columns(3)
        .children(["Spring", "Summer", "Autumn", "Winter"].map(|title| {
            div().w_full().child(title)
        }))
}
```

The defaults give up to three columns, a minimum of 240 px per card and
the theme's large gap (16 px). Set `.gap(px(12.))` to change both gaps.

| Pane width | Columns | Card width |
| --- | --- | --- |
| 960 px | 3 | about 309 px |
| 560 px | 2 | 272 px |
| 180 px | 1 | 180 px |

The last row keeps the same column widths even when it has only one card.
In a pane narrower than one minimum column, a single card takes the pane's
width. In a right-to-left layout the first card starts at the right.
