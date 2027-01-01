# Setting toggle row

One setting that is either on or off, laid out as a full row: a title, a
quiet line on what the setting does, and a switch at the far end. A click
anywhere on the row flips it, and the row can show that a change is being
saved, that the save failed, or that the setting is locked.

## Overview

A settings row for choices that take effect as soon as they change. While
your application saves the new value, the switch keeps its focus beside a short
"Saving…" note; a failed save puts its reason under the row in the danger
colour, and a locked row explains why it cannot be changed.

## When to use

- Preferences that apply the moment they are flipped, such as alerts,
  optional features or a display mode.
- Lists of settings where each row names the setting on the left and
  carries its switch on the right.

## When not to use

- Values gathered in a form and submitted together, or accepting terms:
  use a checkbox.
- Anything with more than two states: use a segmented control or a select.

## Usage

The row holds no state of its own: pass the current value to `new`, and in
`on_change` store the value that was asked for. Here a view keeps the value
and marks the row as saving while it writes the change.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::setting_toggle_row::SettingToggleRow;

struct AlertSettings {
    weekly_report: bool,
    saving: bool,
    error: Option<SharedString>,
}

impl Render for AlertSettings {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        SettingToggleRow::new("weekly-report", "Weekly report", self.weekly_report)
            .description("A summary of spending and open invoices every Monday")
            .saving(self.saving)
            .error(self.error.clone())
            .on_change(move |value, _window, cx| {
                view.update(cx, |settings, cx| {
                    settings.weekly_report = value;
                    settings.saving = true;
                    settings.error = None;
                    cx.notify();
                })
                .ok();
            })
    }
}
```

### Locked settings

`locked` disables the switch, adds a small lock mark after the title and
shows the reason under the description.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::setting_toggle_row::SettingToggleRow;

fn locked_row() -> impl IntoElement {
    SettingToggleRow::new("audit-log", "Audit log export", false)
        .description("Send every change to your own storage")
        .locked("Available on the Business plan")
}
```

## API reference

### SettingToggleRow

[`SettingToggleRow`] is a `RenderOnce` element that also implements
`Styled`, so width, margins and other layout can be set on it directly.

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(impl Into<ElementId>, impl Into<SharedString>, bool)` | required | The row's id, its title and whether the setting is on. |
| `description` | `impl Into<SharedString>` | none | A muted second line under the title. |
| `saving` | `bool` | `false` | Keeps the switch in place, shows “Saving…” and ignores presses. |
| `error` | `Option<SharedString>` | `None` | Why the last change did not save, shown under the row. |
| `locked` | `impl Into<SharedString>` | none | Locks the setting and shows the reason. |
| `on_change` | `Fn(bool, &mut Window, &mut App)` | none | Called with the value asked for, from the switch or the row. |

`spoken_setting(title, on, saving, locked)` returns the sentence the row
gives assistive technology, such as "Weekly report, on, saving".

[`SettingToggleRow`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/setting_toggle_row.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Space` | Flips the focused switch |
| `Tab` | Moves focus to the next control |

## Accessibility

- The switch is the one control in the row that is announced, labelled
  with the row's title; the click area behind the row has no role.
- The row is a group whose label reads the title, the state and, when it
  applies, "saving" or the lock reason.
- A locked or saving row ignores presses, so nothing changes while a
  value is in flight.

## Motion

- The thumb slides to its new side; while the pointer holds it down it
  stretches toward the side it is heading to, then springs back.
- The track colour blends from its off colour to its on colour instead of
  switching on a single frame.
- A toggle from the keyboard lands at once, and the kit's reduced-motion
  setting removes the travel.
- The row's hover tint fades in and out.

## Responsive behavior

- The row fills the width it is given; long titles and descriptions wrap
  while the switch keeps its size at the end.
- Colours come from the active theme, so the row follows light and dark
  themes without extra work.

## Related

- Checkbox: for choices saved with a form, with a label and a mixed state.
- Switch: the bare control from `isonomic_ui::component::switch`, for
  places that need a switch without the settings row around it.
- Select: picks one of several options.
- Button: primary, secondary, ghost and danger actions.
