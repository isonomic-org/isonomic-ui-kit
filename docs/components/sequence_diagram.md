# Sequence diagram

One run drawn as a sequence diagram: a column with a dashed lifeline for
each participant, such as you, the agents and the tools they call, and one
arrow per message from one lifeline to another, each on its own row. Replies
are dashed, a message to oneself loops back, and the newest message is lit
in the accent colour as it arrives, so a diagram fed live reads like a
conversation.

## When to use

- Showing who talked to whom during one run, message by message
- Debugging a run with several agents: which request was answered by which
  reply, and where a call came back with bad news
- Watching a run live, each new message fading in on arrival

## When not to use

- Durations drawn against a clock: use a timeline or waterfall
- Lots of agents across hours of work: use lanes, one per agent
- The structure of a team of agents rather than its messages: use a tree
  or an org chart

## Usage

Pass the participants as `(id, name)` pairs, left to right, and the
messages in the order they were sent. Each message names its sender and
receiver by id.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::sequence_diagram::{SequenceDiagram, SequenceMessage};

fn refund_run() -> impl IntoElement {
    let participants: Vec<(SharedString, SharedString)> = vec![
        ("you".into(), "You".into()),
        ("desk".into(), "Support agent".into()),
        ("billing".into(), "Billing API".into()),
    ];
    let messages = vec![
        SequenceMessage::new("you", "desk", "Refund order 5512"),
        SequenceMessage::new("desk", "billing", "Look up order 5512"),
        SequenceMessage::new("billing", "desk", "Paid by card, 84.00").reply(),
        SequenceMessage::new("desk", "billing", "Refund 84.00"),
        SequenceMessage::new("billing", "desk", "Refund issued").reply(),
        SequenceMessage::new("desk", "you", "Done, it lands in 3 days").reply(),
    ];
    SequenceDiagram::new("refund-run", participants, messages)
}
```

A message whose sender or receiver is not among the participants is left
out of the drawing.

## Examples

### Stream messages from your orchestrator

Keep the messages in your view and push each one as it happens. The newest
message is always the lit one, and it fades in when it arrives.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::sequence_diagram::{SequenceDiagram, SequenceMessage};

struct LiveRun {
    participants: Vec<(SharedString, SharedString)>,
    messages: Vec<SequenceMessage>,
}

impl LiveRun {
    fn record(&mut self, message: SequenceMessage, cx: &mut Context<Self>) {
        self.messages.push(message);
        cx.notify();
    }
}

impl Render for LiveRun {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        SequenceDiagram::new("live-run", self.participants.clone(), self.messages.clone())
    }
}
```

### Retries and work on its own

A message from a participant to itself loops back to its own lifeline. Use
it for work done alone, such as a retry or a step that needs no one else.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::sequence_diagram::{SequenceDiagram, SequenceMessage};

fn crawl_with_retry() -> impl IntoElement {
    let participants: Vec<(SharedString, SharedString)> = vec![
        ("crawler".into(), "Crawler".into()),
        ("site".into(), "Docs site".into()),
    ];
    let messages = vec![
        SequenceMessage::new("crawler", "site", "GET /pricing"),
        SequenceMessage::new("site", "crawler", "503, try later").reply(),
        SequenceMessage::new("crawler", "crawler", "Wait 2 s and retry"),
        SequenceMessage::new("crawler", "site", "GET /pricing"),
        SequenceMessage::new("site", "crawler", "200, 18 KB").reply(),
    ];
    SequenceDiagram::new("crawl", participants, messages)
}
```

### What a row shows

Each row carries the message's number and its label above the arrow, cut
off with an ellipsis when it is long. Keep labels to a few words, such as a
call with its main argument or a result in brief.

### Responding to a selected message

Clicking a message calls `on_select` with its place in the list. Pass the
selection back with `selected` to keep it lit, and show the details in a
panel of your own.

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::sequence_diagram::{SequenceDiagram, SequenceMessage};

struct RunInspector {
    participants: Vec<(SharedString, SharedString)>,
    messages: Vec<SequenceMessage>,
    picked: Option<usize>,
}

impl Render for RunInspector {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let detail = self
            .picked
            .and_then(|ix| self.messages.get(ix))
            .map(|m| format!("{} sent {}: {}", m.from, m.to, m.label))
            .unwrap_or_else(|| "Click a message to see it here.".into());
        v_flex()
            .gap_3()
            .child(
                SequenceDiagram::new(
                    "inspected",
                    self.participants.clone(),
                    self.messages.clone(),
                )
                .selected(self.picked)
                .on_select(move |ix, _, cx| {
                    view.update(cx, |this, cx| {
                        this.picked = Some(ix);
                        cx.notify();
                    })
                }),
            )
            .child(detail)
    }
}
```

## API reference

### SequenceDiagram

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, Vec<(SharedString, SharedString)>, Vec<SequenceMessage>)` | none | The participants as id and name, and the messages in order. |
| `selected` | `Option<usize>` | none | The selected message by its place in the list; it is lit like the newest. |
| `on_select` | `Fn(usize, &mut Window, &mut App)` | none | Called with the place of a clicked message. |
| `title` | `impl Into<SharedString>` | none | A heading for the card. |
| `running` | `bool` | `false` | Whether the run is still going; the header then says how many are working. |
| `Styled` methods | GPUI styles | none | Width, margin and other styles of the card. |

### SequenceMessage

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(from, to, label)` | a call | Sender and receiver ids and a short label. |
| `reply` | none | `false` | Marks it as an answer, drawn with a dashed line. |
| `at` | `Duration` | none | When it was sent, counted from the start; shown at the left. |
| `from` / `to` / `label` / `reply` | public fields | none | Read the message back, for example in a details panel. |

`lifeline_at(index, count)` gives where a participant's lifeline sits, from
0 to 1 across, for drawings of your own that line up with it.

## Keyboard interactions

| Key | What it does |
| --- | --- |
| `Tab` | Moves through the participants, then the messages |
| `Enter` / `Space` | Selects the focused message, or picks out the focused participant's messages |
| `Down` / `Up` | Moves to the next or the previous message; from a participant, to the first message |
| `Left` / `Right` | Moves between the participants |
| `Escape` | Lets go of the picked participant; with none picked, leaves the diagram |

## Accessibility

- The diagram is a group named by its size, such as "Sequence of 6
  messages between 3"
- Each message is a button named with sender, receiver and label, such as
  "desk to billing: Refund 84.00", and the selected one is marked as
  selected
- Replies are dashed and loops turn back, so the kind of message never
  depends on colour alone

## Motion

- The newest message's label fades in over 400 ms as it arrives, and its
  arrow is drawn in the accent colour
- Older messages settle into the quiet colour as new ones come in

## Responsive behavior

- Columns share the width evenly. Each needs at least 140 px; below that
  the diagram scrolls sideways instead of squeezing
- The card grows to at most 760 px wide
- Rows have a fixed height, so earlier rows stay put when a message is
  added; the diagram just gets taller
- Colours come from the active theme, so light and dark themes need no extra
  work

## Implementation notes

- Give every participant a stable id and use it in the messages
- Pass messages in the order they happened, and mark answers with `reply()`
- Keep labels short; put the full arguments or result in your own panel
  next to the diagram
- Four or five participants fit the card's full width comfortably; more
  scroll sideways

## Related

- [Agent timeline lanes](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_timeline_lanes.rs):
  agents over time, one lane each
- [Source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/sequence_diagram.rs)
  of the sequence diagram
