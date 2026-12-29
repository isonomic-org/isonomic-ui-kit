# Agent message stream

`AgentMessageStream` shows the conversation the agents of a run hold with
one another. Every message names its sender, the participant it was meant
for and the time it was sent, with mentions picked out in the text. Quiet
status lines from the system sit between the messages, a row of chips
narrows the log to one participant, and a composer at the foot sends a
note into the stream, with `@` opening a picker of participants.

## When to use

- Letting people read what the agents of one run actually tell each other,
  beyond the bare fact that one started another
- Runs where a person steps in: the composer writes into the same stream,
  and `@` names the agent the note is for
- Live runs, where your runtime pushes each new message as it arrives

## When not to use

- Seeing who started whom at a glance: use the agent run tree
- Comparing the agents' activity along a shared clock: use a timeline
  with one lane per agent
- A conversation between one person and one assistant: use the chat thread
  with the prompt composer
- Work from many runs that is waiting on someone: use the task inbox
  board

## Usage

The stream is an entity: create it with the participants, give it the
messages so far with `set_messages`, and render it as a child of your view.
A message without a sender, made with `StreamMessage::status`, draws as a
centred line between rules.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_message_stream::{
    AgentMessageStream, Participant, ParticipantKind, StreamMessage,
};

struct RunChat {
    stream: Entity<AgentMessageStream>,
}

impl RunChat {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let team = vec![
            Participant::new("planner", "Planner", ParticipantKind::Agent),
            Participant::new("writer", "Writer", ParticipantKind::Agent),
            Participant::new("sam", "Sam", ParticipantKind::Person),
        ];
        let stream = cx.new(|cx| {
            let mut stream = AgentMessageStream::new(team, window, cx);
            stream.set_messages(
                vec![
                    StreamMessage::status("start", "Run started at 09:14"),
                    StreamMessage::new("p1", "planner", "@Writer draft the release notes.")
                        .to("writer")
                        .when("09:14"),
                    StreamMessage::new("w1", "writer", "Drafting now, three sections.")
                        .to("planner")
                        .when("09:15"),
                ],
                cx,
            );
            stream
        });
        Self { stream }
    }
}

impl Render for RunChat {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w_full().child(self.stream.clone())
    }
}
```

## Examples

### A composer under the stream

The composer is always there. Subscribe to `MessageStreamEvent::Send` to get
the text and the ids of the participants it mentions, then append the note
yourself with `push`: the stream does not add it on its own.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_message_stream::{
    AgentMessageStream, MessageStreamEvent, Participant, ParticipantKind, StreamMessage,
};

struct Composing {
    stream: Entity<AgentMessageStream>,
    sent: usize,
    _send: Subscription,
}

impl Composing {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let team = vec![
            Participant::new("triage", "Triage", ParticipantKind::Agent),
            Participant::new("ines", "Ines", ParticipantKind::Person),
        ];
        let stream = cx.new(|cx| AgentMessageStream::new(team, window, cx));
        let send = cx.subscribe(&stream, |this: &mut Self, stream, event, cx| {
            if let MessageStreamEvent::Send { text, mentions } = event {
                this.sent += 1;
                let id = format!("ines-{}", this.sent);
                let mut note = StreamMessage::new(id, "ines", text.clone()).when("now");
                if let Some(first) = mentions.first() {
                    note = note.to(first.clone());
                }
                stream.update(cx, |stream, cx| stream.push(note, cx));
            }
        });
        Self {
            stream,
            sent: 0,
            _send: send,
        }
    }
}
```

### A question for a person

Address a message to a person with `to`, and mention them in the text so
their name stands out. The header reads "Planner → Sam".

```rust
use isonomic_ui_extra::agent_message_stream::StreamMessage;

fn ask_sam() -> StreamMessage {
    StreamMessage::new(
        "q1",
        "planner",
        "@Sam should the notes mention the price change?",
    )
    .to("sam")
    .when("09:21")
}
```

### Pick one agent from outside

The chips above the log filter it to everything from or to one participant,
with status lines kept. Set the same filter from your own code with
`set_filter`, for example when someone selects an agent in a tree beside
the stream; `None` shows everyone again. Each chip press is reported as
`MessageStreamEvent::Filter`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_message_stream::AgentMessageStream;

