# Voice call monitor

Follows a spoken call between a person and an agent as it happens. Each
side's voice is drawn as an audio lane with the silence between them
measured, the words appear as they are
said, and each answer's voice-to-voice time is broken into its parts
against a budget.

## When to use

- Live voice calls with an agent: support lines, phone agents, spoken
  assistants inside an app
- Showing who is talking, how long the agent takes to reply and what it
  says, a word at a time
- Tuning reply times turn by turn against a budget: which stage eats the
  time, and the call's median

## When not to use

- A text chat: use
  [`StreamedAnswer`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/streamed_answer.rs)
  for the answer and
  [`PromptComposer`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/prompt_composer.rs)
  for the input
- The call surface people talk into, with the microphone: use
  [`VoiceSession`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/voice_session.rs)
- Watching many calls at once: this view follows a single call

## Usage

The monitor is an entity with its own timer: every 90 ms it samples the
loudness of each side into the lanes. Feed it from your call: `set_levels`
with the current loudness, `set_status` as the call moves on, and
`set_turns` as words arrive.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::voice_call_monitor::{VoiceCallMonitor, VoiceStatus, VoiceTurn};

struct SupportLine {
    monitor: Entity<VoiceCallMonitor>,
}

impl SupportLine {
    fn new(cx: &mut Context<Self>) -> Self {
        let monitor = cx.new(|cx| {
            VoiceCallMonitor::new("helpdesk-1", "Mira", cx)
                .title("Help desk")
                .subtitle("Order questions")
                .person("Sam")
                .status(VoiceStatus::Listening)
                .budget(900)
        });
        Self { monitor }
    }

    /// Called by your audio pipeline with each new reading.
    fn on_audio(&mut self, caller: f32, agent: f32, cx: &mut Context<Self>) {
        self.monitor
            .update(cx, |monitor, _cx| monitor.set_levels(caller, agent));
    }

    /// Called when the caller has finished and the agent starts working.
    fn on_caller_done(&mut self, said: &str, cx: &mut Context<Self>) {
        let turn = VoiceTurn::person("t1", said.to_string());
        self.monitor.update(cx, |monitor, cx| {
            monitor.set_turns(vec![turn], cx);
            monitor.set_status(VoiceStatus::Thinking, cx);
        });
    }
}

impl Render for SupportLine {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.monitor.clone()
    }
}
```

## Examples

### The agent mid-reply, with its time broken down

`spoken` says how many words have been said so far; the rest show faint.
`response` attaches the parts of the reply time, which the panel under the
lanes breaks down against the budget.

```rust
use isonomic_ui_extra::voice_call_monitor::{VoiceLatency, VoiceTurn};

fn answering() -> Vec<VoiceTurn> {
    let latency = VoiceLatency {
        endpoint: 180,
        transcribe: 140,
        model: 320,
        voice: 160,
        network: 70,
    };
    vec![
        VoiceTurn::person("q1", "Can I change the delivery address?"),
        VoiceTurn::agent(
            "a1",
            "Yes, I can update it before the parcel leaves the depot.",
        )
        .spoken(5)
        .response(latency),
    ]
}
```

### Cut off by the person

Mark an agent turn as `interrupted` when the caller talks over it.

```rust
use isonomic_ui_extra::voice_call_monitor::VoiceTurn;

fn cut_off() -> Vec<VoiceTurn> {
    vec![
        VoiceTurn::agent("a2", "Your order number starts with four and then")
            .spoken(7)
            .interrupted(true),
        VoiceTurn::person("q2", "Sorry, I have it here."),
    ]
}
```

## API reference

### VoiceCallMonitor

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `VoiceCallMonitor::new` | `(agent_id, agent_name, &mut Context<VoiceCallMonitor>)` | none | A call with this agent; its pixel mark comes from the id. |
| `color` | `Hsla` | blue | The agent's voice colour. |
| `title` | `impl Into<SharedString>` | agent name | The heading of the card. |
| `subtitle` | `impl Into<SharedString>` | none | What the call is about, beside the heading. |
| `person` | `impl Into<SharedString>` | `"You"` | The caller's name, shown beside their lane and their words. |
| `status` / `set_status` | `VoiceStatus` | `Connecting` | `Connecting`, `Listening`, `Thinking`, `Speaking` or `Ended`; everything on the card, from the badge to the lanes, reflects it. |
| `turns` / `set_turns` | `Vec<VoiceTurn>` | empty | The turns in order of time; the newest exchange is what the transcript shows, and each agent turn adds to the median. |
| `set_levels` | `(f32, f32)` | `(0, 0)` | How loud the caller and the agent are now, from 0 to 1. |
| `history` | `Vec<(f32, f32)>` | empty | Readings from just before the card was shown, one pair per 90 ms bar, so the lanes start filled. |
| `elapsed` | `u64` | `0` | Seconds the call has already run; the footer counts on from there. |
| `budget` | `u32` | `800` | Voice to voice above this many ms is over budget, shown in red. |
| `settings` | `(Option<&str>, Vec<VoiceSetting>)` | none | A section of the menu behind the settings icon. |
| `is_paused` | `bool` | `false` | Whether Pause is on: the lanes freeze and the clock in the footer halts. |
| `VoiceEvent::Pause` | `bool` | none | Pause was turned on or off. |
| `VoiceEvent::BargeIn` | event | none | Barge in was pressed, to take over from the agent. |
| `VoiceEvent::Setting` | `SharedString` | none | A setting was picked, by id. |

`VoiceTurn::person` and `VoiceTurn::agent` take an id and the text;
`VoiceSetting::new(id, label)` takes an optional `icon` and, for a setting
that is on or off, `checked`. The helpers `p50`, `ms`, `call_time`,
`against`, `exchange`, `share` and `spoken_pause` are exported too.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Visits the settings icon, completed pause labels, every latency part (lighting up its share), then the two call buttons |
| `Enter` or `Space` | Presses a button, opens the settings or picks an item |
| `Up` or `Down` | Moves through the open settings menu |
| `Escape` | Closes the settings menu |

## Accessibility

- The card is a region named after the call, and the transcript is a log
- The status badge is a status region, so changes such as "Thinking" are
  read out
- Each visible transcript line names the speaker and includes the full
  dialogue and any interruption. Only the latest completed line is a
  status region, so word highlighting does not repeat the announcement.
- Every pause label with a breakdown is a button; its name gives the
  agent's reply time and how that time divides up. Hover to preview the breakdown,
  or toggle it with a click, Enter or Space. The live timer is passive.
- The latency bar is an image whose name carries its numbers, and each of
  its parts is labelled with its name and time

## Motion

- Every 90 ms a new bar is added and the lanes glide to the left; while
  the agent thinks, the big number counts up
- While the agent is thinking or talking its mark twinkles, and words fill in
  from faint to full ink as they are said
- With reduced motion on, the lanes step instead of gliding and the mark
  stays still

## Responsive behavior

- On a narrow card the name column shrinks and the type and padding get
  tighter
- Colours come from the active theme and follow it between light and dark

## Related

- [`VoiceSession`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/voice_session.rs):
  the spoken conversation itself, with a meter per speaker
- [`StreamedAnswer`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/streamed_answer.rs):
  one answer as it streams in, stops and continues
- [`ThinkingIndicator`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/thinking_indicator.rs):
  a working line with a live timer
- [`LatencyRange`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/latency_range.rs):
  reply times hour by hour against a target
