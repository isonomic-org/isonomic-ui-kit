# Context treemap

A map of everything an assistant is holding in its context budget. Each
kind of content, such as instructions, files, conversation or tool results,
becomes a column as wide as its share of the budget, split into one box per
item, and the room still unused shows as a dashed free area. A switch
redraws the same budget as it would look after compaction.

## Overview

The treemap answers two questions at a glance: what is taking the room, and
how much a compaction would win back. Items that would shrink are drawn
with a dashed outline in the after view, and selecting a box names it with
its size on the line under the map.

## When to use

- Explaining why a long session is close to its token limit
- Finding which file, turn or tool result takes the most room
- Previewing what a compaction would save before running it

## When not to use

- A single fill level with no breakdown: a progress bar or meter says it
  with less
- Time or cost spent across the steps of a run: a timeline fits better
- What an assistant keeps between sessions: that is a list of memories,
  not a budget

## Usage

Describe each item with a `ContextBlock`: an id, the kind it groups under, a
label and its size in tokens. Pass the blocks and the budget to
`ContextTreemap::new`. Blocks keep the order you give, and kinds appear in
the order they are first met.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::context_treemap::{ContextBlock, ContextTreemap};

fn research_session() -> impl IntoElement {
    let blocks = vec![
        ContextBlock::new("brief", "Instructions", "Research brief", 3_400),
        ContextBlock::new("paper", "Files", "Survey paper", 41_000),
        ContextBlock::new("notes", "Files", "Field notes", 8_250),
        ContextBlock::new("chat", "Conversation", "Recent turns", 17_900),
    ];
    ContextTreemap::new("research-context", blocks, 128_000)
}
```

## Examples

### Before and after a compaction

Mark the items that a compaction would shrink with `compacts_to`. The view
holds `after` and flips it from `on_view`, which receives the view the
reader asked for.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::context_treemap::{ContextBlock, ContextTreemap};

struct BudgetView {
    after: bool,
}

impl Render for BudgetView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let handle = cx.entity();
        let blocks = vec![
            ContextBlock::new("prompt", "Instructions", "Support playbook", 4_800),
            ContextBlock::new("log", "Tool results", "Server log tail", 33_000).compacts_to(2_600),
            ContextBlock::new("thread", "Conversation", "Customer thread", 22_500)
                .compacts_to(5_200),
        ];
        ContextTreemap::new("support-context", blocks, 96_000)
            .after(self.after)
            .on_view(move |after, _window, cx| {
                handle.update(cx, |this, cx| {
                    this.after = after;
                    cx.notify();
                })
            })
    }
}
```

### While compacting

To show a compaction in progress, render the after view and lower the
sizes of the squeezed items as the work proceeds. Each render draws the
blocks at the sizes you pass, so the boxes follow your numbers.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::context_treemap::{ContextBlock, ContextTreemap};

fn squeezing(progress: f32) -> impl IntoElement {
    let full = 52_000_u32;
    let target = 6_000_u32;
    let now = full - ((full - target) as f32 * progress.clamp(0., 1.)) as u32;
    let blocks = vec![
        ContextBlock::new("setup", "Instructions", "Planner setup", 5_100),
        ContextBlock::new("history", "Conversation", "Earlier turns", now).compacts_to(target),
    ];
    ContextTreemap::new("compacting", blocks, 120_000).after(true)
}
```

### Open a part

Clicking a box calls `on_select` with its id, and clicking the free area
calls it with `None`. Store the id and hand it back through `selected` to
highlight the box and print its details below the map.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::context_treemap::{ContextBlock, ContextTreemap};

struct Inspector {
    picked: Option<SharedString>,
}

impl Render for Inspector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let handle = cx.entity();
        let blocks = vec![
            ContextBlock::new("spec", "Files", "Design spec", 12_700),
            ContextBlock::new("diff", "Tool results", "Pending diff", 9_300),
        ];
        ContextTreemap::new("inspector", blocks, 64_000)
            .selected(self.picked.clone())
            .on_select(move |id, _window, cx| {
                handle.update(cx, |this, cx| {
                    this.picked = id.cloned();
                    cx.notify();
                })
            })
    }
}
```

## API Reference

### ContextTreemap

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ContextTreemap::new` | `(impl Into<ElementId>, Vec<ContextBlock>, u32)` | none | The id, every item in the order the boxes sit, and the budget in tokens. |
| `after` | `bool` | `false` | Draw the budget as it would be after compaction. |
| `selected` | `Option<SharedString>` | `None` | The id of the highlighted box, described under the map. |
| `on_select` | `Fn(Option<&SharedString>, &mut Window, &mut App)` | none | A box was clicked; `None` for the free area. |
| `on_view` | `Fn(bool, &mut Window, &mut App)` | none | The Now or After compaction switch was clicked, with the view wanted. |
| `Styled` methods | `StyleRefinement` | none | Size and spacing of the outer card. |

### ContextBlock

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ContextBlock::new` | `(id, kind, label, u32)` | none | One item: its id, the kind it groups under, its label and its tokens. |
| `compacts_to` | `u32` | `None` | The size it would shrink to; capped at its current size. |
| `size` | `fn(&self, bool) -> u32` | none | Its size now, or after compaction when given `true`. |

Two helpers come with the module: `kinds` totals the blocks per kind in
the order they appear, and `tokens_words` writes a count short, such as
`12.4k`. See the [`ContextTreemap`] source.

[`ContextTreemap`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/context_treemap.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the agent picker, the boxes, free space and the view switch |
| `Enter` / `Space` | Selects the focused box |
| `Down` / `Right` | On a box: moves to the next box and selects it |
| `Up` / `Left` | On a box: moves to the box before and selects it |
| `Home` / `End` | On a box: moves to the first or the last box and selects it |
| `Escape` | On a box: clears the selection, through `on_select(None)`; with nothing selected, lets go of focus |

## Accessibility

- Every box is a button named after its label and token count, and says
  when it has been compacted; the selected one is marked as selected
- The free area is a button too, named with the tokens still unused
- The used and free counts are written out in the header, so colour is
  never the only cue

## Motion

- A box brightens while the pointer rests on it, and stays stronger once
  selected
- Switching views redraws the columns at their new widths in one step
- Shrunk items take a dashed outline in their own colour in the after view

## Responsive behavior

- The map keeps a fixed height and fills the width of its card, up to a
  comfortable maximum
- Boxes too small for their label stay blank rather than show a clipped
  one; the details line under the map names whatever is selected
- The header wraps, so the switch drops below the counts in a narrow space
- Colours come from the theme, so light and dark follow the app

## Notes

- Pass the full list of blocks on every render; ids tie each box to its
  item across renders
- Put the stable parts, such as instructions, first and the growing ones
  last, so the steady columns stay where readers expect them
- A total above the budget turns the header note into an over-budget
  warning in the danger colour

## Related

- Context usage grid: the same budget as a field of cells, one per slice
  of tokens
- Usage meter: plan usage and credits with limits, for a single fill level
- Trace timeline: where the time of a run goes, step by step
- Memory manager panel: what an assistant keeps from one session to the
  next

## Guides

- Show the remaining room as plainly as the used room: the free area is
  the number people act on
- Offer compaction next to the view that shows what it would save, so the
  choice is made with the numbers in sight
