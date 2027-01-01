# Chat thread

The scrolling body of a conversation: the person's turns and the
assistant's turns in order, grouped by speaker, with a pill for each new
day, a mark where the unread turns begin and a button back to the newest
turn.

## Overview

`ChatThread` lays out a list of `ThreadMessage` values, oldest first.
Message text is set in the serif on 20px lines. The assistant's turns take
the width of the column as plain text, with a row under each one: whatever
`ThreadMessage::below` holds (the reply's actions, task or file chips), set
in the sans, then the model and the time. `headers(true)` puts back a
header row over each run of assistant turns: a small mark, the name, then
the model and the time. The person's turns sit at the far edge in a softly
filled bubble, with no header. Tables in a reply drawn with the kit's text
view go through `reply_text(view, cx)`: full width, hairlines between rows only,
a 12/16 muted header and sans 13/20 cells with a medium first column. While the reader
is at the end, the thread follows new turns; once they scroll up, a "Jump
to latest" button appears and counts what has arrived since. A turn still
being written ends in a pulsing bar.

It comes in two densities: comfortable, and dense, with tighter spacing
for side panels.

## Usage

Turn your own records into `ThreadMessage` values and hand them to the
thread on every render. A turn can carry any element in place of its text,
such as a card or a table.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::chat_thread::{ChatThread, Speaker, ThreadMessage};

struct Note {
    id: SharedString,
    from_me: bool,
    body: SharedString,
    sent_at: i64,
    in_progress: bool,
}

struct Conversation {
    notes: Vec<Note>,
    last_seen: Option<SharedString>,
    now: i64,
}

impl Render for Conversation {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let turns = self
            .notes
            .iter()
            .map(|note| {
                let speaker = if note.from_me {
                    Speaker::Person
                } else {
                    Speaker::Assistant
                };
                ThreadMessage::new(note.id.clone(), speaker, note.body.clone(), note.sent_at)
                    .streaming(note.in_progress)
            })
            .collect();
        let thread = ChatThread::new("support-chat", turns)
            .assistant_name("Helpdesk")
            .now(self.now, 0)
            .height(px(440.));
        match self.last_seen.clone() {
            Some(id) => thread.unread_from(id),
            None => thread,
        }
    }
}
```

### Filling the page

`bare` drops the frame so the thread is only its scrolling area and fills
its parent. Pair it with `bottom_inset` when a composer floats over the
end of the thread; the jump button then sits above the composer.

In a wide pane the turns stay in a centred column 672 px wide at most
(`CHAT_COLUMN_WIDTH`). Give a composer under the thread the same
`max_w(CHAT_COLUMN_WIDTH)` so the two line up; `column_width(None)` lets the
turns fill the pane.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::chat_thread::{ChatThread, Density, Speaker, ThreadMessage};

fn side_panel(now: i64) -> impl IntoElement {
    let turns = vec![
        ThreadMessage::new("q", Speaker::Person, "Which branch is deployed?", now - 90),
        ThreadMessage::new(
            "a",
            Speaker::Assistant,
            "release/4.2, since this morning.",
            now - 60,
        ),
    ];
    div().size_full().child(
        ChatThread::new("panel-chat", turns)
            .bare()
            .density(Density::Dense)
            .bottom_inset(px(72.))
            .now(now, 120)
            .twenty_four_hour(true),
    )
}
```

### Moving the thread yourself

Give the thread a `ScrollHandle` you own to scroll it from your code, for
example back to the first turn.

```rust
use isonomic_ui::component::button::Button;
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::chat_thread::{ChatThread, Speaker, ThreadMessage};

struct History {
    scroll: ScrollHandle,
    now: i64,
}

impl Render for History {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scroll = self.scroll.clone();
        let turns = vec![ThreadMessage::new(
            "hello",
            Speaker::Assistant,
            "Hi there.",
            self.now,
        )];
        v_flex()
            .gap_2()
            .child(
                Button::new("to-start")
                    .label("Back to the start")
                    .on_click(cx.listener(move |_, _, _, cx| {
                        scroll.set_offset(point(px(0.), px(0.)));
                        cx.notify();
                    })),
            )
            .child(
                ChatThread::new("history", turns)
                    .now(self.now, 0)
                    .track_scroll(&self.scroll),
            )
    }
}
```

