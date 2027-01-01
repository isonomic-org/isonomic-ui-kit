# Score rating

A row of stars for giving a score or showing one, in whole or half steps,
with an optional count of ratings beside it. Clicking a star sets the
score; with half steps, the leading half of a star sets a half. Clicking the
current score again clears it. Without a change handler the stars only
show the score, and a screen reader hears it as "3.5 out of 5".

The stars use the IBM Carbon filled star with a clipped second layer for
half steps. Use a wrapping row for an adjacent long label when space is
limited. The targets can still wrap within a constrained rating.

## When to use

- Scoring a run, an agent, a template or an answer from support with one
  to five stars, or more.
- Showing an average beside a name or in a list, read-only and with half
  stars, such as "4.5 (212)".

## When not to use

- Thumbs up or down with copy and retry under a chat message: use the
  message action bar.
- A scale with named steps, such as low, medium and high: use the
  segmented switcher or the toggle button set.
- Turning something on or off: use a switch or a checkbox.

## Usage

Keep the score in your view and pass it in on each render; `on_change`
receives the new score, or `0.0` when it is cleared.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::score_rating::ScoreRating;

struct RunFeedback {
    stars: f32,
}

impl Render for RunFeedback {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        ScoreRating::new("run-feedback", self.stars).on_change(move |stars, _, cx| {
            view.update(cx, |this, cx| {
                this.stars = stars;
                cx.notify();
            })
        })
    }
}
```

## Examples

### Half stars, larger, without clearing

`half_steps(true)` uses the left half in left-to-right layouts and the right
half in right-to-left layouts. `large`
draws 26-pixel stars for a form, and `clearable(false)` keeps a second
click on the current score from clearing it.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::score_rating::ScoreRating;

fn review_form(score: f32) -> impl IntoElement {
    ScoreRating::new("template-score", score)
        .half_steps(true)
        .large()
        .clearable(false)
        .on_change(|score, _, _| println!("template rated {score}"))
}
```

### An average, read-only

Without `on_change` the stars are a picture. `count` writes the score and
the number of ratings beside the stars. With half steps on, the stars show
the average to the nearest half. The count and spoken label keep the
average to one decimal place.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::score_rating::ScoreRating;

fn vendor_average(average: f32, ratings: usize) -> impl IntoElement {
    ScoreRating::new("vendor-average", average)
        .half_steps(true)
        .count(ratings)
}
```

### More stars

`max` sets how many stars there are.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::score_rating::ScoreRating;

fn ten_point(score: f32) -> impl IntoElement {
    ScoreRating::new("ten-point", score).max(10)
}
```

## API reference

### ScoreRating

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ScoreRating::new` | `(impl Into<ElementId>, f32)` | none | Shows a score out of five. Editable values snap to steps. Read-only averages keep their decimal value in the count and spoken label. |
| `max` | `u8` | `5` | How many stars there are. |
| `half_steps` | `bool` | `false` | Allows half stars, both to show and to pick. |
| `clearable` | `bool` | `true` | Allow clearing by clicking the current score or using a clear key. |
| `count` | `usize` | none | Writes the score and how many ratings it comes from beside the stars. |
| `accessibility_label` | `impl Into<SharedString>` | Rating | Names an editable group of stars. |
| `large` | none | 20-pixel stars | Draws 26-pixel stars, for a form. |
| `on_change` | `Fn(f32, &mut Window, &mut App)` | read-only | Runs with the new score; without it the rating only shows the score. |

The rating implements `Styled`. The module also exports `snap_score`,
`star_fill`, `spoken_score` and `keyed_score`, the rules the stars follow.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | One stop for the whole row, when the rating can change. |
| `Right` or `Up` | One step more: a half star or a whole one. |
| `Left` or `Down` | One step less. |
| `Space` or `Enter` | Picks the focused star or clears it when allowed. Clearing keeps focus on the same step. |
| `Home` | Selects the first step. Arrows stop here. |
| `Delete`, `Backspace` or `0` | Clears the score when allowed. |
| `End` | Fills every star. |
| `1` to `9` | Picks that many stars. |

In right-to-left layouts, Left increases the score and Right decreases it.

## Accessibility

- An editable rating is a radio group with one keyboard stop. Each step is
  a radio button named "Rate 3 out of 5". The selected step, or the first
  one when empty, receives focus on entry.
- The two thumbs share one keyboard stop. Arrow keys switch the vote.
  Delete or Backspace clears it.
- A read-only rating is one image named by its score, such as "4.5 out of
  5", with the count added: "4.5 out of 5, from 212 ratings". A list of
  averages is not a list of buttons.
- A rating of zero reads "Not rated", and its count shows a dash.
- A ring shows around the active star during keyboard navigation.

## Motion

- A star fades slightly under the pointer; the stars fill at once when the
  score changes.

## Responsive behavior

- A half star fills from the leading edge, on the right in RTL.
- The run row uses a 20 px star in a 26 px target. The large form uses a
  26 px star in a 32 px target. Interactive targets have a 2 px gap.
  Read-only stars omit that padding. Stars wrap as whole targets in narrow rows.
- Lit stars use the theme's warning colour and unlit ones a faded muted
  colour, so light and dark modes follow the rest of the app.

## Related

- [Message action bar](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/message_action_bar.rs):
  the bar under a chat message, with copy, retry and feedback.
- [Segmented switcher](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/segmented_switcher.rs):
  two to a few options in one row.
- [Toggle button set](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/toggle_button_set.rs):
  a row of buttons that switch on and off.
- [Rating](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/rating.rs):
  the kit's plain star input.
- [Source of the rating](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/score_rating.rs).
