# Toast queue

Short, calm notices that pile up in a corner, leave on their own after a
while, hold still while the pointer rests on them and can carry an action
such as Undo. Only a few show at once; the rest wait behind a "+2 more"
line and move up as others leave. A stacked queue folds older notices
behind the newest and fans them out under the pointer, and a notice can be
swiped sideways to close it.

## When to use

- Brief confirmations after an action: saved, copied, sent, archived (with
  Undo)
- Work people started in the background and want to hear back about, such
  as uploads, syncs or exports, shown as a loading notice that settles later
- Errors that do not block the screen, such as a sync that failed and can be
  tried again later

## When not to use

- Mistakes in a form: show them beside the field
- Anything that needs reading in full or a decision: a dialog or an inline
  alert serves better
- Long work with detailed progress: a progress panel or a job queue view
  fits better

## Usage

Make one queue entity, place it in a corner of your layout, and push
notices into it from anywhere that can reach it. `push` returns the
notice's id.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::toast_queue::{Toast, ToastEvent, ToastQueue};

struct Inbox {
    toasts: Entity<ToastQueue>,
    _toast_events: Subscription,
}

impl Inbox {
    fn new(cx: &mut Context<Self>) -> Self {
        let toasts = cx.new(|_| ToastQueue::new());
        let _toast_events = cx.subscribe(&toasts, |_this, _queue, event: &ToastEvent, _cx| {
            if let ToastEvent::Action(id) = event {
                println!("undo for notice {id}");
            }
        });
        Self {
            toasts,
            _toast_events,
        }
    }

    fn archive(&mut self, subject: &str, cx: &mut Context<Self>) {
        let note = Toast::new(Tone::Success, format!("“{subject}” archived")).action("Undo");
        self.toasts.update(cx, |queue, cx| queue.push(note, cx));
    }
}

impl Render for Inbox {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(ToastQueue::layer(&self.toasts, cx))
    }
}
```

## Examples

### Update a notice by id

Push a loading notice when work starts, then settle it in place with
`update` once you know the outcome. Its time on screen starts again from the
new contents.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::toast_queue::{Toast, ToastQueue};

fn start_export(queue: &Entity<ToastQueue>, cx: &mut App) -> u64 {
    queue.update(cx, |queue, cx| {
        queue.push(
            Toast::new(Tone::Info, "Exporting contacts").loading(true),
            cx,
        )
    })
}

fn finish_export(queue: &Entity<ToastQueue>, id: u64, failed: bool, cx: &mut App) {
    let settled = if failed {
        Toast::new(Tone::Danger, "Export failed").body("The file was locked; try again.")
    } else {
        Toast::new(Tone::Success, "Contacts exported").second_action("Open")
    };
    queue.update(cx, |queue, cx| {
        queue.update(id, settled, cx);
    });
}
```

### A separate queue inside a panel

Every queue is its own entity, so a panel can hold one of its own, placed
inside the panel rather than the window.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::toast_queue::ToastQueue;

struct SidePanel {
    notices: Entity<ToastQueue>,
}

impl SidePanel {
    fn new(cx: &mut Context<Self>) -> Self {
        let notices = cx.new(|_| ToastQueue::new().room(2).stacked(true));
        Self { notices }
    }
}

impl Render for SidePanel {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().relative().w(px(380.)).h_full().child(
            div()
                .absolute()
                .bottom_3()
                .left_3()
                .child(self.notices.clone()),
        )
    }
}
```

## API reference

### ToastQueue

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ToastQueue::new` | `fn() -> ToastQueue` | three at a time | An empty queue; also `Default`. |
| `room` | `usize` | `3` | How many notices show at once; the rest wait behind a "+N more" line. |
| `stacked` | `bool` | `false` | Folds older notices behind the newest and fans them out under the pointer. |
| `push` | `(Toast, &mut Context<Self>) -> u64` | none | Adds a notice and returns its id. |
| `update` | `(u64, Toast, &mut Context<Self>) -> bool` | none | Changes a notice in place; `false` when it has already left. |
| `dismiss` | `(u64, &mut Context<Self>)` | none | Takes a notice away. |
| `len` / `is_empty` | `usize` / `bool` | none | How many notices are queued. |
| `ToastQueue::layer` | `(&Entity<ToastQueue>, &App) -> impl IntoElement` | none | The queue placed in the bottom end corner, `TOAST_INSET` (16 px) in, clear of page headers and first-row actions. Add it last to a window-filling, `relative` root. |