## Guest turns

Use `Speaker::Assistant` for a guest on the reply side. Set `author` to
the displayed name and `group_key` to a stable id. A change in either
starts a new group. Guests have headers even when `headers(false)` keeps
ordinary replies plain. Each turn's accessible name starts with its own
author. Use `place_messages` to compute the same groups outside the view.

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ChatThread::new` | `impl Into<ElementId>`, `Vec<ThreadMessage>` | none | The id and the turns, oldest first. |
| `ChatThread::unread_from` | `impl Into<SharedString>` | none | Id of the first unread turn; an Unread pill goes above it. |
| `ChatThread::density` | `Density` | `Density::Comfortable` | `Dense` tightens the spacing. |
| `ChatThread::headers` | `bool` | `false` | A header row (mark, name, model, time) over each run of assistant turns. |
| `ChatThread::assistant_name` | `impl Into<SharedString>` | `"Assistant"` | The assistant's name: read out with each turn, and shown in the header with `headers(true)`. |
| `ChatThread::person_name` | `impl Into<SharedString>` | `"You"` | The person's name, read out with each of their turns. |
| `ChatThread::height` | `impl Into<Pixels>` | 420 px, the parent's height when bare | Height of the scrolling area. |
| `ChatThread::bare` | none | off | No frame; the thread fills its parent. |
| `ChatThread::column_width` | `Option<Pixels>` | `Some(CHAT_COLUMN_WIDTH)`, 672 px | How wide a bare thread's column of turns grows before it stays centred. |
| `ChatThread::footer` | `impl IntoElement` | none | Shown after the last turn, inside the scrolling area. |
| `ChatThread::bottom_inset` | `impl Into<Pixels>` | 0 px | Room kept at the end for a floating composer. |
| `ChatThread::now` | `i64`, `i32` | `0`, `0` | The present, in seconds since the epoch, and the reader's offset from UTC in minutes; day pills and times follow them. |
| `ChatThread::twenty_four_hour` | `bool` | `false` | Times on a 24 hour clock. |
| `ChatThread::track_scroll` | `&ScrollHandle` | own handle | Scrolls with a handle you own. |
| `Styled` methods | | | Refine the thread's outer box. |

Each turn is a `ThreadMessage`:

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ThreadMessage::model` | `impl Into<SharedString>` | none | The model that wrote an assistant's turn, shown before the time under the reply, or in its header. |
| `ThreadMessage::new` | `impl Into<SharedString>`, `Speaker`, `impl Into<SharedString>`, `i64` | none | Id, side, text and the time it was said, in seconds since the epoch. |
| `ThreadMessage::group_key` | `impl Into<SharedString>` | none | A stable id that separates authors with the same name. Pass it on each turn. |
| `ThreadMessage::avatar` | `impl IntoElement` | automatic | A 16px author mark. Named guests default to initials. |
| `ThreadMessage::author` | `impl Into<SharedString>` | the side's name | A name for this turn alone. |
| `ThreadMessage::streaming` | `bool` | `false` | Still being written: ends in a pulsing bar and keeps the thread pinned as it grows. |
| `ThreadMessage::content` | `impl IntoElement` | the text | An element shown instead of the text. |
| `ThreadMessage::below` | `impl IntoElement` | none | A row under the turn, outside its bubble, in the sans: actions, chips. |

```rust
use isonomic_ui::component::v_flex;
use isonomic_ui::*;
use isonomic_ui_extra::chat_thread::{Speaker, ThreadMessage};

fn invoice_turn(at: i64) -> ThreadMessage {
    let summary = v_flex()
        .gap_1()
        .child("Invoice 2041")
        .child("Due in 14 days");
    ThreadMessage::new(
        "invoice",
        Speaker::Assistant,
        "Invoice 2041, due in 14 days",
        at,
    )
    .author("Billing")
    .content(summary)
}
```

[`ChatThread`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/chat_thread.rs)
