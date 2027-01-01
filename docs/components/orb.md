# Status orbs

Use a small orb beside a line of text. Use a large thinking orb in a
listening view or in the space before a conversation starts. Each draws
in the foreground colour of the active theme.

## Usage

```rust
use isonomic_ui::*;
use isonomic_ui_extra::{
    orb::{AgentOrb, AgentOrbState, AgentOrbVariant, OrbSize, ThinkingOrb, ThinkingOrbState},
    thinking_indicator::ThinkingIndicator,
};

fn dictation() -> impl IntoElement {
    ThinkingOrb::new(ThinkingOrbState::Listening)
        .size(OrbSize::Large)
        .label("Listening")
}

fn reply() -> impl IntoElement {
    ThinkingIndicator::with_orb(
        "reply",
        AgentOrb::new(AgentOrbState::Using).variant(AgentOrbVariant::Type),
    )
    .label("Adding a note…")
}
```

## Thinking orbs

`OrbSize::Small` uses 20 px and `OrbSize::Large` uses 64 px. Each size
has its own dot count, radii and pace. Choose `Working`, `Searching`,
`Solving`, `Listening`, `Connecting`, `Weaving`, `Composing`, `Breathing`
or `Shaping` from `ThinkingOrbState`.

## Agent orbs

`AgentOrb` defaults to 20 px. Pass `.size(px(24.))` to change its size.
`AgentOrbVariant::Standard` is the regular motion for each activity.

| Activity | Other variants |
| --- | --- |
| Idle | Blink |
| Working | Gyro |
| Reasoning | Twins |
| Searching | Lighthouse |
| Background | Spiral |
| Retrying | Surge |
| Compacting | Squeeze, Fuse |
| Waiting | None |
| Using | Tap, Scroll, Type, Zoom, Snap, Record |

## Motion and accessibility

- Use `id` for each instance created in a loop. The same look and speed
  share a clock within a window. A frame advances at most 100 ms before
  the speed multiplier is applied.
- `speed(1.0)` is the default. `paused(true)` holds the most recent frame.
  Resuming rejoins the other orbs with the same movement and speed.
- With reduced motion, the orb holds one fixed pose and requests no frames.
  Clipped orbs stop requesting frames until they are visible again.
- Set `color` to choose a different ink. The dots use its opacity for depth.
- Use `label` to name an orb displayed alone. An unlabelled orb is
  decorative. Beside a status, put the spoken name on the status row.
