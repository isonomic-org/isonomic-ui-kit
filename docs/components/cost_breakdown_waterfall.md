# Cost breakdown waterfall

A run's spend, in money or in tokens, broken down step by step. Every step is a row whose
bar starts where the previous step's bar ended, so the bars walk across to
the run's total. Steps that ran helpers fold open into their
own steps, and a switch flips the whole chart between cost and tokens.

## When to use

- To show the price of a run and the steps that made it up, next to a
  conversation, inside a run history or on an invoice screen.
- To find the expensive step at a glance: the longest bars are where the
  money went.
- For runs still in progress, where new steps appear and the total climbs.

## When not to use

- To show when each step ran and for how long: use the trace timeline.
- To show who started whom: use the agent hierarchy cards.
- To follow spending limits across a billing period: use the usage meter.

## Usage

Give each `CostStep` its own cost, in hundredths of a cent, and its own
tokens. A step with children adds theirs to its total, so do not sum them
in advance.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::cost_breakdown_waterfall::{CostBreakdownWaterfall, CostStep};

fn translation_run() -> impl IntoElement {
    let steps = vec![
        CostStep::new("split", "Split the manual", 600, 2_100),
        CostStep::new("translate", "Translator", 300, 900)
            .child(CostStep::new("de", "German", 7_800, 28_400))
            .child(CostStep::new("ja", "Japanese", 9_100, 33_000)),
        CostStep::new("review", "Terminology check", 2_200, 7_900),
    ];
    CostBreakdownWaterfall::new("manual-run", steps)
}
```

## Examples

### Open in the tokens view

The waterfall does not keep its own state. Pass the measure with
`tokens`, and flip it in `on_measure`, which receives `true` when the
person picks tokens.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::cost_breakdown_waterfall::{CostBreakdownWaterfall, CostStep};

struct TokenView {
    in_tokens: bool,
}

impl Render for TokenView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        let steps = vec![
            CostStep::new("read", "Read the inbox", 1_300, 5_200),
            CostStep::new("draft", "Draft replies", 4_800, 17_600),
        ];
        CostBreakdownWaterfall::new("inbox-run", steps)
            .tokens(self.in_tokens)
            .on_measure(move |tokens, _, cx| {
                me.update(cx, |this, cx| {
                    this.in_tokens = tokens;
                    cx.notify();
                })
            })
    }
}
```

### Long runs scroll

Put the waterfall in a scrolling container with a height cap, so a run of
many steps stays inside its panel.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::cost_breakdown_waterfall::{CostBreakdownWaterfall, CostStep};

fn long_run(count: u32) -> impl IntoElement {
    let steps = (1..=count)
        .map(|n| CostStep::new(format!("page-{n}"), format!("Summarise page {n}"), 150 * n, 600 * n))
        .collect();
    div()
        .id("long-run-scroll")
        .max_h(px(360.))
        .overflow_y_scroll()
        .child(CostBreakdownWaterfall::new("long-run", steps))
}
```

### Fold sub-agents

`open` lists the ids of the steps that are unfolded; `on_toggle` runs with
a step's id when its fold is clicked. Keep finished helpers folded to keep
the chart short.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::cost_breakdown_waterfall::{CostBreakdownWaterfall, CostStep};

struct Folding {
    unfolded: Vec<SharedString>,
}

impl Render for Folding {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        let steps = vec![
            CostStep::new("search", "Researcher", 500, 1_800)
                .child(CostStep::new("web", "Web search", 2_600, 9_000))
                .child(CostStep::new("rank", "Rank sources", 1_100, 4_000)),
            CostStep::new("write", "Writer", 3_900, 14_300),
        ];
        CostBreakdownWaterfall::new("research-run", steps)
            .open(self.unfolded.clone())
            .on_toggle(move |id, _, cx| {
                me.update(cx, |this, cx| {
                    match this.unfolded.iter().position(|open| open == id) {
                        Some(at) => {
                            this.unfolded.remove(at);
                        }
                        None => this.unfolded.push(id.clone()),
                    }
                    cx.notify();
                })
            })
    }
}
```

### Picking a step

`selected` marks one row, and a screen reader hears its share of the total.
`on_select` runs with the id of the clicked row.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::cost_breakdown_waterfall::{CostBreakdownWaterfall, CostStep};

