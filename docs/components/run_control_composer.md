# Run control composer

The chat composer for an assistant that is working, with the controls a
run needs in one place. Above the field sits the exchange so far: the
person's message as a bubble, then the assistant's name, what it is doing
and its reply as it writes, with Pause, Resume or Retry beside the status
and "Esc to stop" while it runs. Queued messages sit in a bar over the
field, the first marked Next. Under the field are a Chat/Act switch, a menu
for when the assistant asks first, a ring for how much of the context is
used, and a round button that sends, cuts in now or stops the run.

## When to use

- Chat and assistant products where an answer takes a while, and people
  want to halt it, redirect it or line up the next request
- Long runs that may pause or fail part way, where the person should be
  able to resume or retry from the composer they are already typing in
- Assistants that can use tools, where people choose between chatting and
  acting and how often it checks with them first

## When not to use

- Showing a long conversation: the composer shows only the latest
  exchange, so pair it with your own message list or chat thread
- Steering a plan with many steps, where people need to see where a note
  lands: use the run steering panel

## Usage

The composer is an entity. Your view tells it the phase of the run, the
exchange and the queued messages, and reacts to the `RunControlEvent`s it
emits.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::run_control_composer::{RunControlComposer, RunControlEvent, RunPhase};

struct Session {
    composer: Entity<RunControlComposer>,
    queue: Vec<(SharedString, SharedString)>,
    next_id: usize,
    _events: Subscription,
}

impl Session {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = cx.new(|cx| RunControlComposer::new(window, cx));
        let _events = cx.subscribe(&composer, |this, composer, event, cx| {
            match event {
                RunControlEvent::Queue(text) => {
                    this.next_id += 1;
                    this.queue
                        .push((this.next_id.to_string().into(), text.clone()));
                }
                RunControlEvent::Unqueue(id) => this.queue.retain(|(queued, _)| queued != id),
                RunControlEvent::Steer(text) => println!("interrupt with: {text}"),
                RunControlEvent::Pause => println!("pause the run"),
                RunControlEvent::Resume => println!("resume the run"),
                RunControlEvent::Stop => println!("stop the run"),
                RunControlEvent::Retry => println!("try the step again"),
                RunControlEvent::Mode(mode) => println!("switch to {mode:?}"),
                RunControlEvent::Ask(level) => println!("ask first: {level:?}"),
            }
            let queue = this.queue.clone();
            composer.update(cx, |composer, cx| composer.set_queued(queue, cx));
        });
        composer.update(cx, |composer, cx| {
            composer.set_exchange(
                "Sum up the attached report in five points",
                "Assistant",
                "The report covers three regions and",
                cx,
            );
            composer.set_phase(RunPhase::Running, "Reading the attached report", cx);
            composer.set_context(0.42, cx);
        });
        Self {
            composer,
            queue: Vec::new(),
            next_id: 0,
            _events,
        }
    }
}

impl Render for Session {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(520.)).child(self.composer.clone())
    }
}
```

## Examples

### Lost connection

When a run stops with a problem, set `RunPhase::Failed` with a line that
explains it. The status turns to the danger tone, Retry appears beside it,
and `RunControlEvent::Retry` tells you to run the step again.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::run_control_composer::{RunControlComposer, RunPhase};

fn connection_dropped(composer: &Entity<RunControlComposer>, cx: &mut App) {
    composer.update(cx, |composer, cx| {
        composer.set_phase(RunPhase::Failed, "Connection lost while writing", cx)
    });
}

fn back_online(composer: &Entity<RunControlComposer>, cx: &mut App) {
    composer.update(cx, |composer, cx| {
        composer.set_phase(RunPhase::Running, "Picking up where it stopped", cx)
    });
}
```

### Chatting or acting, and when to ask first

The switch and the menu change themselves when pressed and report the new
choice with `RunControlEvent::Mode` and `RunControlEvent::Ask`. Call
`set_mode` to start from a saved choice, and `set_context` as the context
fills; the ring turns to the danger tone past 85%.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::run_control_composer::{AskLevel, ComposerMode, RunControlComposer};

fn restore(composer: &Entity<RunControlComposer>, used: f32, cx: &mut App) {
    composer.update(cx, |composer, cx| {
        composer.set_mode(ComposerMode::Chat, AskLevel::AskWhenRisky, cx);
        composer.set_context(used, cx);
    });
}
```

### Which controls each phase shows

`controls_for` returns the run buttons a phase offers, in order, which is
handy for tests or for mirroring them in a menu. Stop is reached from the
round button and Escape, so the status row shows the others.

```rust
use isonomic_ui_extra::run_control_composer::{RunControlEvent, RunPhase, controls_for};

