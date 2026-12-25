# Image wall

Pictures of mixed shapes in rows that fill the width. Every picture keeps its
own shape and the pictures keep their order, so it suits photos, search results
and anything made in several sizes. For equal tiles, use the image grid.

## Usage

```rust
use isonomic_ui::component::image_wall::{ImageWall, ImageWallItem};
use isonomic_ui::*;

struct Results {
    items: std::rc::Rc<[ImageWallItem]>,
    scroll_handle: ScrollHandle,
}

impl Results {
    fn new() -> Self {
        Self {
            items: vec![
                ImageWallItem::image("images/harbour.png", "Boats in a harbour")
                    .dimensions(1600., 900.),
                ImageWallItem::image("images/pines.png", "Pines under snow")
                    .dimensions(900., 1200.),
            ]
            .into(),
            scroll_handle: ScrollHandle::new(),
        }
    }
}

impl Render for Results {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("results")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll_handle)
            .child(
                ImageWall::new("wall")
                    .items(self.items.clone())
                    .track_scroll(&self.scroll_handle)
                    .accessibility_label("Results")
                    .on_click(|ix, _, _| println!("picture {ix}")),
            )
    }
}
```

## Shapes

Rows are kept close to `row_height`, each made a little higher or lower so that
it is exactly as wide as the wall. The last row keeps the height asked for when
there are too few pictures to fill it. A picture more than four times as wide as
it is high, or less than two fifths, is cropped.

Give a picture's width and height with `dimensions` when you know them. Without
them its tile is square until the picture is loaded, and the rows then move. An
`ImageSource::Custom`, which loads itself, stays square without them.

`ImageWallItem::element` makes a tile of anything else, such as a clip or a
file.

## Long walls

The wall is as high as its rows, so put a long one in a container that scrolls.
Only the tiles near the part that shows are drawn, and only their pictures are
in memory, scaled down to about the size they show at. Pictures are read and
decoded away from the window's thread. A picture you pass in already decoded is
drawn from its full size and stays yours to free.

Pass the container's handle to `track_scroll` so that the keyboard brings tiles
into view, and keep the items in an `Rc<[ImageWallItem]>` so that drawing
again does not copy them.

## Keyboard

With `on_click` the tiles are buttons and the wall is one tab stop.

| Press this | To |
|---|---|
| Arrow keys | Move to the tile on that side |
| Home and End | Go to the first or the last tile |
| Enter or Space | Press the tile |

## Options

| Method | What it does |
|---|---|
| `ImageWallItem::image` | A picture, with a description of it. |
| `ImageWallItem::element` | Any element, with its ratio and a description. |
| `ImageWallItem::dimensions` | The picture's width and height. |
| `items` | The tiles. |
| `row_height` | The height rows are kept close to. Default 200 pixels. |
| `on_click` | Called with a tile's index when it is pressed. |
| `track_scroll` | The handle of the container it scrolls in. |
| `accessibility_label` | Names the wall for screen readers. |

## Accessibility

The wall is a list. Each tile has its description and its place in the whole
list, including the tiles that are not drawn. Without `on_click` the tiles are
images and the keyboard passes them by.
