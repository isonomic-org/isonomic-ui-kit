# Notice stack

Announcements stacked one behind another and read one at a time. The front
card can be read and used; the next ones peek out below it, and dismissing
the front card brings the next one forward. Pressing the edges that peek out
lays every notice out in full, each with its own buttons.

## When to use

- A handful of announcements in a corner of the app: a new feature, planned
  downtime, an invitation waiting
- Messages that should stay put until someone closes them, rather than
  disappearing on a timer

## When not to use

- A message that needs an answer before people can go on: use a dialog
- Many notifications at once: beyond three or four, use an inbox or an
  activity list such as [`ActivityRecap`]
- A brief confirmation that goes away by itself: use [`ToastQueue`] or the
  window's `push_notification`

[`ActivityRecap`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/activity_recap.rs
[`ToastQueue`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/toast_queue.rs

## Usage

Add notices front to back. Each takes an id, a title, and optionally a
badge, a sentence and one action. `on_dismiss` hears the id of each notice
closed, so you can mark it read.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::notice_stack::{Notice, NoticeStack};

fn mark_read(_id: &str) {}

fn open_status_page() {}

fn announcements() -> impl IntoElement {
    NoticeStack::new("announcements")
        .notice(
            Notice::new("downtime", "Planned downtime on Saturday")
                .badge("Heads up")
                .text("Sync pauses from 01:00 to 01:45 UTC while storage is moved.")
                .external_action("Status page", |_event, _window, _cx| open_status_page()),
        )
        .notice(
            Notice::new("shared-views", "Views can now be shared")
                .badge("New")
                .text("Send a saved view to a teammate with its filters intact."),
        )
        .notice(Notice::new("invite", "Ines invited you to Finance"))
        .on_dismiss(|id, _window, _cx| mark_read(id))
}
```

The stack remembers what was dismissed under its id, so a notice stays gone
even when you pass it in again; notices with new ids join at their place.

## API reference

### NoticeStack

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `NoticeStack::new` | `impl Into<ElementId>` | none | An empty stack; the id keys what has been dismissed. |
| `notice` | `Notice` | none | Adds a notice behind those already added. |
| `notices` | `IntoIterator<Item = Notice>` | none | Adds several, the first in front. |
| `on_dismiss` | `Fn(&SharedString, &mut Window, &mut App)` | none | Called with the id of a notice closed with its close button. |
| `Styled` methods | `w`, `max_w`, `mt_4`, ... | full width up to 420 px | Size and place the stack. |

### Notice

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Notice::new` | `(id, title)` | none | A notice; the id is what `on_dismiss` receives. |
| `badge` | `impl Into<SharedString>` | none | A small label above the title, shown in capitals. |
| `text` | `impl Into<SharedString>` | none | A sentence or two under the title. |
| `action` | `(label, Fn(&ClickEvent, &mut Window, &mut App))` | none | The one button on the card. |
| `external_action` | `(label, Fn(&ClickEvent, &mut Window, &mut App))` | none | The same, with an icon and a spoken note that it leaves the app. |

[`NoticeStack`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/notice_stack.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the front card's close and action buttons, then the edges behind it; laid out, through every card's buttons and Show less |
| `Enter` or `Space` | Runs the action, dismisses the notice, or lays the notices out or stacks them again |
| `Escape` | Stacks laid-out notices again and puts focus on the control that lays them out |

## Accessibility

- The stack is a region named "Notifications"
- While stacked, only the front card has content and buttons; the cards
  behind are drawn as bare edges, so nothing hidden is read or focused
- The edges behind are one button, named after how many notices wait, such
  as "Show 2 more notices", and marked as collapsed; once the notices are
  laid out, "Show fewer notices" stacks them again
- The close button is named after the notice, such as "Dismiss Planned
  downtime on Saturday"
- An external action adds ", opens outside the app" to its spoken name

## Motion

- The card that comes to the front rises into place and fades in; when
  reduced motion is on, it is simply shown

## Responsive behavior

- Fills its container up to 420 px wide
- Up to two cards behind the front one peek out below it, each a little
  narrower; the edges lighten under the pointer and darken while held
- Laid out, the notices stand in a column, the first one in front
- Light and dark follow the active theme

## Related

- [`QuickDecisionList`]: open questions with two quick answers each
- [`TipsGrid`]: brief tips laid out in a grid, each with a single button
- [`ToastQueue`]: brief messages that come and go on their own

[`QuickDecisionList`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/quick_decision_list.rs
[`TipsGrid`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/tips_grid.rs
