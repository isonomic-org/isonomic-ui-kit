# Catalog card

One entry of a catalog of models or connectors. Both catalogs draw every
entry with it, so a model and a connector look alike: the maker's mark, the
name, who makes it and what kind it is, one line on what it is for, a few
quiet facts, chips for how it signs in and where it runs, the licence in one
plain line, and icon buttons for its links.

The mark is a `MakerMark`: the maker's own logo in its own colours, or,
when there is no logo file, a monogram of one or two letters on a tint
picked from the maker's id. The tints are the ones `Avatar` uses for
initials. A logo file that fails to load shows the monogram too.

## When to use

- The model catalog and the connector catalog, as cards in a grid or as
  rows in a list.
- Anywhere a maker appears on its own: a settings row, a picker, a page
  header. Use `MakerMark` there, never a hand-drawn square.

## When not to use

- People: use `Avatar` or the identity avatar.
- Picking one model in a composer: use the model picker.
- A model a person installs, runs or removes, with its fit, state and
  download: use `ModelRow`, which is this card's row with those on it.

## Usage

Give the card a name and what is known about the entry. A fact or link that
is not given is left out and its place closes up.

```rust
use isonomic_ui::component::avatar::MakerMark;
use isonomic_ui::*;
use isonomic_ui_extra::catalog_card::{CatalogCard, CatalogChip, CatalogLink, CatalogLinkKind};

fn transcriber() -> impl IntoElement {
    CatalogCard::new("tidewater", "Tidewater 8B")
        .mark(MakerMark::new("harbor").name("Harbor Audio").logo("logos/harbor.svg"))
        .maker("Harbor Audio")
        .kind("Speech to text")
        .about("Turns long recordings into text with speakers marked.")
        .facts(["8B parameters", "41 languages", "2026"])
        .chip(CatalogChip::on_this_computer())
        .licence("Free to use, business included")
        .link(CatalogLink::new(CatalogLinkKind::Website, "https://example.com"))
        .on_click(|_, _, _| {})
}
```

## Examples

### A connector as a row

`CatalogLayout::Row` keeps the mark, name, maker, the line about it and the
chips, for lists and onboarding. The facts, licence and links belong on the
entry's own page.

```rust
use isonomic_ui::component::avatar::MakerMark;
use isonomic_ui::*;
use isonomic_ui_extra::catalog_card::{CatalogCard, CatalogChip, CatalogLayout};

fn github_row() -> impl IntoElement {
    CatalogCard::new("github", "GitHub")
        .layout(CatalogLayout::Row)
        .mark(MakerMark::new("github").name("GitHub").mono_logo("logos/github.svg"))
        .maker("GitHub")
        .about("Read issues and pull requests, and open new ones.")
        .chip(CatalogChip::browser_sign_in())
        .chip(CatalogChip::online())
}
```

### State, actions and a download

An entry can carry pills at its end (`status`), actions (`action`), a
download under way (`download`, with `on_cancel` for Cancel and
`cancelling` while it stops) and what went wrong (`failure`, in the danger
colour in place of the line about it). The download's bar, at least the
theme's `layout.progress_min_width` wide, how much has come and Cancel take
the actions' place. In a row they sit at its end; on a card, under the
chips. `role(Role::ListItem)` names a row of a list for screen readers.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::catalog_card::{CatalogCard, CatalogLayout};

fn downloading_row() -> impl IntoElement {
    CatalogCard::new("tidewater", "Tidewater 8B")
        .layout(CatalogLayout::Row)
        .role(Role::ListItem)
        .about("Chat · 4.9 GB")
        .download(1_200_000_000, Some(4_900_000_000))
        .on_cancel(|_, _, _| {})
}
```

### Maker marks

`logo` draws a file in its own colours; `backdrop` says what sits behind
it (`Light`, `Dark`, or `Full` for a logo that is itself a filled square).
`mono_logo` draws an SVG in the text colour, for makers that ask for one
colour only, and for black logos that must turn light in dark mode. With
neither, the mark is a monogram; `letters` sets it by hand so no two makers
in a list share one.

```rust
use isonomic_ui::component::avatar::{LogoBackdrop, MakerMark};
use isonomic_ui::component::{Sizable as _, h_flex};
use isonomic_ui::*;

fn makers() -> impl IntoElement {
    h_flex()
        .gap_2()
        .child(MakerMark::new("harbor").name("Harbor Audio").logo("logos/harbor.svg").small())
        .child(
            MakerMark::new("lumen")
                .name("Lumen")
                .logo("logos/lumen.png")
                .backdrop(LogoBackdrop::Full)
                .small(),
        )
        .child(MakerMark::new("mosaic").name("Mosaic Research").letters("Mo").small())
}
```

Sizes follow the kit's icon sizes: `xsmall` 16 px, `small` 24 px (a row),
the default 40 px (a card) and `large` 64 px (a page header).
