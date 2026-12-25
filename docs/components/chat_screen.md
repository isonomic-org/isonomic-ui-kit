# Chat screen

A whole chat application put together from kit parts: the conversation
history down the side, a thread of turns whose answers can carry reasoning,
sources and follow-up questions, the model picker in the header, and a
composer with ways of working and a tray showing what is in context.

The screen is not one type. It is a layout you build in your own view from
`ConversationList`, `ChatThread`, `StreamedAnswer`, `ModelPicker` and
`PromptComposer`, all from the `isonomic-ui-extra` crate.

## Usage

Keep the history list and the composer as entities in your view, listen
to their events, and build the thread from your own turns on every render.
Connect the composer's `Submit` and `Stop` events to whatever runs your
assistant, and the list's `Select` and `New` events to your store of chats.

```rust
use isonomic_ui::component::{ActiveTheme as _, h_flex, v_flex};
use isonomic_ui::*;
use isonomic_ui_extra::chat_thread::{CHAT_COLUMN_WIDTH, ChatThread, Speaker, ThreadMessage};
use isonomic_ui_extra::conversation_list::{Conversation, ConversationList, ConversationListEvent};
use isonomic_ui_extra::prompt_composer::{PromptComposer, PromptComposerEvent};

struct Turn {
    id: SharedString,
    speaker: Speaker,
    text: SharedString,
    at: i64,
}

struct ChatScreen {
    now: i64,
    history: Entity<ConversationList>,
    composer: Entity<PromptComposer>,
    turns: Vec<Turn>,
    answering: bool,
    _events: Vec<Subscription>,
}

impl ChatScreen {
    fn new(
        now: i64,
        chats: Vec<Conversation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let history = cx.new(|cx| ConversationList::new("history", chats, now, window, cx));
        let composer = cx.new(|cx| PromptComposer::new("Message the assistant", window, cx));
        let events = vec![
            cx.subscribe(&history, |this, _, event, cx| match event {
                ConversationListEvent::Select(id) => this.open_chat(id.clone(), cx),
                ConversationListEvent::New => this.start_chat(cx),
                _ => {}
            }),
            cx.subscribe(&composer, |this, _, event, cx| match event {
                PromptComposerEvent::Submit { text, .. } => this.send(text.clone(), cx),
                PromptComposerEvent::Stop => this.stop(cx),
                _ => {}
            }),
        ];
        Self {
            now,
            history,
            composer,
            turns: Vec::new(),
            answering: false,
            _events: events,
        }
    }

    fn send(&mut self, text: SharedString, cx: &mut Context<Self>) {
        let id = format!("turn-{}", self.turns.len()).into();
        self.turns.push(Turn {
            id,
            speaker: Speaker::Person,
            text,
            at: self.now,
        });
        self.answering = true;
        self.composer
            .update(cx, |composer, cx| composer.set_busy(true, cx));
        cx.notify();
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.answering = false;
        self.composer
            .update(cx, |composer, cx| composer.set_busy(false, cx));
        cx.notify();
    }

    fn open_chat(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.turns.clear();
        self.history
            .update(cx, |list, cx| list.set_active(Some(id), cx));
        cx.notify();
    }

    fn start_chat(&mut self, cx: &mut Context<Self>) {
        self.turns.clear();
        cx.notify();
    }
}

impl Render for ChatScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let messages = self
            .turns
            .iter()
            .map(|turn| {
                ThreadMessage::new(turn.id.clone(), turn.speaker, turn.text.clone(), turn.at)
            })
            .collect();
        h_flex()
            .size_full()
            .child(
                v_flex()
                    .w(px(260.))
                    .h_full()
                    .p_2()
                    .bg(theme.sidebar)
                    .border_r_1()
                    .border_color(theme.border)
                    .child(self.history.clone()),
            )
            .child(
                v_flex()
                    .flex_1()
                    .h_full()
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(ChatThread::new("thread", messages).bare().now(self.now, 0)),
                    )
                    .child(
                        div()
                            .w_full()
                            .max_w(CHAT_COLUMN_WIDTH)
                            .mx_auto()
                            .px_4()
                            .pb_4()
                            .child(self.composer.clone()),
                    ),
            )
    }
}
```

