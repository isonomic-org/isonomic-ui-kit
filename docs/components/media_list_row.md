# Media list row

One compact row with a small picture or icon, a title over a quieter line, and
an optional control at the end. Use it for dense lists of files, connections or
tools.

## Usage

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::media_list_row::{MediaListRow, RowMedia};

fn statement_row() -> impl IntoElement {
    MediaListRow::new("statement-row", "March statement.csv")
        .media(RowMedia::Icon(IconName::FileText))
        .secondary("18 KB, added by you")
        .picked(true)
        .compact()
        .on_click(|_event, _window, _cx| {
            println!("row pressed");
        })
}
```

`RowMedia::Image` takes a path or address for a small picture instead of an
icon. A long title ends in an ellipsis.

## Options

| Method | What it does |
|---|---|
| `media` | The icon or picture at the start. |
| `icon` | Any icon at the start: one from the catalog (`isonomic_ui::assets::IconName`) or from the component set. |
| `secondary` | A quieter line under the title. |
| `trailing` | A control at the end, such as a remove button or a badge. |
| `picked` | Marks it as the picked row. |
| `disabled` | Turns it off. |
| `compact` | Uses the dense layout. |
| `on_click` | Runs when the row is clicked, or Enter or Space is pressed on it. |

Tests find a row by the id given to `new`.

## Accessibility

A screen reader hears the whole row in one go: the title in full, the quieter
line, and whether it is picked or disabled. `spoken_row` builds that text if
you need it elsewhere.
