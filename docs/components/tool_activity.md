# Tool activity

A card that plots an agent's tool use across recent days as a grid of
dots. Each tool has a row and each day a column; a dot takes its tool's
color, stronger on busier days, and the header sums up today's calls and
the total.

## Overview

`ToolActivity` takes a list of `ActivityTool` rows and a list of
`ActivityDay` columns, oldest first, with the last day standing for today.
A dot's strength is relative to the peak day of that same tool, so a tool
that is rarely called still shows up, and a day with no calls shows an
empty dot.
Totals are written short once they grow, such as 12.4k or 1.29M. An
optional button at the top right opens whatever detail view you have.

## When to use

- Seeing at a glance which tools an agent reached for over the last couple
  of weeks, and how busy it was.
- A tile on an agent dashboard, beside other chart cards, refreshed while
  the current day fills up.

## When not to use

- Showing the permissions an agent has been given.
- Following a single run call by call: a trace view or a tool call card
  does that.

## Usage

Name the tools, then add one day per column with the calls for each tool
id. A tool missing from a day counts as zero.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::tool_activity::{ActivityDay, ActivityTool, ToolActivity};

fn open_tool_log(_window: &mut Window, _cx: &mut App) {}

fn support_agent_tools() -> impl IntoElement {
    let tools = [
        ActivityTool::new("kb", "Help centre"),
        ActivityTool::new("orders", "Order lookup"),
        ActivityTool::new("refund", "Refunds"),
    ];
    let days = [
        ActivityDay::new("Mon").count("kb", 64).count("orders", 30),
        ActivityDay::new("Tue")
            .count("kb", 51)
            .count("orders", 44)
            .count("refund", 3),
        ActivityDay::new("Wed").count("kb", 70).count("orders", 18),
        ActivityDay::new("Thu").count("kb", 12).count("refund", 9),
    ];
    ToolActivity::new("support-tools", tools, days)
        .title("Support agent")
        .on_action("View log", open_tool_log)
}
```

## Examples

### Something other than calls

`unit` names what a count is, and `color` pins a tool to a color of its
own instead of the next one from the palette.

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::*;
use isonomic_ui_extra::tool_activity::{ActivityDay, ActivityTool, ToolActivity};

fn tokens_by_model(cx: &App) -> impl IntoElement {
    let tools = [
        ActivityTool::new("large", "Large model").color(cx.theme().magenta),
        ActivityTool::new("small", "Small model").color(cx.theme().cyan),
    ];
    let days = (1..=10).map(|day| {
        ActivityDay::new(format!("Dec {day}"))
            .count("large", 18_000 * day)
            .count("small", 260_000 - 9_000 * day)
    });
    ToolActivity::new("model-tokens", tools, days)
        .title("Tokens by model")
        .unit("tokens")
}
```

## API reference

### ToolActivity

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ToolActivity::new` | `impl Into<ElementId>`, `impl IntoIterator<Item = ActivityTool>`, `impl IntoIterator<Item = ActivityDay>` | none | An id, the tools top to bottom and the days oldest first; the last day is today. |
| `title` | `impl Into<SharedString>` | `"Tool activity"` | The heading of the card. |
| `unit` | `impl Into<SharedString>` | `"calls"` | What a count is. |
| `names` | `bool` | `false` | Names every tool with its total beside its dots; without it, the dot under the pointer names its tool. |
| `on_action` | `impl Into<SharedString>`, `Fn(&mut Window, &mut App)` | none | A button at the top right with this label; it shows only when set. |
| `Styled` methods | | | Refine the card; it is at most 520 pixels wide. |

### ActivityTool and ActivityDay

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ActivityTool::new` | `impl Into<SharedString>`, `impl Into<SharedString>` | none | An id and the name shown on the row. |
| `ActivityTool::color` | `Hsla` | next palette color | Keeps the tool's color fixed whatever its row. |
| `ActivityDay::new` | `impl Into<SharedString>` | none | A day's label; keep labels distinct. |
| `ActivityDay::count` | `impl Into<SharedString>`, `u64` | none | Adds calls for a tool id; repeated ids add up. |

The helpers `compact`, which writes 128000 as 128k, and `strengths`, which
turns a tool's counts into dot strengths, are public too.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves into the grid, which is one stop, and on to the action button |
| `Left` / `Right` | Moves to the previous or next day; the first press lands on today |
| `Up` / `Down` | Moves to the tool above or below |
| `Home` / `End` | Moves to the oldest day, or to today |
| `Escape` | Lets go of the picked dot; with none picked, leaves the grid |

## Accessibility

- The grid is a single tab stop. Its name sums up the total, today's count
  and the size of the grid, and the picked dot is its description: tool,
  day and count.
- The line under the title says the same in plain text, so the dots are
  never the only place the numbers show.

## Motion

- The dots appear in a quick diagonal wave when the card is first drawn.
- Picking a dot dims everything that is neither on its day nor on its
  tool.

## Responsive behavior

- The dots share out the width of the card, which grows up to 520 pixels.
- The two oldest days fade at the left edge, and every other day is
  labelled, counting back from today.
- Colors come from the active theme, light or dark.

## Notes

- Eight palette colors are used before they repeat; pass `color` to pin a
  tool to one color on every card.
- Dot strength is relative per tool, never across tools.
- Ten to twenty-one days and up to six tools read best: about a fortnight
  at a glance.

## More notes

- Rebuild the card with a fresh last day as today's calls arrive; the
  picked dot is kept between draws.
- Totals in the header are shortened as they grow, so the header keeps the
  same width.

## Related

- [Tool activity source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/tool_activity.rs)
- [Agent timeline lanes](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_timeline_lanes.rs):
  several agents' work over time, one lane each.
- [Trace timeline](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/trace_timeline.rs):
  the spans of one run in order.
