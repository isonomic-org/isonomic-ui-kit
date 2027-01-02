# Grid background

A fine grid of lines that drifts slowly behind your content and thins out
toward the edges. The first time it shows, a circle grows from the centre
to uncover it.

## When to use

- Hero areas and feature headers that want a calm, technical backdrop.
- Empty states and panels that look too bare on a flat background.

## When not to use

- Behind dense text or tables, where the lines fight with what people are
  reading.
- More than once on a screen: one moving backdrop per view is plenty.

## Usage

Give the grid an id, which keeps its drift and reveal steady across frames,
a size, and the content to show over it. Styles such as a background, a
border or rounded corners go on the grid's own box.

```rust
use isonomic_ui::component::{ActiveTheme as _, v_flex};
use isonomic_ui::*;
use isonomic_ui_extra::grid_background::{GridBackground, GridDrift};

fn welcome_banner(cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    GridBackground::new("welcome-grid")
        .cell(40.)
        .drift(GridDrift::Right)
        .h(px(280.))
        .rounded(theme.radius_lg)
        .bg(theme.background)
        .child(
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_2xl()
                .child("Your workspace is ready"),
        )
}
```

## API reference

### GridBackground

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `GridBackground::new` | `impl Into<ElementId>` | none | Creates the grid; the id keys the clock behind its drift and reveal. |
| `child` / `children` | `impl IntoElement` | none | Content drawn above the grid, from `ParentElement`. |
| `cell` | `f32` | `48.` | Size of one cell in pixels; at least 4. |
| `color` | `impl Into<Hsla>` | black or white at 7% | Colour of the lines. |
| `speed` | `f32` | `3.` | Seconds the grid takes to drift one cell; `0.` keeps it still. |
| `drift` | `GridDrift` | `Diagonal` | Which way it drifts: `Up`, `Down`, `Left`, `Right`, or `Diagonal` from the top right toward the bottom left. |
| `reveal` | `bool` | `true` | On first show, a widening disc from the middle uncovers the grid. |
| `fade` | `f32` | `0.7` | How far out the lines fade, as a share of the distance from the centre to the corners. |

The grid implements `Styled`: give it a height, or let its content size
it. The module also exports `edge_fade` and `first_line`, the functions
behind the fade and the drift.

## Accessibility

- The grid is only drawn: it has no role, takes no focus and is not read
  out.
- Content is drawn on a layer over the lines and keeps all its pointer and
  keyboard behaviour.

## Motion

- Each loop shifts the lines by a single cell, which keeps the drift
  seamless.
- The reveal grows a circle from the centre once, over 1.6 seconds,
  when the grid first renders.
- Under the system's reduced-motion setting, the grid holds still and
  shows at once with no reveal.

## Responsive behavior

- The grid fills its box at any size, and the fade follows the box's
  shape.
- The central 20% stays at full line opacity. Lines fade linearly to the
  chosen radius. A radius of 20% or less gives the centre a hard edge.
- The reveal softens over 12% of the distance from the centre to a corner.
- Default lines are black in light mode and white in dark mode, both at
  7% opacity. An explicit line colour takes precedence.
