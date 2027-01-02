# Segmented switcher

A short row of choices joined into one control, with exactly one of them
on. The chosen segment sits on a raised pill that slides across when another
is clicked; segments can lead with an icon and carry a count, and any one
can be turned off.

## When to use

- Flipping between a handful of views onto the same data: dashboard
  sections, rows or a board or dates, billed per month or per year
- A setting that applies the moment it is picked, with every option kept on
  screen

## When not to use

- Seven or more options, or wordy labels: a `Select` or a menu fits better
- Picks that only count after Save is pressed in a form: radio buttons are
  clearer for that
- A single on or off: that is a `Switch`

## Usage

The switcher draws the index you give it; keep that index in your view and
update it from `on_select`. Name the group with `label` so screen readers
know what is being chosen.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::segmented_switcher::{Segment, SegmentedSwitcher};

struct ReportSections {
    section: usize,
    unread_alerts: usize,
}

impl Render for ReportSections {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        SegmentedSwitcher::new(
            "report-section",
            vec![
                Segment::new("Summary"),
                Segment::new("Trends"),
                Segment::new("Exports"),
                Segment::new("Alerts").count(self.unread_alerts),
            ],
            self.section,
        )
        .label("Report section")
        .on_select(move |ix, _window, cx| {
            view.update(cx, |this, cx| {
                this.section = ix;
                cx.notify();
            })
        })
    }
}
```

## Examples

### Compact view switch with icons

Use `tray()` to join adjacent targets in a 30 px small or 36 px medium
tray. The targets are 26 or 30 px high, with 14 or 15 px icons and a
6 px gap between icon and label. The standard track keeps its 24 and
28 px heights and 2 px gap between targets.

```rust
use isonomic_ui::component::{IconName, Sizable as _};
use isonomic_ui::*;
use isonomic_ui_extra::segmented_switcher::{Segment, SegmentedSwitcher};

fn layout_switch(current: usize) -> impl IntoElement {
    SegmentedSwitcher::new(
        "task-layout",
        vec![
            Segment::new("Rows").icon(IconName::Menu),
            Segment::new("Columns").icon(IconName::LayoutDashboard),
            Segment::new("Dates").icon(IconName::Calendar),
        ],
        current,
    )
    .label("Task layout")
    .tray()
    .small()
}
```

### Full width, with a segment turned off

`fill` shares the width equally between the segments. A disabled segment
keeps its place but ignores presses, and arrow keys pass over it.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::segmented_switcher::{Segment, SegmentedSwitcher};

fn billing_cycle(current: usize, yearly_available: bool) -> impl IntoElement {
    div().w(px(320.)).child(
        SegmentedSwitcher::new(
            "billing-cycle",
            vec![
                Segment::new("Monthly"),
                Segment::new("Quarterly"),
                Segment::new("Yearly").disabled(!yearly_available),
            ],
            current,
        )
        .label("Billing cycle")
        .fill(),
    )
}
```

## API reference

### SegmentedSwitcher

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `SegmentedSwitcher::new` | `(impl Into<ElementId>, Vec<Segment>, usize)` | none | The segments and the index that is on. |
| `on_select` | `Fn(usize, &mut Window, &mut App)` | none | Called with the index picked by pointer or keyboard; not called for the one already on. |
| `label` | `impl Into<SharedString>` | `"Choices"` | Names the group for screen readers. |
| `fill` | none | off | Fills its container with equal segments. |
| `select_on_press` | none | off | Selects on primary mouse down. Releasing outside the target keeps the selection. |
| `tray` | none | off | Joins small and medium targets in an inset track. Other sizes use the standard track. |
| `spaced_tray` | none | off | Spaces medium targets 2 px apart in a 32 px tray. Each 26 px target has 10 px of horizontal padding. Other sizes keep the standard track. |
| `xsmall` / `small` / `medium` / `large` | `Sizable` | `medium` | The control's size; small sizes also use smaller icons and gaps. |
| `Styled` methods | `mt_2`, `w`, ... | none | Place the control. |

### Segment

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Segment::new` | `impl Into<SharedString>` | none | A choice with its label. |
| `icon` | `IconName` | none | An icon before the label. |
| `count` | `usize` | none | A small count after the label; large numbers shorten, 1,250 to "1.2k". |
| `disabled` | `bool` | `false` | Turns this choice off. |

### Helpers

- `segment_label(label, count)`: what a segment is announced as, such as
  "Alerts, 3"
- `short_count(count)`: the shortened count a segment shows
- `step_segment(selected, enabled, key)`: where an arrow, `Home` or `End`
  moves, skipping segments that are off

[`SegmentedSwitcher`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/segmented_switcher.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Focuses the control; the whole row is one tab stop |
| Left or Right (also Up or Down) | Picks the previous or next segment that is on, wrapping at the ends |
| `Home` or `End` | Picks the first or last segment that is on |

## Accessibility

- The control is a group named by `label`, holding the segments as tabs
- A segment with a count is announced with it, such as "Alerts, 3"
- Disabled segments are skipped by the arrow keys
- The focused segment shows the kit's focus ring

## Motion

- Clicking another segment slides the raised pill across to it
- Moving with the keyboard makes the pill jump at once, so it keeps up with
  the keys

## Responsive behavior

- Sizes itself to its segments, or fills its container with `fill`
- Light and dark follow the active theme

## Related

- `DatePicker`: a calendar for one date or a range
- [`FilterMenu`]: grouped filters with removable chips
- `DataTable`: rows and columns with sortable headers
- `TabBar`: the kit's tabs, which the switcher is built on

[`FilterMenu`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/filter_menu.rs

## Overview

A switch with one choice on at a time, whose raised pill slides on a click
and jumps when the keyboard moves it.

## Usage with your data

Build the segments from your own list of modes and map the picked index back
to the mode.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::segmented_switcher::{Segment, SegmentedSwitcher};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Ask,
    Draft,
    Run,
}

const MODES: [(Mode, &str); 3] = [(Mode::Ask, "Ask"), (Mode::Draft, "Draft"), (Mode::Run, "Run")];

struct Assistant {
    mode: Mode,
}

impl Render for Assistant {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let selected = MODES.iter().position(|(mode, _)| *mode == self.mode).unwrap_or(0);
        let segments = MODES.iter().map(|(_, name)| Segment::new(*name)).collect();
        SegmentedSwitcher::new("assistant-mode", segments, selected)
            .label("Mode")
            .on_select(move |ix, _window, cx| {
                view.update(cx, |this, cx| {
                    this.mode = MODES[ix].0;
                    cx.notify();
                })
            })
    }
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `SegmentedSwitcher::new` | segments: `Vec<Segment>` | none | The segments in order. |
| `SegmentedSwitcher::new` | selected: `usize` | none | The segment that is on. |
| `on_select` | `Fn(usize, &mut Window, &mut App)` | none | Called on a click or an arrow key. |
| `label` | `impl Into<SharedString>` | `"Choices"` | The group's accessible name. |
| `small` / `medium` | `Sizable` | `medium` | A smaller or the default height. |
| `Segment::disabled` | `bool` | `false` | Turns one segment off. |