fn can_pause(phase: RunPhase) -> bool {
    controls_for(phase).contains(&RunControlEvent::Pause)
}
```

## API reference

### RunControlComposer

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `RunControlComposer::new` | `(&mut Window, &mut Context<Self>)` | idle, empty | A composer with a field that grows from one to six lines. |
| `set_phase` | `(RunPhase, impl Into<SharedString>, &mut Context<Self>)` | `Idle`, no status | Where the run is and a line about what it is doing. |
| `set_exchange` | `(prompt, agent, reply, &mut Context<Self>)` | none | The person's message, the assistant's name and its reply so far, shown above the field. |
| `set_queued` | `(Vec<(SharedString, SharedString)>, &mut Context<Self>)` | empty | The waiting messages, each as an id and its text. |
| `set_mode` | `(ComposerMode, AskLevel, &mut Context<Self>)` | `Act`, `AskFirst` | The Chat/Act switch and when it asks first. |
| `set_context` | `(f32, &mut Context<Self>)` | hidden | How much of the context window is used, from 0 to 1. |
| `focus_handle` | `FocusHandle` | none | Focuses the text field, through `Focusable`. |

### RunPhase

| Variant | Buttons | Description |
| --- | --- | --- |
| `Idle` | none | Nothing is running; Enter sends. |
| `Running` | Pause, Stop | Writing; Enter queues and the round button cuts in now. |
| `Paused` | Resume, Stop | Held; messages still queue or steer. |
| `Failed` | Retry | Stopped with a problem. |
| `Done` | none | Finished; Enter sends the next request. |

### ComposerMode and AskLevel

| Variant | Description |
| --- | --- |
| `ComposerMode::Chat` | The assistant answers only. |
| `ComposerMode::Act` | The assistant uses its tools. |
| `AskLevel::AskFirst` | Asks before every step that changes something. |
| `AskLevel::AskWhenRisky` | Asks only before risky steps. |
| `AskLevel::RunFreely` | Never stops to ask. |

### RunControlEvent

| Variant | Carries | Description |
| --- | --- | --- |
| `Steer` | `SharedString` | Send this now; while idle or done, this is a plain send. |
| `Queue` | `SharedString` | Send this after the current step. |
| `Unqueue` | `SharedString` | Take back the queued message with this id. |
| `Stop` / `Pause` / `Resume` / `Retry` | none | The run controls. |
| `Mode` | `ComposerMode` | The Chat/Act switch changed. |
| `Ask` | `AskLevel` | A new choice for when to ask first. |

Source: [`RunControlComposer`].

[`RunControlComposer`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/run_control_composer.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Enter` | Sends when nothing runs; queues the message while a run is going. |
| `Shift+Enter` | Starts a new line. |
| `Tab` | Moves through the field, the Chat/Act switch, the ask menu button and the round button. |
| `Enter` / `Space` | On the switch, a menu item or the round button: presses it. |
| `Escape` | Closes the ask menu; otherwise stops a running run. |

## Accessibility

- The text field is named "Message for the run"
- The Chat/Act switch is a radio group named "Chat or act", and the ask
  menu is a menu of radio items; its button names the current choice,
  such as "When to ask first: Ask first", and says whether it is open
- The round button is named for what it does now: Send, Steer now or Stop
  the run
- Each queued message has a button named "Take back" with its text, so it
  makes sense on its own
- Pause, Resume and Retry are named with the run, such as "Pause the run",
  and every control has a text label

## Motion

- While the run writes, a block cursor follows the reply and "Esc to stop"
  shows under it
- Queued messages, run buttons and the ask menu appear and disappear as
  the state changes

## Responsive behavior

- The composer is up to 560 pixels wide; the field grows with its text up
  to six lines, then scrolls inside
- Queued messages sit above the field as a list, the first marked Next
  and the rest Later
- Colours come from the active theme, so light and dark follow the
  application

## Related

- [Run steering panel](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/run_steering_panel.rs):
  corrects an agent while it works, step by step
- [Prompt composer](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/prompt_composer.rs):
  the field where a person writes a request to an assistant
- [Thinking indicator](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/thinking_indicator.rs):
  shows that an assistant is working
- [Context usage grid](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/context_usage_grid.rs):
  what fills the model's context window