fn follow_agent(stream: &Entity<AgentMessageStream>, agent: Option<SharedString>, cx: &mut App) {
    stream.update(cx, |stream, cx| stream.set_filter(agent, cx));
}
```

## API reference

### AgentMessageStream

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(Vec<Participant>, &mut Window, &mut Context<Self>)` | none | Creates the stream for these participants, with an empty log and its composer. |
| `set_messages` | `(Vec<StreamMessage>, cx)` | empty | Replaces the log, oldest message first. |
| `push` | `(StreamMessage, cx)` | none | Adds one message at the end. |
| `set_filter` | `(Option<SharedString>, cx)` | `None` | Shows only messages from or to this participant id. |
| `set_me` | `(Option<SharedString>, cx)` | `None` | Which participant is the reader; their messages sit on the right. |
| `set_live` | `(bool, cx)` | `false` | Shows a Live mark at the end of the chips. |
| `MessageStreamEvent::Send` | `{ text, mentions }` | none | Emitted when the composer sends; `mentions` holds participant ids. |
| `MessageStreamEvent::Filter` | `Option<SharedString>` | none | Emitted when a chip changes the filter. |

The stream also implements `Focusable`: focusing it puts the caret in the
composer.

## More props

The values the stream is built from.

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Participant::new` | `(id, handle, ParticipantKind)` | none | Someone in the stream. The handle is the name typed after `@`, without spaces. |
| `ParticipantKind` | `Agent`, `Person` | none | Draws a bot or a person mark beside their messages and in the picker. |
| `StreamMessage::new` | `(id, from, text)` | none | A message from a participant id. |
| `StreamMessage::status` | `(id, text)` | none | A system line with no sender. |
| `StreamMessage::to` | `impl Into<SharedString>` | none | The participant id it was meant for, shown after an arrow. |
| `StreamMessage::when` | `impl Into<SharedString>` | empty | The time as you want it written. |
| `StreamMessage::reply_to` | `impl Into<SharedString>` | none | The id of the message this answers, quoted above the text. |
| `StreamMessage::tool` | `impl Into<SharedString>` | none | A tool used for it, shown under the text. |
| `StreamMessage::file` | `impl Into<SharedString>` | none | A file passed along, shown under the text. |

Helpers for your own composer logic are public too: `typing_mention`,
`mention_matches`, `mentions_in` and `mention_ranges`.

The source is in [`agent_message_stream.rs`].

[`agent_message_stream.rs`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_message_stream.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the filter chips, then to the composer and its Send button |
| `@` | In the composer, opens the participant picker; letters typed after it filter the list |
| `Up` / `Down` | Moves through the picker while it is open |
| `Enter` | Completes the highlighted mention while the picker is open, otherwise sends |
| `Shift+Enter` | Starts a new line in the composer |
| `Escape` | On a filter chip, goes back to everyone; otherwise lets go of focus |

## Accessibility

- Each filter chip is a tab named "Show" followed by the participant, and
  reports whether it is selected
- The composer is labelled "Message to the stream" and the send button
  "Send to the stream"
- The highlighted entry of the picker is marked as selected
- Mentions are coloured and tinted, and the sender and receiver are written
  out as words, so nothing relies on color alone

## Motion

- Messages appear at once as they are pushed; nothing slides or fades
- The picker opens above the composer as soon as `@` is typed and closes
  when the mention is complete

## Responsive behavior

- The stream fills its container up to 620 pixels wide
- The filter chips wrap onto more rows when there are many participants
- The composer grows from one to four lines as the note gets longer
- Colors come from the active theme, so light and dark themes work without
  extra setup

## Implementation notes

- Pass the whole log with `set_messages` when your history changes, or
  `push` each new message from a live run
- Append the note from `MessageStreamEvent::Send` yourself, from the person
  who wrote it
- Use the participant ids, not the handles, in `from` and `to`
- Use `StreamMessage::status` for lines such as "Run started" or "Waiting
  for approval"

## Related

- [Agent run tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_run_tree.rs):
  the lead agent and the helpers it started, with status, cost and time
- [Task inbox board](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/task_inbox_board.rs):
  background tasks from many runs in one list
- [Prompt composer](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/prompt_composer.rs):
  a composer with modes, context and a send button for a single assistant
- [Thinking indicator](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/thinking_indicator.rs):
  a small working state while an assistant replies
