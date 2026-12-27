# Artifact tile

A rendered preview of a document, table or picture, with its name and a quiet
line under it. Use it for a grid of a project's artifacts, where people pick
one by how it looks.

## Usage

```rust
use isonomic_ui::*;
use isonomic_ui_extra::artifact_tile::{ARTIFACT_TILE_GAP, ArtifactTile};

fn artifacts() -> impl IntoElement {
    div().flex().gap(ARTIFACT_TILE_GAP).child(
        ArtifactTile::new("plan", "Quarterly plan")
            .flex_1()
            .line("Document · today")
            .preview(div().size_full().p_3().child("Q3 goals"))
            .on_click(|_event, _window, _cx| {
                println!("open the plan");
            }),
    )
}
```

The preview box keeps the design's 266 by 149 proportions
(`ARTIFACT_TILE_ASPECT`) at any width, so tiles in a row of `flex_1` grow
together. Whatever you give `preview` is clipped to the box's rounded corners
on a faint fill. Put four tiles in a row, `ARTIFACT_TILE_GAP` (14 px) apart.

## Options

| Method | What it does |
|---|---|
| `line` | The quiet line under the name, such as the kind and when it changed. |
| `preview` | What the box shows: a page drawn small, a chart, a picture. |
| `on_click` | Runs when the tile is clicked, or Enter or Space is pressed on it. |
| `compact` | A card for a reply instead of a grid tile: icon, name and line on one row, as wide as the reply, no preview. |
| `icon` | The icon on a compact card; a file by default. |

The name and the line each end in an ellipsis when space runs out. Under the
pointer the box's edge firms up, held down the tile dips, and keyboard focus
draws the ring around the box. Tests find a tile by the id given to `new`,
and the box by `artifact-tile-preview`.

## Accessibility

A clickable tile is one Tab stop and reads as a button. A screen reader hears the name and the line
together, such as "Quarterly plan, Document · today".
