# Pointing popover

A popover that points at a spot: a place on a map, a point of a chart, a detail
of a picture. For a popover that opens from a button, use `Popover`.

## Usage

It shows for as long as its owner draws it. `at` puts the end of its tip at a
point of the parent, which has to be positioned.

```rust
use isonomic_ui::component::pointing_popover::PointingPopover;
use isonomic_ui::*;

struct Map {
    place: Option<Point<Pixels>>,
}

impl Render for Map {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let map = cx.entity();
        div()
            .relative()
            .size_full()
            .children(self.place.map(|spot| {
                PointingPopover::new("place")
                    .accessibility_label("Mill bridge")
                    .at(spot)
                    .on_close(move |_, cx| {
                        map.update(cx, |map, cx| {
                            map.place = None;
                            cx.notify();
                        })
                    })
                    .child("Mill bridge")
            }))
    }
}
```

An owner that places elements itself leaves `at` out. The end of the tip is
then the middle of the element's bottom edge, or of the edge that faces the spot
for another side.

## Options

| Method | What it does | Default |
| --- | --- | --- |
| `side(Placement)` | The side of the spot it stands on | above |
| `at(Point)` | Puts the tip at a point of the parent | the owner places it |
| `offset(Pixels)` | Room between the spot and the tip, such as for a pin | none |
| `on_close(fn)` | Shows a close button | no button |
| `close_icon(Icon)` | Another icon for that button | a cross |
| `accessibility_label` | Names it for screen readers | no name |

Style methods apply to the surface. It wraps its text at 280 pixels unless
`max_w` says otherwise.

## Notes

- It stays on its side when there is no room there. Choose the side from where
  the spot is, or move what is under it.
- Two popovers shown at once need an id each.
- Presses on it do not reach what is under it. Scrolling does, so a map still
  zooms with the pointer over it.