struct Picked {
    step: Option<SharedString>,
}

impl Render for Picked {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        let steps = vec![
            CostStep::new("ocr", "Read receipts", 2_400, 0),
            CostStep::new("code", "Assign ledger codes", 1_700, 6_100),
        ];
        CostBreakdownWaterfall::new("receipts-run", steps)
            .selected(self.step.clone())
            .on_select(move |id, _, cx| {
                me.update(cx, |this, cx| {
                    this.step = Some(id.clone());
                    cx.notify();
                })
            })
    }
}
```

## API reference

### CostBreakdownWaterfall

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `CostBreakdownWaterfall::new` | `(impl Into<ElementId>, Vec<CostStep>)` | none | Creates the waterfall from the run's top-level steps, in order. |
| `tokens` | `bool` | `false` | Measures the bars in tokens instead of cost. |
| `open` | `Vec<SharedString>` | empty | The ids of the steps that are unfolded. |
| `selected` | `Option<SharedString>` | `None` | The step that is picked out; its share is read out. |
| `title` / `subtitle` | `impl Into<SharedString>` | none | A heading, and a line under it such as when the run began. |
| `on_select` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs with the id of a clicked row. |
| `on_toggle` | `Fn(&SharedString, &mut Window, &mut App)` | none | Runs with the id of a step folded or unfolded. |
| `on_measure` | `Fn(bool, &mut Window, &mut App)` | none | Runs when the switch is used, with `true` for tokens. |
| `on_clear_selection` | `Fn(&mut Window, &mut App)` | none | Runs when Escape clears the selected row; set `selected(None)` in it. |
| `CostStep::new` | `(id, label, u32, u32)` | none | A step with its own cost in hundredths of a cent and its own tokens. |
| `CostStep::child` | `CostStep` | none | Adds a step inside this one. |
| `CostStep::split` | `(u32, u32)` | none | The tokens read and the tokens written, each in a column. |
| `CostStep::time` | `Duration` | none | How long it took. |
| `CostStep::model` | `impl Into<SharedString>` | none | The model it ran on. |
| `CostStep::icon` | `isonomic_ui::assets::IconName` | none | The mark of the agent or tool that ran it, in a tile before its name. |
| `CostStep::running` | `bool` | `false` | Marks the step, and the run, as still going. |
| `CostStep::total` | `fn(&self, bool) -> u64` | none | The step's total with everything inside it, in cost or tokens. |

The waterfall implements `Styled`. The module also exports `waterfall`,
which lays out the visible rows, and `measure_words`, which writes a cost
as cents or dollars and tokens in short form, such as "12.4k".

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the measure switch, the rows and their folds |
| `Enter` / `Space` | Selects the focused row, or folds and unfolds |
| `Escape` | Clears the selected row (with `on_clear_selection`); with none selected, lets go of focus |

## Accessibility

- Each row is announced as a button with its step and its amount, and
  reports whether it is selected.
- Steps with children report whether they are open.
- The measure switch is a pair of radio buttons named "Measure in cost"
  and "Measure in tokens".
- The card is a group named by its title; its description states the
  selected step's share in words, as there is no footer to show it.

## Motion

- Bars are redrawn at their new length when the measure switches or the
  total grows.
- Unfolding a step reveals its children under it; folding hides them.

## Responsive behavior

- The bars scale with the width of the card, so the waterfall works in a
  side panel as well as a full page.
- Long step names truncate rather than wrap.
- Colours come from the active theme, so light and dark modes follow the
  rest of the app.

## Implementation notes

A short list of what matters when wiring the waterfall up.

- Pass the whole list of steps on every render; ids keep rows and folds in
  place.
- Costs and tokens are each step's own; parents add up their children.
- Costs are whole hundredths of a cent: 1 250 is 12.5 cents.
- For a live run, update the running step's cost and tokens as they come
  in and render again.

## Related

- [Trace timeline](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs):
  when each step ran, with time, tokens and cost per span.
- [Agent hierarchy cards](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_hierarchy_cards.rs):
  a lead assistant and the helpers it handed work to.
- [Usage meter](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/usage_meter.rs):
  plan usage and credits against their limits.
- [Agent fleet](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_fleet.rs):
  several agents side by side.
- [Source of the waterfall](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/cost_breakdown_waterfall.rs).
