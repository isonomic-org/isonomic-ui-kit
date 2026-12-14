# Prompt composer

The field where a person writes to an assistant. A text field that grows
with its content sits above a row of controls: a plus menu for attachments,
the working folder, the apps the assistant may use, the model, a microphone
and the send button, which turns into stop while an answer comes in.

Its corners are 6px rounder than a card's. In the compact size the controls
are 28px squares with 8px corners, and with nothing to send the send button
is a quiet grey square rather than a faded black one.

## When to use

- The main input of an assistant or an agent that works with connected tools
  and folders
- Places where the person picks a model, attaches files or dictates before
  sending

## When not to use

- Plain chat between people: a text field and a send button are enough
- Very narrow spaces, where the row of controls has no room left

## Usage

The composer is an entity that only shows what it is given and reports what
the person does. Create it with a placeholder, subscribe to its events and
answer them.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::prompt_composer::{PromptComposer, PromptComposerEvent};

struct Assistant {
    composer: Entity<PromptComposer>,
    _events: Subscription,
}

impl Assistant {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = cx.new(|cx| PromptComposer::new("Ask about your notes", window, cx));
        let events =
            cx.subscribe_in(
                &composer,
                window,
                |_: &mut Self, composer, event, _, cx| match event {
                    PromptComposerEvent::Submit { text, attachments } => {
                        println!("send {text} with {} attachments", attachments.len());
                        composer.update(cx, |composer, cx| composer.set_busy(true, cx));
                    }
                    PromptComposerEvent::Stop => {
                        composer.update(cx, |composer, cx| composer.set_busy(false, cx));
                    }
                    _ => {}
                },
            );
        Self {
            composer,
            _events: events,
        }
    }
}

impl Render for Assistant {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(560.)).child(self.composer.clone())
    }
}
```

## Examples

### Your own models

`set_models` fills the model button's menu and names the one on show. When a
model is picked the composer reports `SelectModel`; pass the list back with
the new selection.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::prompt_composer::{ComposerChoice, PromptComposer};

fn models() -> Vec<ComposerChoice> {
    vec![
        ComposerChoice::new("auto", "Auto").note("Picks a model for each message"),
        ComposerChoice::new("deep", "Deep").note("Slower, for hard questions"),
        ComposerChoice::new("quick", "Quick").note("Fast answers"),
    ]
}

fn pick_model(composer: &Entity<PromptComposer>, id: SharedString, cx: &mut App) {
    composer.update(cx, |composer, cx| {
        composer.set_models(models(), Some(id), cx)
    });
}
```

### React to the plus menu

The plus menu asks for files or images with `Attach`. Open your own picker,
then show what was chosen as chips with `set_attachments`; a chip can show a
detail line and a loading state while it uploads.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::prompt_composer::{
    AttachKind, ComposerAttachment, PromptComposer, PromptComposerEvent,
};

fn on_attach(composer: &Entity<PromptComposer>, event: &PromptComposerEvent, cx: &mut App) {
    let chips = match event {
        PromptComposerEvent::Attach(AttachKind::Files) => vec![
            ComposerAttachment::new("budget", "budget-2027.xlsx")
                .detail("Spreadsheet")
                .loading(true),
        ],
        PromptComposerEvent::Attach(AttachKind::Images) => {
            vec![ComposerAttachment::new("shot", "screenshot.png").detail("Image")]
        }
        _ => return,
    };
    composer.update(cx, |composer, cx| composer.set_attachments(chips, cx));
}
```

### Ways of working

`set_modes` puts a switch at the start of the toolbar, such as Ask, Plan and
Act. Shift and Tab in the field turns to the next mode, and the composer
reports each pick as `SelectMode`.

```rust
use isonomic_ui::assets::IconName as AssetIcon;
use isonomic_ui::*;
use isonomic_ui_extra::prompt_composer::{ComposerMode, PromptComposer};

