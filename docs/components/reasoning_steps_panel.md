# Reasoning steps panel

`ReasoningStepsPanel` shows an assistant's work as it happens: a header
with a running clock, and below it a timeline of steps where the newest one
shimmers and a step that searched lists what it looked at as small chips.
Once the work is marked done, the header reads how long it took and can
fold the steps away.

## When to use

- While an assistant is busy searching, reading or drafting, to show what
  it is doing at each moment
- Long tasks where a growing trail of steps earns trust and makes the wait
  easier to sit through

## When not to use

- Waits under a second: a spinner or the phase loader is enough
- Work with measurable progress: show a progress bar with a percentage

## Usage

The panel shows the steps you give it; it does not reveal them on its own.
Keep the steps reached so far in your view, add one each time the
assistant moves on, and call `done` with the total time at the end. While
working, the last step is the current one.

```rust
use std::time::{Duration, Instant};

use isonomic_ui::*;
use isonomic_ui_extra::reasoning_steps_panel::{ReasoningStep, ReasoningStepsPanel};

struct TripPlanner {
    started: Instant,
    reached: Vec<&'static str>,
    took: Option<Duration>,
}

impl TripPlanner {
    fn reach(&mut self, label: &'static str, cx: &mut Context<Self>) {
        self.reached.push(label);
        cx.notify();
    }

    fn finish(&mut self, cx: &mut Context<Self>) {
        self.took = Some(self.started.elapsed());
        cx.notify();
    }
}

impl Render for TripPlanner {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let panel = self
            .reached
            .iter()
            .fold(ReasoningStepsPanel::new("trip-plan"), |panel, label| {
                panel.step(ReasoningStep::new(*label))
            })
            .working_label("Planning your trip")
            .done_label("Itinerary ready")
            .started_at(self.started);
        match self.took {
            Some(took) => panel.done(took),
            None => panel,
        }
    }
}
```

## Examples

### Sources with details and links

A step can list sources as chips. `detail` adds a tooltip line, `url` makes
the chip open the address, and `hidden_source` keeps extra sources behind
a "+N more" chip. `finished_label` swaps "Searching" for "Searched" once
the step is behind the current one.

```rust
use std::time::Duration;

use isonomic_ui::*;
use isonomic_ui_extra::reasoning_steps_panel::{
    ReasoningSource, ReasoningStep, ReasoningStepsPanel,
};

fn researched() -> impl IntoElement {
    let lookup = ReasoningStep::new("Searching the handbook")
        .finished_label("Searched the handbook")
        .source(
            ReasoningSource::new("Leave policy")
                .detail("handbook/people/leave")
                .url("https://intranet.example/handbook/leave"),
        )
        .source(ReasoningSource::new("Holiday calendar 2027"))
        .hidden_source(ReasoningSource::new("Regional addendum"))
        .hidden_source(ReasoningSource::new("Union agreement"));
    ReasoningStepsPanel::new("leave-answer")
        .step(lookup)
        .step(ReasoningStep::new("Counting the remaining days"))
        .done(Duration::from_secs(9))
}
```

### Faster steps that start over

For a preview or an onboarding demo, drive the steps from a timer in your
view and start again a little after the end.

```rust
use std::time::{Duration, Instant};

use isonomic_ui::*;
use isonomic_ui_extra::reasoning_steps_panel::{ReasoningStep, ReasoningStepsPanel};

const DEMO: [&str; 3] = [
    "Reading the brief",
    "Sketching options",
    "Picking the best one",
];
const EVERY: Duration = Duration::from_millis(700);

struct LoopingDemo {
    started: Instant,
    _ticker: Task<()>,
}

impl LoopingDemo {
    fn new(cx: &mut Context<Self>) -> Self {
        let ticker = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        });
        Self {
            started: Instant::now(),
            _ticker: ticker,
        }
    }
}

impl Render for LoopingDemo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let elapsed = self.started.elapsed();
        let total = EVERY * DEMO.len() as u32;
        if elapsed > total + Duration::from_secs(2) {
            self.started = Instant::now();
        }
        let reached = (elapsed.as_millis() / EVERY.as_millis()) as usize + 1;
        let panel = DEMO
            .iter()
            .take(reached.min(DEMO.len()))
            .fold(ReasoningStepsPanel::new("demo-steps"), |panel, label| {
                panel.step(ReasoningStep::new(*label))
            })
            .started_at(self.started);
        if elapsed >= total {
            panel.done(total)
        } else {
            panel
        }
    }
}
```

## API Reference

### ReasoningStepsPanel

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `impl Into<ElementId>` | none | Creates a panel with no steps, still working. |
| `step` | `ReasoningStep` | none | Adds the next step; while working, the last one is current. |
| `working_label` | `impl Into<SharedString>` | "Working it out" | Header label while working, followed by the seconds so far. |
| `done_label` | `impl Into<SharedString>` | "Worked out" | Label of the final row once every step is done. |
| `started_at` | `Instant` | first draw | When the work began; the clock counts from here. |
| `done` | `Duration` | none | Marks the work finished; the header then reads "Took 7s". |
| `collapse_when_done` | `bool` | `false` | Folds the steps away once done; the header stays. |

## More props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ReasoningStep::new` | `impl Into<SharedString>` | none | The label shown while the step is current. |
| `ReasoningStep::finished_label` | `impl Into<SharedString>` | none | The label once the step is behind the current one. |
| `ReasoningStep::source` | `ReasoningSource` | none | A source shown as a chip under the step. |
| `ReasoningStep::hidden_source` | `ReasoningSource` | none | A source kept behind the "+N more" chip. |
| `ReasoningSource::new` | `impl Into<SharedString>` | none | The name on the chip. |
| `ReasoningSource::detail` | `impl Into<SharedString>` | none | A tooltip line, such as where the source lives. |
| `ReasoningSource::url` | `impl Into<SharedString>` | none | Opens this address when the chip is pressed. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Enter` or `Space` | On the header, fold or unfold the steps; on "+N more", show the rest |
| `Escape` | On the header, fold open steps away |
| `Tab` | Move between the header, the source chips that open an address and the "+N more" chip |

## Accessibility

- The header is a button that reports whether the steps are expanded;
  folding hides only the steps, never the header
- The header's accessible name reads the line as shown, such as "Working
  it out, 6s" or "Took 5s"

## More accessibility

- The "+N more" chip is announced as "Show 2 more sources"
- Source chips with a detail show it as a tooltip

## Motion

- While working, the header label shimmers beside a spinner and the clock
  ticks every quarter second
- Steps fade in as they are added and the timeline grows down to each one
- The current step shimmers; finished steps settle into plain text
- When done, a check replaces the spinner and the header reads "Took …"
- With reduced motion, everything appears without animation

## More motion

- Folding and unfolding the steps animates their height

## Responsive behavior

- No card around it: the panel sits straight on the page and fills the
  width it is given
- Source chips wrap onto more lines in narrow containers

## More responsive behavior

- Colors come from the active theme, so light and dark themes work without
  extra setup

## Related

- [Prompt composer](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/prompt_composer.rs):
  the message box with modes, context and attachments
- [Onboarding checklist](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/onboarding_checklist.rs):
  setup tasks with a progress bar and ticks
- [Phase loader](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/phase_loader.rs):
  a single line that names the current phase

## Guides

- Build a chat screen from a composer, a streaming answer, a working state,
  tool calls, citations and message actions
- Show tool calls as one readable line each, with arguments and results on
  request and a retry on errors
- Keep a streaming reply steady on screen: reserve its space and bring its
  actions in where they will stay
- Make an agent's work visible: its current step, its plan, its tool calls
  and where the time went
