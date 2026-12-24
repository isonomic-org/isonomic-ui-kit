# Elimination bracket

Shows a judge choosing the best of several answers as a knockout
tournament. Answers meet in pairs; whichever the judge prefers goes through to the
next round, while the loser stays in place, faded. Opening any match puts both answers side by side
with their scores and the judge's reason, and the final winner can be put
to use.

## When to use

- Several models, prompts or settings answer the same task and a judge
  model chooses the best, two at a time
- Explaining why an answer won: every match keeps both answers, the scores
  and a one-line reason
- Choosing among several candidate fixes for one bug, where the judge
  weighs correctness, test results and the size of the change

## When not to use

- Several attempts that run side by side with no judge comparing them: use
  the attempt comparison list
- Trying one model after another until one answers: use the fallback route
  view
- Looking over many pieces of work at a glance: use the task cell grid

## Usage

Add the contenders in seed order, then one verdict per decided match. A
match is named by its round and its position in that round, both counted
from zero.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::elimination_bracket::{Contender, EliminationBracket, Side, Verdict};

fn headline_contest() -> impl IntoElement {
    EliminationBracket::new("headlines")
        .title("Headline judge")
        .task("Title for the spring sale email")
        .judge("Editor model")
        .contender(Contender::new("a", "Short and plain").output("Spring sale: 20% off"))
        .contender(Contender::new("b", "Question form").output("Ready for spring?"))
        .contender(Contender::new("c", "With a deadline").output("Three days of spring deals"))
        .contender(Contender::new("d", "Playful").output("Fresh finds for fresh days"))
        .verdict(
            0,
            0,
            Verdict::new(Side::Upper).reason("States the offer at once."),
        )
        .verdict(0, 1, Verdict::new(Side::Lower).scores(6.2, 7.8))
}
```

## Examples

### Live, as the judge works

While a match is being decided, mark it with `judging`: both names shimmer
and a spinner shows. Rebuild the bracket with each new verdict.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::elimination_bracket::{Contender, EliminationBracket, Side, Verdict};

fn mid_contest(final_running: bool) -> impl IntoElement {
    let bracket = EliminationBracket::new("fixes")
        .task("Fix the off-by-one in pagination")
        .contender(
            Contender::new("p1", "Patch one")
                .icon(IconName::Bot)
                .meta("4 lines"),
        )
        .contender(
            Contender::new("p2", "Patch two")
                .icon(IconName::Bot)
                .meta("19 lines"),
        )
        .contender(
            Contender::new("p3", "Patch three")
                .icon(IconName::Bot)
                .meta("7 lines"),
        )
        .contender(
            Contender::new("p4", "Patch four")
                .icon(IconName::Bot)
                .meta("2 lines"),
        )
        .verdict(0, 0, Verdict::new(Side::Upper).scores(8.5, 5.0))
        .verdict(0, 1, Verdict::new(Side::Upper).scores(7.1, 4.4));
    if final_running {
        bracket.judging(1, 0)
    } else {
        bracket
    }
}
```

### Picking the winner

With `on_pick`, the final gets a Use button for the winner; the handler
receives the winner's id.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::elimination_bracket::{Contender, EliminationBracket, Side, Verdict};

fn decided(on_use: impl Fn(&SharedString) + 'static) -> impl IntoElement {
    EliminationBracket::new("taglines")
        .contender(Contender::new("t1", "Warm"))
        .contender(Contender::new("t2", "Direct"))
        .verdict(
            0,
            0,
            Verdict::new(Side::Lower).reason("Clearer for first-time readers."),
        )
        .on_pick(move |id, _window, _cx| on_use(id))
}
```

### Read only

Leave out `on_pick` and `judging` to show a finished contest with no
button, for a report or a history page.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::elimination_bracket::{Contender, EliminationBracket, Side, Verdict};

fn archived() -> impl IntoElement {
    EliminationBracket::new("archived-run")
        .contender(Contender::new("x", "Low temperature"))
        .contender(Contender::new("y", "High temperature"))
        .verdict(0, 0, Verdict::new(Side::Upper))
}
```

## API reference

### EliminationBracket

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `EliminationBracket::new` | `impl Into<ElementId>` | none | An empty bracket. |
| `title` | `impl Into<SharedString>` | `"Judge"` | The heading. |
| `task` | `impl Into<SharedString>` | none | What the answers are for, shown quietly beside the title. |
| `judge` | `impl Into<SharedString>` | none | Who judges. |
| `contender` | `Contender` | none | Adds the next contender in seed order; use 2, 4, 8 or 16. |
| `verdict` | `(round: usize, position: usize, Verdict)` | none | What the judge decided for one match. |
| `judging` | `(round: usize, position: usize)` | none | The match being judged right now. |
| `on_pick` | `Fn(&SharedString, &mut Window, &mut App)` | none | Shows Use on the final winner and runs with its id. |

### Contender and Verdict

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Contender::new` | `(id, name)` | none | One answer, named after what makes it different. |
| `Contender::icon` | `IconName` | none | An icon before the name. |
| `Contender::meta` | `impl Into<SharedString>` | none | A quiet line such as its length or time taken. |
| `Contender::output` | `impl Into<SharedString>` | none | What it produced, shown when its match is opened. |
| `Verdict::new` | `Side` | none | The winner: `Side::Upper` or `Side::Lower`. |
| `Verdict::reason` | `impl Into<SharedString>` | none | Why, in one sentence. |
| `Verdict::scores` | `(upper: f32, lower: f32)` | none | The two contenders' scores. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves focus into the bracket; the first arrow press opens the first match. |
| `Right` | Opens the match this one feeds. |
| `Left` | Opens the first match feeding this one. |
| `Up` / `Down` | Opens the match above or below in the same round. |
| `Escape` | Closes the open match. |

## Accessibility

- The bracket is a labelled group, and every match is a button that names
  its round, both contenders and the winner, or says it is being judged
- The final winner is announced as a status
- A win never relies on colour: the winner keeps full strength with a
  check or its score, the loser fades

## Motion

- The match being judged has a spinner in it, and lines join each match to
  the one it feeds
- Opening another match swaps the answers shown below the bracket
- Slots keep a fixed height, so nothing jumps while verdicts arrive

## Responsive behavior

- Rounds share the available width, and every slot has a fixed height
- Colours come from the active theme, so light and dark follow the
  application

## Implementation notes

- Seed order matters: the first two contenders meet, then the next two,
  and so on
- Add a verdict only once both of a match's contenders are known
- Keep a contender's name to what sets it apart, and a reason to one
  sentence

## Related

- [Attempt comparison list](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/attempt_comparison_list.rs):
  several attempts at one task, compared side by side
- [Fallback route view](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/fallback_route_view.rs):
  one request trying models in order
- [Task cell grid](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/task_cell_grid.rs):
  many pieces of work as cells on a grid
- [Model picker](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/model_picker.rs):
  choosing which model answers
