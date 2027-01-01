# Source list

Display references below an answer, or on their own. Each source is one
button. The caller decides what to do with its index, including whether
to open a link.

## Usage

```rust
use isonomic_ui::*;
use isonomic_ui_extra::source_list::{Source, SourceList};

fn references() -> impl IntoElement {
    SourceList::new("reading")
        .source(Source::new("Walks around the bay", "Town archives")
            .date("8 May 2026")
            .url("https://example.org/walks")
            .snippet("The footpath starts at the old ferry dock."))
        .source(Source::new("Tide tables", "Harbour office"))
        .on_open(|index, _, _| println!("Opened source {index}"))
}
```

## Props

| Method | What it does |
| --- | --- |
| `SourceList::new(id)` | Creates an empty list. Give each list its own id. |
| `source(source)` | Adds one source. The first eight appear in order. |
| `on_open(handler)` | Calls the handler with the zero-based index, window and app. |
| `Source::new(title, site)` | Creates a source with a page title and publisher. |
| `date(text)` | Adds a date beside the site. |
| `snippet(text)` | Adds up to two visible lines of quoted text. |
| `url(text)` | Shows the address without following it. |

## Keyboard and accessibility

Tab and Shift+Tab move between cards. Enter, Space and clicking a card all
report the same index. Long titles and snippets end in an ellipsis. The
accessible name keeps the full title, site, date, snippet and address.
