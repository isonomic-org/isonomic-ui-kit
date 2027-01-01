# Result carousel

`ResultCarousel` shows search results as a row of cards that scrolls
sideways. Each card has a tinted picture area with an optional badge, a
title, a quieter line, a rating, a price and an action button, and the
first card's action is the primary one. Arrows in the header move one card
at a time and switch off at either end; a compact form leaves the picture
out.

## Usage

Turn what the agent found into `ResultItem` values and hand the reader's
choice back to it from `on_action`. Both callbacks receive the result's id.

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::*;
use isonomic_ui_extra::result_carousel::{ResultCarousel, ResultItem};

struct Flight {
    id: SharedString,
    route: SharedString,
    times: SharedString,
    fare: u32,
    score: f32,
}

fn flight_answer(flights: &[Flight], cx: &App) -> impl IntoElement {
    let palette = [cx.theme().chart_1, cx.theme().chart_2, cx.theme().chart_3];
    let items = flights
        .iter()
        .enumerate()
        .map(|(ix, flight)| {
            let item = ResultItem::new(flight.id.clone(), flight.route.clone())
                .meta(flight.times.clone())
                .price(format!("{} return", flight.fare))
                .rating(flight.score)
                .tint(palette[ix % palette.len()])
                .action("Choose");
            if ix == 0 {
                item.badge("Cheapest")
            } else {
                item
            }
        })
        .collect();
    ResultCarousel::new("flights", "Flights to Porto", items)
        .subtitle("3 to 6 May, 1 adult")
        .on_action(|id, _window, _cx| println!("ask the agent to hold {id}"))
        .on_open(|id, _window, _cx| println!("show the details of {id}"))
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ResultCarousel::new` | `(id, title, Vec<ResultItem>)` | none | The cards in order; the title heads the card and names the carousel. |
| `subtitle` | `impl Into<SharedString>` | the result count | A line under the title in place of the count. |
| `compact` | `()` | off | Narrower cards without the picture area. |
| `chosen` | `impl Into<SharedString>` | none | Mark a recorded pick by id and hide every action button. An unknown id leaves the cards unmarked. Browsing and opening results still work. |
| `on_action` | `Fn(&SharedString, &mut Window, &mut App)` | none | Adds a button to every card, reporting the result's id; the first card's button is primary. |
| `on_open` | `Fn(&SharedString, &mut Window, &mut App)` | none | Makes the title and the picture open the result. |
| `writing` | `bool` | `false` | Draws the card while its input is still arriving: titles, meta and prices not known yet (empty) are bars the height of their line, so each card has its final size. Cards can't be opened or acted on until it is written. |
| `Styled` methods | `StyleRefinement` | none | Size and place the carousel like any other element. |

### ResultItem

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, title)` | none | A result with its id and title. |
| `description` | `impl Into<SharedString>` | none | Up to 240 characters below the quieter line. The card reserves three lines and includes the description in its accessible name. |
| `meta` | `impl Into<SharedString>` | none | One quieter line under the title. |
| `price` | `impl Into<SharedString>` | none | The price as you want it written, set to the right. |
| `rating` | `f32` | none | A rating out of five, kept between 0 and 5. |
| `tint` | `impl Into<Hsla>` | the first chart colour | The colour of the picture area, drawn as a soft gradient. |
| `badge` | `impl Into<SharedString>` | none | A short label over the picture, such as "Best match". |
| `action` | `impl Into<SharedString>` | `"Select"` | The words on the card's button. |

The row scrolls sideways; the arrows and the `Left` and `Right` keys move
it by one card, and `Home` and `End` jump to either end. Each card is read
as its place, title, rating and price, such as "2 of 5: Garden room, 4.6
out of 5, 95 a night". Results can be appended while they stream in: build
the carousel with the longer list on the next render.
