# Page heading

Place a `PageHeading` at the start of a page's scrolling content. It gives
the page a 24/32 semibold heading and 24 px of space above and on both
sides. The title shortens to leave room for the trailing action. Screen
readers get the full title as a level-one heading.

```rust
use isonomic_ui::component::{button::Button, input::{Input, InputState}, page_heading::PageHeading};
use isonomic_ui::*;

fn projects(search: &Entity<InputState>) -> impl IntoElement {
    PageHeading::new("projects-heading", "Projects")
        .trailing(Button::new("add").label("New project"))
        .child(Input::new(search))
        .child(Button::new("sort").label("Sort"))
}
```

Children sit in a row 16 px below the title, with 8 px between controls.
They wrap as space runs out. Leave the children out to omit the row and
its spacing. Both rows follow the reading direction.

Use `heading_level(2)` for a page nested under a higher-level heading.
When the page already supplies its own insets, set `.px_0().pt_0()`.
