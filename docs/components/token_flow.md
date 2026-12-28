# Token flow

Where the tokens and the money of an agent run went, drawn as a flow
diagram of cards. What filled the prompt sits on the left, the models in
the middle and what came of each call on the right: delivered, retried or
wasted. The cards are all the same size, each with its share of the whole
as a bar, and thin lines in the colour of where they start join each card
to the next.

## When to use

- Showing where a run's tokens and spend ended up, from the parts of the
  prompt, through each model, to the result.
- Making waste easy to see: the tokens spent on retries and on calls that
  were cancelled, and where they came from.
- A cost panel beside a run's trace, or a summary once a run has finished.

## When not to use

- How the cost builds up step by step, in order: use the cost breakdown
  waterfall.
- The contents of a single context window at this moment: use the context
  treemap.
- Usage per model across days or weeks: use a chart.

## Usage

List the three columns as [`TokenSource`], [`TokenModel`] and
[`TokenOutcome`] cards, then the bands as [`TokenLink`]s, each joining a
source to a model or a model to a result, with its token count. A model
with a `price` puts a cost on the bands that carry none.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::token_flow::{
    OutcomeTone, SourceKind, TokenFlow, TokenLink, TokenModel, TokenOutcome, TokenSource,
};

fn research_run() -> impl IntoElement {
    let sources = [
        TokenSource::new("brief", "Research brief").kind(SourceKind::User),
        TokenSource::new("search", "Search results").kind(SourceKind::Tool),
        TokenSource::new("notes", "Saved notes").kind(SourceKind::Memory),
    ];
    let models = [
        TokenModel::new("planner", "Planner").price(5.),
        TokenModel::new("reader", "Reader").price(0.6),
    ];
    let outcomes = [
        TokenOutcome::new("report", "Report written"),
        TokenOutcome::new("again", "Asked again").tone(OutcomeTone::Retried),
    ];
    let links = [
        TokenLink::new("brief", "planner", 3_200.),
        TokenLink::new("search", "reader", 58_000.),
        TokenLink::new("notes", "planner", 7_500.),
        TokenLink::new("planner", "report", 9_100.),
        TokenLink::new("planner", "again", 1_600.),
        TokenLink::new("reader", "report", 58_000.),
    ];
    TokenFlow::new("research", sources, models, outcomes, links).title("Market research")
}
```

## Examples

### While the run is still going

Rebuild the diagram as numbers arrive and set `streaming(true)`. The wave
across the lines runs faster, the numbers on the cards roll towards their
new values, and the comparison with the last run waits until the run is done.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::token_flow::{TokenFlow, TokenLink, TokenModel, TokenOutcome, TokenSource};

fn live(done: bool, prompt_tokens: f64, answer_tokens: f64) -> impl IntoElement {
    TokenFlow::new(
        "live-run",
        [TokenSource::new("prompt", "Prompt")],
        [TokenModel::new("model", "Assistant").price(1.2)],
        [TokenOutcome::new("answer", "Answered")],
        [
            TokenLink::new("prompt", "model", prompt_tokens),
            TokenLink::new("model", "answer", answer_tokens),
        ],
    )
    .streaming(!done)
    .previous(Some(41_000.), Some(0.05))
    .height(180.)
}
```

### Sources with the apps behind them

`apps` names the tools behind a source; up to three show as overlapping
initials, and `total` adds a "+N" for the rest. `color` overrides the
colour a kind would pick.

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::*;
use isonomic_ui_extra::token_flow::{SourceKind, TokenSource};

fn connected_tools(cx: &App) -> TokenSource {
    TokenSource::new("crm", "Customer records")
        .kind(SourceKind::Tool)
        .apps(["Contacts", "Deals", "Calls"])
        .total(5)
        .color(cx.theme().cyan)
}
```

### Your own costs

Give a band its exact cost with `cost`, for example from your billing
records, and start the switch on dollars with `default_unit`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::token_flow::{
    FlowUnit, TokenFlow, TokenLink, TokenModel, TokenOutcome, TokenSource,
};

fn billed(sources: Vec<TokenSource>, models: Vec<TokenModel>) -> impl IntoElement {
    let outcomes = [TokenOutcome::new("ok", "Delivered")];
    let links = [
        TokenLink::new("docs", "writer", 22_000.).cost(0.31),
        TokenLink::new("writer", "ok", 22_000.).cost(0.31),
    ];
    TokenFlow::new("billed", sources, models, outcomes, links).default_unit(FlowUnit::Cost)
}
```

