# Image viewer

A large picture with zoom, for looking closely at one picture or paging
through several. It can fill part of a page or open over the window.

## Usage

Make one `ImageViewerState` for the pictures. `ImageViewer::open` shows it in
a dialog over the window, which Escape, the close button and a press outside
close.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::image_viewer::{ImageViewer, ImageViewerState, ViewerImage};
use isonomic_ui::*;

struct Photos {
    viewer: Entity<ImageViewerState>,
}

impl Photos {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            viewer: cx.new(|cx| {
                ImageViewerState::new(
                    [
                        ViewerImage::new("images/harbour.png", "Boats in a harbour")
                            .caption("harbour.png"),
                        ViewerImage::new("images/dunes.png", "Dunes at noon").caption("dunes.png"),
                    ],
                    cx,
                )
            }),
        }
    }
}

impl Render for Photos {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let viewer = self.viewer.clone();
        Button::new("look")
            .label("Look closer")
            .on_click(move |_, window, cx| ImageViewer::open(&viewer, window, cx))
    }
}
```

To put it in a page, give it a box to fill:

```rust
use isonomic_ui::component::image_viewer::{ImageViewer, ImageViewerState};
use isonomic_ui::*;

fn preview(viewer: &Entity<ImageViewerState>) -> impl IntoElement {
    div().w_full().h(px(480.)).child(ImageViewer::new(viewer))
}
```

## Zoom

A picture opens whole, and never larger than its own size. At 100% one pixel
of the picture takes one pixel of the screen. Zoom goes from the whole picture
to 800%. A picture more than 8,192 pixels on a side is drawn from a smaller
copy, so it looks softer close up.

| Do this | To |
|---|---|
| Pinch, or scroll with Command or Control held | Zoom at the pointer |
| Double-click | Go between the whole picture and its actual size |
| Drag, or scroll | Move around a zoomed picture |
| `+` and `-` | Zoom in and out |
| `0` | Show the whole picture |
| `1` | Show it at its actual size |
| Arrow keys | Move around a zoomed picture; otherwise Left and Right change picture |
| Page Up and Page Down | Change picture, zoomed or not |
| Home and End | Go to the first or the last picture |

The zoom keys also work with Command on a Mac and Control elsewhere.

## Loading

Pictures are read and decoded away from the window's thread. Only the picture
showing and the ones beside it stay in memory, and all are freed when the state
is dropped. A picture you pass in already decoded stays yours to free. A
picture that cannot be opened says so and offers to try again.

One state can show in several viewers at once. The zoom works in the newest of
them. Give the parent of each viewer an id of its own.

## Options

| Method | What it does |
|---|---|
| `ViewerImage::new` | A picture, with a description of it. |
| `ViewerImage::caption` | A line under the picture, such as its file name. |
| `ImageViewerState::new` | The pictures, starting on the first. |
| `default_index` | Starts on another picture. |
| `set_images` | Replaces the pictures. |
| `show`, `show_previous`, `show_next` | Change picture. |
| `zoom_in`, `zoom_out`, `zoom_to`, `zoom_to_fit` | Change the zoom. |
| `ImageViewer::on_close` | Shows a close button. |
| `ImageViewer::open` | Opens the viewer over the window. |

The state emits `ImageViewerEvent::Change` with the index of the picture when
another one shows.

## Accessibility

Each picture's description is what a screen reader reads out for it. Every
control has a name, and the place in the set, such as "2 of 5", is a status.