fn modes(composer: &mut PromptComposer, cx: &mut Context<PromptComposer>) {
    let modes = vec![
        ComposerMode::new("ask", "Ask")
            .icon(AssetIcon::Chat)
            .hint("Answers without changing anything"),
        ComposerMode::new("plan", "Plan")
            .icon(AssetIcon::Map)
            .hint("Writes a plan for you to approve"),
        ComposerMode::new("act", "Act")
            .icon(AssetIcon::Flow)
            .hint("Carries the work out"),
    ];
    composer.set_modes(modes, Some("ask".into()), cx);
}
```

### Working folders and apps

The folder button and the apps menu list what you pass. Apps carry whether
each is on; a toggle arrives as `ToggleApp`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::prompt_composer::{ComposerChoice, PromptComposer};

fn workspace(composer: &mut PromptComposer, cx: &mut Context<PromptComposer>) {
    composer.set_folders(
        vec![
            ComposerChoice::new("site", "marketing-site"),
            ComposerChoice::new("api", "billing-api"),
        ],
        Some("api".into()),
        cx,
    );
    composer.set_apps(
        vec![
            (ComposerChoice::new("calendar", "Calendar"), true),
            (ComposerChoice::new("tracker", "Issue tracker"), false),
        ],
        cx,
    );
}
```

## API reference

### PromptComposer

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `PromptComposer::new` | `(placeholder, &mut Window, &mut Context<Self>)` | none | An empty composer. |
| `set_placeholder` | `impl Into<SharedString>` | as created | Change the placeholder. |
| `set_models` / `set_folders` | `(Vec<ComposerChoice>, Option<SharedString>)` | empty | The menus and their selected entry. |
| `set_apps` | `Vec<(ComposerChoice, bool)>` | empty | The apps menu, each on or off. |
| `set_attachments` | `Vec<ComposerAttachment>` | empty | Chips above the field, each with a remove button. |
| `set_busy` | `bool` | `false` | Send turns into stop while the assistant answers. |
| `set_listening` | `bool` | `false` | The microphone pulses while dictation listens. |
| `set_dictation` | `bool` | `true` | Show or hide the microphone. |
| `set_attach` | `bool` | `true` | Off hides the plus menu and ignores dropped files and pasted images. |
| `set_disabled` / `set_readonly` | `bool` | `false` | Turn the composer off, or keep its text without letting it change. |
| `set_max_chars` | `Option<usize>` | `None` | Count down near the limit and hold send past it. |
| `set_comfortable` | `bool` | `false` | The roomier size. |
| `set_quiet_focus` | `bool` | `false` | A neutral focus edge instead of the theme's ring colour. |
| `set_suggestions` | `Vec<ComposerChoice>` | empty | Matches for an open `/` or `@` menu, best first. |
| `set_modes` | `(Vec<ComposerMode>, Option<SharedString>)` | none | A mode switch at the start of the toolbar. |
| `set_context` / `set_context_open` | `(Vec<ContextItem>, Option<u64>)` / `bool` | empty, closed | The context tray and its token budget. |
| `set_queue_while_busy` / `set_queue` | `bool` / `Vec<QueuedMessage>` | off, empty | Hold messages back while the assistant works. |
| `set_leading_slot` / `set_trailing_slot` / `set_above_slot` | `Option<AnyView>` | none | Your own controls after the plus menu, before send, or above the field. |
| `set_text` / `insert_text` / `clear` / `text` / `focus` | text and focus helpers | none | Drive the field from code. |

### Events

| Event | Description |
| --- | --- |
| `Submit { text, attachments }` | Send or Enter; the field clears itself. |
| `Stop` | Stop was pressed, or Escape while busy. |
| `Attach(AttachKind)` | The plus menu asked for `Files` or `Images`. |
| `RemoveAttachment(id)` | A chip's remove button was pressed. |
| `SelectModel(id)` / `SelectFolder(id)` | Another model or folder was picked. |
| `ToggleApp { id, on }` | An app was switched on or off. |
| `Dictate(bool)` | The microphone was pressed; start or stop your recogniser. |
| `Changed(text)` | The text changed. |
| `Query { trigger, query }` / `QueryClosed` / `AcceptSuggestion { trigger, id }` | The `/` and `@` menus. |
| `DropFiles(paths)` / `PasteImages(images)` | Files dropped on the composer or images pasted into it. |
| `SelectMode(id)` | Another mode was picked. |
| `RemoveContext(id)` | A tray item's remove button was pressed. |
| `Queue { text, attachments }` | Enter while busy with queueing on. |
| `RemoveQueued(id)` / `SendQueuedNow(id)` / `EditQueued(id)` | Actions on a queued message. |