## API reference

### TokenFlow

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `TokenFlow::new` | `(id, sources, models, outcomes, links)` | required | The three columns and the bands, each as any iterator. Bands that skip a column are dropped, and repeated pairs are summed. |
| `TokenSource::new` | `(id, label)` | | A left card. `kind(SourceKind)` chooses its icon and colour from `System`, `User`, `Agent`, `Tool`, `File` and `Memory`; `color`, `apps` and `total` refine it. |
| `TokenModel::new` | `(id, label)` | | A middle card. `price(f64)` is a blended price in dollars per million tokens, shown per 1K in its details; `color` shades its bands, and without one it is a quiet hub. |
| `TokenOutcome::new` | `(id, label)` | | A right card. `tone(OutcomeTone)` is `Delivered`, `Retried` or `Wasted`: a green check, a yellow arrow or a red cross. |
| `TokenLink::new` | `(from, to, tokens: f64)` | | A band. `cost(f64)` sets its dollars when the model's price should not decide. |
| `previous` | `(Option<f64>, Option<f64>)` | none | The last run's tokens and cost; the head then shows a badge such as "−12% vs last run", green when less. |
| `unit` | `FlowUnit` | none | Tokens or cost, controlled by you; without it the switch remembers its own choice. |
| `default_unit` | `FlowUnit` | `Tokens` | Where the switch starts. |
| `on_unit_change` | `Fn(FlowUnit, &mut Window, &mut App)` | none | The switch moved. |
| `streaming` | `bool` | `false` | The run is still going. |
| `title` | `impl Into<SharedString>` | `"Token flow"` | The name in the head. |
| `height` | `f32` | as tall as the cards | The least height of the diagram in px, at least 120; the columns sit centred in it, and it grows when a column holds more cards than fit. |

The diagram also takes `Styled` methods for its outer box. `format_tokens`
and `format_cost` write numbers the way the cards do.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Reaches the switch and the diagram. |
| `Up` or `Down` | The card above or below in the same column; its path comes forward. |
| `Left` or `Right` | Jumps across to the closest card in the neighbouring column. |
| `Home` or `End` | Goes to the very first source or the very last outcome. |
| `Enter` or `Space` | Shows or hides the focused card's details. |
| `Escape` | Hides the details and clears the highlight. |

## Accessibility

- Every card is a button whose name says its label, tokens, cost and share,
  and where its tokens go.
- The details open as a dialog labelled with the card's name and the word
  "details".
- The switch is a radio group named "Show tokens or cost".
- The bands and the wave are drawn for the eye only; the cards carry the
  same numbers in words.

## Motion

- A soft wave of fill sweeps across the bands from left to right; it runs
  twice as fast while the run streams.
- The numbers on the cards roll to their new values when they change, and
  when the switch moves between tokens and dollars.
- Pointing at a card or focusing it brings its path forward and fades the
  other cards; the focused card gains a two-pixel ring in the accent
  colour.
- The headline shows the total in large figures, its cost after a thin
  rule, and a tinted pill with the change from the previous period, green
  when it went down. The pill waits until the run stops streaming.

## Responsive behavior

- The diagram fills its container. Narrower than 600 px the cards shrink
  to their icon and number, so all three columns still fit; the details
  hold everything else.
- Past seven cards, a column switches to one-line cards and the diagram
  gets taller rather than squeezing them.
- Names too long for a card are cut short, while the details and the
  card's accessible name keep them whole.
- Colours come from the active theme, so light and dark themes need no
  extra setup.

## Implementation notes

- Keep ids unchanged while a run streams; the bands then grow from their
  last size.
- What leaves a model should match what enters it; if not, the card takes
  the height of the bigger total.
- A band only joins adjacent columns, never a source directly to a
  result.
- Costs are in dollars; prices are per million tokens.

## Related

- [Cost breakdown waterfall](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/cost_breakdown_waterfall.rs):
  how the cost of a run adds up, step by step.
- [Context treemap](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/context_treemap.rs):
  what fills the model's context, part by part.
- [Trace timeline](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs):
  every call of a run on a timeline.
- [Source of the diagram](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/token_flow.rs).

[`TokenSource`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/token_flow.rs
[`TokenModel`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/token_flow.rs
[`TokenOutcome`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/token_flow.rs
[`TokenLink`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/token_flow.rs
