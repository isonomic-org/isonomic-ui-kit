# Thinking indicator

A one-line row that tells people an assistant is working, between a
message going out and the first words coming back. A small animated orb
shows what kind of work is going on, and a shimmering label says it in
words. When the work is done the row stays behind as a record, such as
"Thought for 4 seconds".

## Overview

`ThinkingIndicator` takes an `OrbState` for the kind of work: reasoning,
searching, using a tool, waiting on the person, retrying after an error,
or tidying a long conversation. Each state has its own orb motion and a
default label. The label can be your own words, or a list of words the row
rolls through. Marked finished, the orb gives way to a light bulb and the
label stops shimmering; given the reasoning, the finished row becomes a
disclosure that shows it underneath. The orb is also available on its own
as `ActivityOrb`.

## When to use

- The pause after a prompt is sent and before any reply arrives, with one
  line on what the model is doing.
- Agent steps that have real names: searching, reading, running a tool,
  writing.
- Inside a chat bubble or a tool row, where a whole progress panel is more
  than the moment needs.

## When not to use

- When people need to see every step and every source: use a step list or
  a progress view that lists them.
- Loading a page or data that has no steps to name: a skeleton or the
  kit's spinner is calmer.
- Waits shorter than half a second, where the row would only flash.

## Usage

Show the row while the reply is pending and mark it finished when the
first token arrives. You write every word, including how long it took.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::thinking_indicator::{OrbState, ThinkingIndicator};

fn pending_reply(streaming: bool, seconds: u32) -> impl IntoElement {
    let row = ThinkingIndicator::new("pending-reply", OrbState::Reasoning);
    if streaming {
        row.finished(true)
            .label(format!("Thought for {seconds} seconds"))
    } else {
        row.label("Planning the answer\u{2026}")
            .elapsed(format!("{seconds}s"))
    }
}
```

## Examples

### Phases from your stream events

Map each event of your agent stream to a state and a label: reasoning when
the prompt goes out, searching on the first retrieval call, using a tool
while one runs, waiting when an approval is needed.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::thinking_indicator::{OrbState, ThinkingIndicator};

enum Stage {
    Sent,
    Retrieving { files: usize },
    RunningTool(&'static str),
    NeedsApproval,
}

fn stage_row(stage: &Stage) -> impl IntoElement {
    let (state, label) = match stage {
        Stage::Sent => (
            OrbState::Reasoning,
            "Reading your question\u{2026}".to_string(),
        ),
        Stage::Retrieving { files } => (
            OrbState::Searching,
            format!("Looking through {files} files\u{2026}"),
        ),
        Stage::RunningTool(tool) => (OrbState::Using, format!("Running {tool}\u{2026}")),
        Stage::NeedsApproval => (OrbState::Waiting, "Waiting for your go-ahead".to_string()),
    };
    ThinkingIndicator::new("agent-stage", state).label(label)
}
```

### Small, inside a message

The row takes the kit's sizes. Small fits a dense list or a tool row; large
suits an empty conversation.

```rust
use isonomic_ui::component::Sizable as _;
use isonomic_ui::*;
use isonomic_ui_extra::thinking_indicator::{OrbState, ThinkingIndicator};

fn compact_done() -> impl IntoElement {
    ThinkingIndicator::new("inline-done", OrbState::Reasoning)
        .small()
        .finished(true)
        .label("Done")
}

fn welcome_wait() -> impl IntoElement {
    ThinkingIndicator::new("first-reply", OrbState::Reasoning).large()
}
```

## API reference

### ThinkingIndicator

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ThinkingIndicator::new` | `impl Into<ElementId>`, `OrbState` | none | An id and the kind of work. |
| `label` | `impl Into<SharedString>` | the state's default label | What is happening, or once finished, how long it took. |
| `words` | `impl IntoIterator<Item = impl Into<SharedString>>`, `u64` | none | Words to roll through while working, each for that many milliseconds. |
| `elapsed` | `impl Into<SharedString>` | none | The time so far, after the label in quieter text, while working. |
| `finished` | `bool` | `false` | Swaps the orb for a light bulb and stops the shimmer. |
| `reasoning` | `impl IntoElement` | none | Makes the finished row a disclosure that shows this underneath. |
| `default_expanded` | `bool` | `false` | Starts with the reasoning showing. |
| `on_toggle` | `Fn(bool, &mut Window, &mut App)` | none | Runs when the reasoning is shown or hidden, with whether it now shows. |
| `small` / `medium` / `large` | `Sizable` | medium | A 16, 20 or 24 pixel orb beside 12, 13 or 15 pixel text. |
| `Styled` methods | | | Refine the row. |

## More API reference

### ActivityOrb and OrbState

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ActivityOrb::new` | `impl Into<ElementId>`, `OrbState` | none | The orb alone, 20 pixels across. |
| `ActivityOrb::size` | `f32` | `20.0` | Its width in pixels, at least 12. |
| `ActivityOrb::color` | `Hsla` | theme foreground | Draws it in another color. |
| `OrbState::default_label` | `&'static str` | | The label a row shows when you give none. |
| `OrbState::period` | `f32` | | Seconds for one cycle of the orb's motion. |