Source: [`prompt_composer.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/prompt_composer.rs)

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Enter` | Sends the message, or queues it while busy when queueing is on |
| `Shift` + `Enter` | Starts a new line |
| `Shift` + `Tab` | Turns to the next mode when modes are offered |
| `Up` / `Down` | Moves through an open `/` or `@` menu |
| `Enter` / `Tab` | Picks the highlighted suggestion |
| `Escape` | Closes a suggestion menu, or stops an answer that is coming in |

## Accessibility

- The field is labelled "Message"
- The `/` and `@` menus are list boxes named for what they offer, and the
  highlighted option reports that it is selected
- Every toolbar button has a label, and the mode switch reads each mode's
  hint as well as its name
- Menus opened from the toolbar use the kit's menus, walked with the arrow
  keys

## Motion

- The microphone pulses while dictation is listening
- The field grows line by line as the text gets longer, up to eight lines,
  then scrolls
- With reduced motion on, changes happen at once

## Responsive behavior

- The composer fills the width it is given
- Long folder and model names end in an ellipsis so the buttons keep their
  places
- Colours come from the theme, so light and dark themes work without extra
  setup

## Overview

A composer for agents can also offer ways of working, such as ask, plan and
act; a context tray that adds up what the assistant will read, in tokens,
against a budget; and a queue that holds messages written while the
assistant is still busy.

## Usage with your data

Feed the tray from the files in play and keep the queue in your own state.
When an answer ends, send the next queued message.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::prompt_composer::{
    ContextItem, PromptComposer, PromptComposerEvent, QueuedMessage,
};

struct AgentChat {
    composer: Entity<PromptComposer>,
    queue: Vec<QueuedMessage>,
    _events: Subscription,
}

impl AgentChat {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = cx.new(|cx| {
            let mut composer = PromptComposer::new("Tell the agent what to do", window, cx);
            composer.set_context(
                vec![
                    ContextItem::new("readme", "README.md", 1_800),
                    ContextItem::new("rules", "house-rules.md", 600).pinned(true),
                ],
                Some(64_000),
                cx,
            );
            composer.set_queue_while_busy(true, cx);
            composer
        });
        let events = cx.subscribe_in(
            &composer,
            window,
            |this: &mut Self, composer, event, _, cx| {
                match event {
                    PromptComposerEvent::Queue { text, .. } => {
                        let id = format!("q{}", this.queue.len());
                        this.queue.push(QueuedMessage::new(id, text.clone()));
                    }
                    PromptComposerEvent::RemoveQueued(id) => this.queue.retain(|m| &m.id != id),
                    _ => return,
                }
                let queue = this.queue.clone();
                composer.update(cx, |composer, cx| composer.set_queue(queue, cx));
            },
        );
        Self {
            composer,
            queue: Vec::new(),
            _events: events,
        }
    }

    fn answer_finished(&mut self, cx: &mut Context<Self>) {
        let next = (!self.queue.is_empty()).then(|| self.queue.remove(0));
        let queue = self.queue.clone();
        self.composer.update(cx, |composer, cx| {
            composer.set_busy(next.is_some(), cx);
            composer.set_queue(queue, cx);
        });
        if let Some(message) = next {
            println!("sending {}", message.text);
        }
    }
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ComposerMode::new` | `(id, label)` | none | One way of working on the mode switch. |
| `ComposerMode::icon` / `hint` | `IconName` / `impl Into<SharedString>` | none | An icon before the name, and a line on what the mode does. |
| `ContextItem::new` | `(id, name, tokens: u64)` | removable | Something the assistant will read, with its cost in tokens. |
| `ContextItem::pinned` | `bool` | `false` | Added by the app rather than the person: no remove button. |
| `QueuedMessage::new` | `(id, text)` | none | A message waiting to be sent, with edit, send now and remove. |
| `ComposerChoice::new` / `note` | `(id, label)` / `impl Into<SharedString>` | none | An entry in the model, folder, app or suggestion menus. |
| `ComposerAttachment::new` | `(id, name)` | none | A chip over the field. |
| `ComposerAttachment::detail` / `loading` | `impl Into<SharedString>` / `bool` | none, `false` | A detail line and an upload spinner. |
| `token_words` | `fn(u64) -> String` | none | Writes token counts the way the tray does, such as `"8.2k"`. |