An answer can be any element. Pass a `StreamedAnswer` entity as a turn's
`content` to show the reasoning, the cited sources and follow-up questions
under it:

```rust
use isonomic_ui::*;
use isonomic_ui_extra::chat_thread::{Speaker, ThreadMessage};
use isonomic_ui_extra::streamed_answer::{AnswerSource, StreamedAnswer};

fn cited_answer(cx: &mut App) -> Entity<StreamedAnswer> {
    cx.new(|cx| {
        StreamedAnswer::new("How long does the paint need between coats?", cx)
            .answer("Leave it **four hours** at room temperature before the second coat [1].")
            .source(AnswerSource::new("Tin label, interior emulsion", "Label"))
            .follow_up("Does cold weather slow it down?")
    })
}

fn answer_turn(answer: Entity<StreamedAnswer>, at: i64) -> ThreadMessage {
    ThreadMessage::new("paint", Speaker::Assistant, "Four hours between coats.", at).content(answer)
}
```

## Props

The screen's pieces and the calls that wire them:

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ConversationList::new` | `(id, Vec<Conversation>, now: i64, &mut Window, &mut Context)` | none | The history column, grouped by date, with search and a new chat button. |
| `ConversationList::active` / `set_active` | `SharedString` / `Option<SharedString>` | none | The chat that is open. |
| `ConversationListEvent::Select` | `SharedString` | | A chat was picked in the history. |
| `ConversationListEvent::New` | | | The new chat button was pressed. |
| `ChatThread::new` | `(id, Vec<ThreadMessage>)` | none | The turns of the open chat, in order. |
| `ChatThread::assistant_name` / `person_name` | `impl Into<SharedString>` | none | The names shown on each side. |
| `ChatThread::now` | `(i64, i32)` | none | The present moment and the reader's UTC offset in minutes, for day and time labels. |
| `ChatThread::bare` | | framed | Drops the thread's own frame so it fills the screen. |
| `ThreadMessage::content` | `impl IntoElement` | the text | Any element in place of the plain text, such as a `StreamedAnswer`. |
| `ThreadMessage::streaming` | `bool` | `false` | Marks the turn as still arriving. |
| `ModelPicker::new` | `impl Into<ElementId>` | none | The model menu for the header. |
| `PromptComposer::new` | `(placeholder, &mut Window, &mut Context)` | none | The composer at the bottom. |
| `PromptComposerEvent::Submit` | `{ text, attachments }` | | A message to send; the field clears itself. |
| `PromptComposerEvent::Stop` | | | Stop was pressed while busy. |
| `PromptComposer::set_busy` | `bool` | `false` | Turns the send button into stop while the assistant answers. |
| `PromptComposer::set_modes` | `(Vec<ComposerMode>, Option<SharedString>)` | none | Ways of working, such as chat, research and plan. |
| `PromptComposer::set_context` | `(Vec<ContextItem>, Option<u64>)` | none | The files in context and the context budget, for the context tray. |

The data behind a screen like this usually takes a shape such as:

```rust
use isonomic_ui::*;
use isonomic_ui_extra::chat_thread::Speaker;
use isonomic_ui_extra::conversation_list::Conversation;
use isonomic_ui_extra::prompt_composer::ContextItem;

struct StoredTurn {
    id: SharedString,
    speaker: Speaker,
    text: SharedString,
    sent_at: i64,
}

struct ChatData {
    chats: Vec<Conversation>,
    open: Option<SharedString>,
    title: SharedString,
    model: SharedString,
    turns: Vec<StoredTurn>,
    follow_ups: Vec<SharedString>,
    in_context: Vec<ContextItem>,
    person: SharedString,
}
```

The screen fills whatever column you give it, so give its parent a
height. The history column has a fixed width; hide it in your own layout
when the window is narrow.

Sources: [`chat_thread.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/chat_thread.rs),
[`conversation_list.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/conversation_list.rs),
[`prompt_composer.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/prompt_composer.rs),
[`streamed_answer.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/streamed_answer.rs),
[`model_picker.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/model_picker.rs)