### Toast

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `Toast::new` | `(Tone, impl Into<SharedString>)` | none | A notice with its tone and title. |
| `body` | `impl Into<SharedString>` | none | A second line with the details. |
| `action` | `impl Into<SharedString>` | none | One action, such as "Undo". |
| `second_action` | `impl Into<SharedString>` | none | A quieter action shown before the first, such as "View". |
| `loading` | `bool` | `false` | Work under way: a spinner instead of the icon, and it stays until updated or closed. |

`Tone` is `Neutral`, `Info`, `Success`, `Warning` or `Danger`. A notice
stays five seconds, eight when it has an action; errors and loading notices
stay until they are closed or settled.

### ToastEvent

| Variant | Carries | Description |
| --- | --- | --- |
| `Action` | `u64` | The notice's action was pressed; the notice leaves. |
| `SecondAction` | `u64` | Its second action was pressed; the notice leaves. |
| `Dismissed` | `u64` | The notice left: closed, swiped or timed out. |

Source: [`ToastQueue`].

[`ToastQueue`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/toast_queue.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through each notice's actions and its close button. |
| `Enter` / `Space` | Presses the focused action or close button. |

## Accessibility

- Every notice is announced as a status, and an error as an alert so it is
  read first
- A notice reads its title and its second line together
- Swiping is never the only way to close a notice: each one has a close
  button too
- Each tone has its own icon, and the title always says what happened, so
  colour is never the only cue

## Motion

- In a stacked queue, older notices fold behind the newest and only their
  edges show, each a little narrower; the pointer fans them out
- A notice dragged sideways fades as it goes; past a third of its width it
  leaves, short of that it springs back
- A loading notice shows a spinner until it is settled

## Responsive behavior

- Notices keep a fixed width and grow in height with their text
- The queue sits wherever you place it, in the window or inside a panel
- Colours come from the active theme, so light and dark follow the
  application

## Implementation notes

- Create the queue once and keep its entity; push notices from event
  handlers, never while rendering
- For background work, push one loading notice and `update` it with the
  result instead of pushing a second notice
- Make each title short and move the details into `body`

## Related

- [Notice stack](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/notice_stack.rs):
  notice cards stacked behind each other
- [Onboarding checklist](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/onboarding_checklist.rs):
  a checklist that fills a progress bar as steps are done
- [File dropzone](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/file_dropzone.rs):
  files dropped in and uploaded with progress

## Overview

Notices that stack, open out on hover, wait while hovered, close by swipe
or button, and carry actions. The kit shows a plain queue fed by buttons and
a stacked one already holding a few notices.

## Usage with your data

Map the outcomes of your own operations to tones, and keep the ids of
notices you may want to change later.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::common::Tone;
use isonomic_ui_extra::toast_queue::{Toast, ToastQueue};

enum Outcome {
    Copied,
    SendFailed(String),
    Archived,
}

fn announce(queue: &Entity<ToastQueue>, outcome: Outcome, cx: &mut App) -> u64 {
    let toast = match outcome {
        Outcome::Copied => Toast::new(Tone::Success, "Link copied"),
        Outcome::SendFailed(why) => Toast::new(Tone::Danger, "Could not send").body(why),
        Outcome::Archived => Toast::new(Tone::Neutral, "Thread archived").action("Undo"),
    };
    queue.update(cx, |queue, cx| queue.push(toast, cx))
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `room` | `usize` | `3` | Notices shown at once; a "+N more" line counts the rest. |
| `stacked` | `bool` | `false` | Folds the older notices; the pointer opens them out. |
| `push` | `Toast` | none | Shows a notice and returns its id. |
| `update` | `(u64, Toast)` | none | Replaces a notice, for example a loading one that finished. |
| `dismiss` | `u64` | none | Closes a notice. |