```rust
use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::*;
use isonomic_ui_extra::thinking_indicator::{ActivityOrb, OrbState};

fn retry_badge(cx: &App) -> impl IntoElement {
    ActivityOrb::new("sync-retry", OrbState::Retrying)
        .size(28.)
        .color(cx.theme().warning)
}
```

## Accessibility

- The row is a status, so screen readers hear the label, followed by the
  time so far when there is one.
- With `words`, the label (or the state's default) stays the spoken name,
  so the rolling words are not read one by one.
- A row with reasoning is a disclosure button: reached with Tab, pressed
  with Enter or Space, and announced as expanded or collapsed.

## Motion

- Each state has its own orb: three dots circling for reasoning, an arc
  sweeping a ring for searching, a pulse leaving a core for a tool, a ring
  that breathes while waiting, a broken ring turning for a retry, and rings
  closing in while the conversation is tidied.
- A lighter band sweeps across the label while work goes on.
- Rolling words come up from below, one every interval.
- Under reduced motion the orb holds still, the label does not shimmer and
  the words switch at once.

## Responsive behavior

- The row is as wide as its label and stays on one line, so keep labels to
  a few words.
- Colors come from the active theme, light or dark.

## Notes

- Drive the state and label from real events, such as tool calls,
  retrieval and the first token; a fixed list of `words` is a fallback for
  when you have none.
- Mark the row finished when the answer starts streaming, then keep it
  above the answer as a record of how long the thinking took.

## Related

- [Thinking indicator source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/thinking_indicator.rs)
- [Shimmer](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/shimmer.rs):
  the shimmering text the label is drawn with.
- [Tool activity](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/tool_activity.rs):
  the tool calls an assistant makes while it works.

## Guides

- Keep the space the reply will take steady: put the row where the first
  words will appear, so the page does not jump when they arrive.
- When the assistant runs tools, show each call as its own row and keep the
  indicator for the thinking in between.

## Usage with your data

For a plain wait with no phases, roll through a few words. For a spinner
with a visible label, use the kit's `Spinner` beside your own text.

```rust
use isonomic_ui::component::spinner::Spinner;
use isonomic_ui::component::{Sizable as _, h_flex};
use isonomic_ui::*;
use isonomic_ui_extra::thinking_indicator::{OrbState, ThinkingIndicator};

fn drafting() -> impl IntoElement {
    ThinkingIndicator::new("drafting", OrbState::Reasoning)
        .words(["Outlining", "Drafting", "Polishing"], 1500)
}

fn loading_history() -> impl IntoElement {
    h_flex()
        .gap_2()
        .items_center()
        .child(Spinner::new().small())
        .child("Fetching earlier messages")
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `small` / `medium` / `large` | `Sizable` | medium | The row's size. |
| `label` | `impl Into<SharedString>` | the state's default label | The spoken name, and the visible text when no words are given. |
| `words` | words, `u64` interval | none | Words to cycle through, each coming up from below. |
| `elapsed` | `impl Into<SharedString>` | none | The time so far, shown while working. |

## Agent activity

Use `ThinkingIndicator::with_orb(id, orb)` to show a 20 px agent orb in
the status row. The activity supplies a default label. You can also call
`.orb(orb)` on an existing indicator and supply your own `.label(...)`.
The status row owns the spoken name, so leave the orb itself unlabelled.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::{
    orb::{AgentOrb, AgentOrbState},
    thinking_indicator::ThinkingIndicator,
};

fn status() -> impl IntoElement {
    ThinkingIndicator::with_orb("reply", AgentOrb::new(AgentOrbState::Reasoning))
        .label("Thinking…")
}
```
