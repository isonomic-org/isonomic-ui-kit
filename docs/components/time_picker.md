# TimePicker

`TimePicker` sets a time of day in the look of the kit's text input. Type
the hours and minutes straight into the field, or open the popup beside it
and pick one from a list of times, on a 24-hour or a 12-hour clock. A clock
glyph leads the field and a chevron at its end opens the list.

## When to use

- One time of day in a form: when a report is sent, when a shift starts,
  when a reminder fires
- Settings rows next to inputs and selects, with the same height and edge,
  so the whole form looks consistent

## When not to use

- A calendar day: use the date picker; when you need both, place a date
  picker next to this one
- A duration such as "1 h 30 min": use a number input
- A time people know by heart and type quickly, where the field alone
  (the time field) is enough

## Usage

The picker keeps its value in a `TimePickerState` entity. Create it once,
configure the clock with its builder methods, and subscribe to
`TimePickerEvent::Change` to hear about every typed or picked change.
Render `TimePicker::new(&state)` wherever the field should appear.

```rust
use isonomic_ui::component::time_field::HourCycle;
use isonomic_ui::component::time_picker::{TimePicker, TimePickerEvent, TimePickerState};
use isonomic_ui::*;

struct DigestSettings {
    send_at: Entity<TimePickerState>,
    chosen: SharedString,
    _changes: Subscription,
}

impl DigestSettings {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let send_at = cx.new(|cx| {
            TimePickerState::new(window, cx)
                .hour_cycle(HourCycle::H12)
                .minute_step(30)
        });
        let _changes = cx.subscribe(&send_at, |this, _, event, cx| match event {
            TimePickerEvent::Change(time) => {
                this.chosen = time.format("%I:%M %p").to_string().into();
                cx.notify();
            }
        });
        Self {
            send_at,
            chosen: "not set".into(),
            _changes,
        }
    }
}

impl Render for DigestSettings {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(180.))
            .child(TimePicker::new(&self.send_at).accessibility_label("Send the digest at"))
    }
}
```

`set_time` puts a value in without sending a change event, and `time`
reads it back. Here one picker is copied to another:

```rust
use isonomic_ui::component::time_picker::TimePickerState;
use isonomic_ui::*;

fn same_as(
    source: &Entity<TimePickerState>,
    target: &Entity<TimePickerState>,
    window: &mut Window,
    cx: &mut App,
) {
    let time = source.read(cx).time();
    target.update(cx, |target, cx| target.set_time(time, window, cx));
}
```

## API Reference

### TimePicker

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `&Entity<TimePickerState>` | none | The field and its popup for a state. |
| `accessibility_label` | `impl Into<SharedString>` | the form field's label | Names the field for assistive technology when no visible label does, such as "Start time"; `aria_label` is the same builder. |
| `invalid` | `bool` | `false` | Shows your validation result with the error edge; it does not reject edits. |
| `disabled` | `bool` | `false` | Dims the field and ignores input; the popup button is disabled too. |
| `Sizable` | `small()`, `medium()`, `large()` | medium | The field's height, matching inputs, and the size of the popup's rows. |
| `Styled` methods | `w`, `mt_2`, ... | none | Width and spacing of the field. |

## More props

### TimePickerState

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(&mut Window, &mut Context<Self>)` | `00:00` | Creates the state. |
| `precision` | `TimePrecision` | `Minute` | `Second` adds a seconds segment and column. |
| `hour_cycle` | `HourCycle` | `H23` | `H12` shows 12 to 11 with an AM/PM column. |
| `minute_step` | `u32` | `1` (the list: `15`) | Lists every n minutes in the popup; any minute can still be typed. |
| `popup` | `TimePickerPopup` | `List` | `List` is one column of times; `Columns` shows hours, minutes and AM/PM apart. A picker with seconds always shows columns. |
| `second_step` | `u32` | `1` | Lists every n seconds in the popup. |
| `time` | `-> NaiveTime` | none | The current value. |
| `set_time` | `NaiveTime` | none | Replaces the value without a change event. |
| `is_open` / `set_open` | `bool` | closed | Reads or sets whether the popup is open. |
| `TimePickerEvent::Change` | `NaiveTime` | none | Emitted when typing or picking changes the time. |

```rust
use isonomic_ui::component::time_field::TimePrecision;
use isonomic_ui::component::time_picker::{TimePicker, TimePickerState};
use isonomic_ui::component::{Disableable as _, Sizable as _, v_flex};
use isonomic_ui::*;

struct LapTimes {
    lap: Entity<TimePickerState>,
    locked: Entity<TimePickerState>,
    lap_is_valid: bool,
}

impl LapTimes {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            lap: cx.new(|cx| {
                TimePickerState::new(window, cx)
                    .precision(TimePrecision::Second)
                    .second_step(10)
            }),
            locked: cx.new(|cx| TimePickerState::new(window, cx)),
            lap_is_valid: false,
        }
    }
}

impl Render for LapTimes {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .gap_2()
            .child(
                TimePicker::new(&self.lap)
                    .accessibility_label("Lap time")
                    .large()
                    .invalid(!self.lap_is_valid),
            )
            .child(
                TimePicker::new(&self.locked)
                    .accessibility_label("Fixed start")
                    .small()
                    .disabled(true),
            )
    }
}
```

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Alt` + `Down` | Opens or closes the popup |
| `Up` or `Down` | Raises or lowers the selected segment |
| `Left` or `Right` | Moves between hours, minutes, seconds and AM/PM |
| `Tab` or `Shift` + `Tab` | Moves to the next or previous segment, then out of the field |
| digits | Type the value of the selected segment |
| `Backspace` or `Delete` | Clears the selected segment |
| `Escape` | Closes the popup without changing the time |

## Accessibility

- The field takes its name from `accessibility_label`, or from the label
  of the form field around it; set it whenever no visible label names the
  field
- The chevron button is named "Choose time" and shows the same words as a
  tooltip
- The list of times is a list box, and the chosen time is marked as
  selected and carries a check
- In `Columns`, each column is a list box named for what it holds (hours,
  minutes, seconds, period), and the chosen option is marked as selected
- `invalid` shows the error edge; pair it with a message near the field

## Motion

- The popup fades in while sliding a few pixels from the field's edge;
  opened from the keyboard, it appears at once
- It closes when you press outside it, except on the field itself, so
  typing can carry on
- When the popup opens, the list scrolls so the chosen time sits near its
  top with the times before it in view; picking a time closes it
- In `Columns`, each column scrolls so the chosen option sits in the middle
  with its neighbours in view

## More motion

- Typing a new value scrolls the open columns to follow it
- With reduced motion, the popup appears without the slide and fade

## Responsive behavior

- The field fills the width you give it; the button stays at its end
- The list is 240px wide and shows seven and a half rows, so it reads as
  one that scrolls
- Columns show seven rows and scroll; their width and row height follow
  the picker's size
- The popup is drawn above other content, so a card's clipping never cuts
  it
- Colors come from the active theme, so light and dark themes work without
  extra setup

## Related

- [Date picker](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/time/date_picker.rs):
  one calendar day in a field with a popup calendar
- [Time field](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/time/time_field.rs):
  the typed field on its own, without the popup
- [Input](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/input):
  the kit's text input
- [Select](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/select.rs):
  pick one option from a list
