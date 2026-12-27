# Content panel

The white sheet a desktop window's content sits on, under its top bar. It
sits 8 px in from the window's sides and foot, over the window's grey, with a
1 px border and radius 12, and clips what it holds to its corners.

## Usage

```rust
use isonomic_ui::component::{TitleBar, content_panel::ContentPanel, v_flex};
use isonomic_ui::*;

fn window(content: impl IntoElement) -> impl IntoElement {
    v_flex()
        .size_full()
        .child(TitleBar::new())
        .child(ContentPanel::new().child(content))
}
```

`top_inset(true)` keeps the 8 px at the top as well, for a panel with no
bar above it. `CONTENT_PANEL_INSET` and `CONTENT_PANEL_RADIUS` give the two
values for parts that line up with the panel.
