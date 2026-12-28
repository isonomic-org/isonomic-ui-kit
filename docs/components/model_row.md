# Model row

One model in a list of models, as Settings and a first run show it: the
maker's mark, the model's name over a short line of details, then the fit
pill, the state pill and the row's actions. While the model downloads, the
actions give way to the kit's progress bar, how much has come and, when
there is an `on_cancel` handler, Cancel.

It is the catalog card's row (`CatalogCard` with `CatalogLayout::Row`)
with a model's fit and state on it, so a list of models and a catalog
share one row look. Use `ModelRow` for a model a person installs, runs or
removes; use `CatalogCard` for a catalog entry that opens its own page.

The mark is a `MakerMark` (the maker's logo, or a monogram). The pills are
`StatusBadge`s; the fit pill explains itself on hover with an
`ExplainedTooltip`. The bar is the kit's `Progress`, at least the theme's
`layout.progress_min_width` wide. Every colour is the theme's.

## When to use

- The installed and available models in Settings.
- The models step of a first run, with a switch as its action.
- Anywhere a model is listed with what it is and what can be done to it.

## When not to use

- Choosing which model answers, in a composer: use the model picker. Its
  rows are options in a menu, with ratings and a check, not list rows.
- A model's entry in a catalog grid, or a row that opens the entry's page:
  use the catalog card.

## Usage

```rust
use isonomic_ui::component::avatar::MakerMark;
use isonomic_ui::component::button::Button;
use isonomic_ui::component::Sizable as _;
use isonomic_ui::*;
use isonomic_ui_extra::model_row::ModelRow;

fn available() -> impl IntoElement {
    ModelRow::new("quill", "Quill 3B")
        .mark(MakerMark::new("northwind").name("Northwind Labs"))
        .details("Writing · 2.1 GB")
        .fit(true, Some("It fits in this computer's memory.".into()))
        .action(Button::new("quill-download").label("Download").small())
}
```

## Examples

### Installed, with its state and a menu

```rust
use isonomic_ui::component::button::{Button, ButtonVariants as _};
use isonomic_ui::component::{IconName, Sizable as _};
use isonomic_ui::*;
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::model_row::ModelRow;

fn installed() -> impl IntoElement {
    ModelRow::new("tidewater", "Tidewater 8B")
        .details("Chat · 4.9 GB")
        .state("Ready", Tone::Success)
        .action(
            Button::new("tidewater-more")
                .icon(IconName::Ellipsis)
                .ghost()
                .small()
                .accessibility_label("More for Tidewater 8B"),
        )
}
```

### Downloading

`download(received, total)` shows the bar, "1.2 GB of 4.9 GB" and, with
`on_cancel`, Cancel in place of the actions. Without a handler there is no
Cancel. Without a total the bar runs as busy. `cancelling` shows Cancel busy
until the engine answers.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::model_row::ModelRow;

fn downloading() -> impl IntoElement {
    ModelRow::new("ledger", "Ledger 14B")
        .details("Code · 9.0 GB")
        .fit(false, Some("It needs 24 GB of memory.".into()))
        .download(1_200_000_000, Some(9_000_000_000))
        .on_cancel(|_, _, _| {})
}
```

### Failed

`failure` says what went wrong in place of the details, in the danger
colour.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::Sizable as _;
use isonomic_ui::*;
use isonomic_ui_extra::model_row::ModelRow;

fn failed() -> impl IntoElement {
    ModelRow::new("atlas", "Atlas 70B")
        .details("Chat · 40 GB")
        .failure("The download stopped: the disk is full.")
        .action(Button::new("atlas-retry").label("Retry").small())
}
```

## Words

`size_words`, `download_words` and `download_percent` (from
`catalog_card`, also exported here) turn byte counts into "4.2 GB",
"1.2 GB of 4.9 GB" and a percentage, so every list says them alike. Sizes
are in decimal units, as disks and downloads count (1 GB is 1,000,000,000
bytes): "0 MB" for nothing, and gigabytes from 999.5 MB up, so nothing reads
"1000 MB". `formatted_value::format_bytes` counts in binary units and is not
used here.

`divided` is kept for older callers and does nothing: each row is a card
with its own edge.
