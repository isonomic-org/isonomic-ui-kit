# Approval card

`ApprovalCard` lets an agent ask before it acts. It names the action, shows
a risk badge and a preview of what will happen, offers Approve and Deny with
keyboard shortcuts, can count down to an automatic refusal, and folds into a
single resolved row once someone decides.

## When to use

- An agent is about to do something that is hard to take back, such as
  mailing customers, removing files, paying or deploying, and a person must
  agree first
- Tool calls that need consent inside a chat or a run log, with one card
  for every call that is waiting
- Requests that should lapse by themselves when nobody responds

## When not to use

- Many open requests that people go through in one sitting: use the
  approval stack or the quick decision list
- Small actions that are easy to reverse: run them and offer an undo
- Destructive actions the person started on their own: a confirmation
  dialog is the better fit

## Usage

Give the card an id and the action as an imperative title, then the
concrete values as details. The card keeps its own status until you pass
one in.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::approval_card::{ApprovalCard, ApprovalRisk};

fn archive_request() -> impl IntoElement {
    ApprovalCard::new("archive-threads", "Archive old threads")
        .description("Threads with no reply since March")
        .icon(IconName::FolderClosed)
        .risk(ApprovalRisk::Low)
        .detail("Threads", "312")
        .detail("Folder", "Archive / 2026")
        .on_approve(|always, _window, _cx| {
            println!("archive approved, remember choice: {always}");
        })
}
```

## Examples

### Controlled, with a custom preview and Edit

Hold the status in your own view and pass it with `status`. `preview` puts
any element above the details, and `on_edit` adds an Edit button before
Deny. Setting the status back to `Pending` opens a fresh request.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::approval_card::{ApprovalCard, ApprovalRisk, ApprovalStatus};

struct Newsletter {
    status: ApprovalStatus,
}

impl Render for Newsletter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_yes = cx.entity();
        let on_no = cx.entity();
        let recipients = div()
            .flex()
            .gap_2()
            .child("ana@example.com")
            .child("li@example.com")
            .child("+ 1,204 more");
        ApprovalCard::new("newsletter", "Send the November newsletter")
            .description("Monthly product update")
            .icon(IconName::Inbox)
            .risk(ApprovalRisk::Medium)
            .preview(recipients)
            .detail("Subject", "What shipped in November")
            .status(self.status)
            .on_approve(move |_always, _window, cx| {
                on_yes.update(cx, |this, cx| {
                    this.status = ApprovalStatus::Approved;
                    cx.notify();
                })
            })
            .on_deny(move |_reason, _window, cx| {
                on_no.update(cx, |this, cx| {
                    this.status = ApprovalStatus::Denied;
                    cx.notify();
                })
            })
            .on_edit(|_window, _cx| println!("open the draft"))
    }
}
```

### Deploy with a countdown, no Always option

`expires_in` starts a countdown; when it runs out the card calls `on_deny`
with `DenyReason::Expired`. Turn the checkbox off with `allow_always(false)`
for actions that should always be asked about.

```rust
use std::time::Duration;

use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::approval_card::{ApprovalCard, ApprovalRisk, DenyReason};

fn deploy_request() -> impl IntoElement {
    ApprovalCard::new("deploy-api", "Deploy the API to production")
        .icon(IconName::Globe)
        .risk(ApprovalRisk::High)
        .detail("Build", "api 4.12.0")
        .detail("Region", "eu-west")
        .expires_in(Duration::from_secs(60))
        .allow_always(false)
        .approve_label("Deploy")
        .on_deny(|reason, _window, _cx| match reason {
            DenyReason::Declined => println!("deploy refused"),
            DenyReason::Expired => println!("deploy request lapsed"),
        })
}
```

## API Reference

### ApprovalCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ApprovalCard::new` | `(impl Into<ElementId>, impl Into<SharedString>)` | none | The id and the action as the title, which is also the card's name for assistive technology. |
| `description` | `impl Into<SharedString>` | none | A single line of context under the title; it truncates. |
| `risk` | `ApprovalRisk` | none | A tinted badge in the header: `Low`, `Medium` or `High`. Without it no badge shows. |
| `icon` | `IconName` | `IconName::CircleAlert` | The icon in the header tile. |
| `detail` | `(label, value)` | none | Adds a labelled row to the preview; call once per row. |
| `preview` | `impl IntoElement` | none | Your own content above the details, such as recipients or a diff. |
| `status` | `ApprovalStatus` | none | Controls where the request stands; back to `Pending` starts over. |
| `default_status` | `ApprovalStatus` | `Pending` | The starting status when the card tracks it itself. |
| `on_approve` | `Fn(bool, &mut Window, &mut App)` | none | Runs on Approve or the shortcut; the flag says whether "always allow" was ticked. |
| `on_deny` | `Fn(DenyReason, &mut Window, &mut App)` | none | Runs on Deny, on Escape, or with `Expired` when time runs out. |
| `on_edit` | `Fn(&mut Window, &mut App)` | none | Shows an Edit button before Deny. |
| `expires_in` | `Duration` | none | Time until the request lapses, shown as "Expires in 0:42" beside the buttons. |
| `busy` | `bool` | `false` | Locks the card and shows Approve as busy while the action starts. |
| `allow_always` | `bool` | `true` | Whether the "always allow" checkbox shows. |
| `always_label` | `impl Into<SharedString>` | `"Always allow this action"` | Text of that checkbox. |
| `approve_label` | `impl Into<SharedString>` | `"Approve"` | Text of the primary button. |
| `deny_label` | `impl Into<SharedString>` | `"Deny"` | Text of the quiet button. |
| `shortcuts` | `bool` | `true` | Whether the shortcut hints appear on the buttons; the keys work regardless. |
| `split_approve` | `bool` | `false` | Approve becomes a split button: it allows once, its menu item (`always_label`) allows for good; no checkbox, buttons at the start. |
| `irreversible` / `irreversible_note` | `bool` / `impl Into<SharedString>` | off | A note that the action cannot be taken back, "This can't be undone." by default, exposed as labelled text. |
| `Styled` methods | `StyleRefinement` | none | Size and place the card like any other element. |
| `unanswered` | `Option<Unanswered>` | `None` | Shows that nobody decided: `Expired` or `Withdrawn` folds the card to its resolved row with the cause and an hourglass or stop icon, never drawn as a denial, whatever the status. A request that runs out on its own countdown is drawn the same way. |

## More props

The values the card takes and reports.

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ApprovalRisk` | `Low`, `Medium`, `High` | none | Easy to undo; visible to others or costly; impossible to undo. |
| `ApprovalStatus` | `Pending`, `Approved`, `Denied` | `Pending` | Waiting, said yes, or said no (an expired request counts as denied). |
| `DenyReason` | `Declined`, `Expired` | none | Passed to `on_deny`: a person refused, or the countdown ended. |

[`ApprovalCard`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_card.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Cmd+Enter` / `Ctrl+Enter` | Approves while focus is inside the card (Command on a Mac, Control elsewhere) |
| `Escape` | Denies while focus is inside the card |
| `Tab` | Moves between the checkbox, Edit, Deny and Approve |

## Accessibility

- The title names the card for screen readers, and the description adds
  context
- Deny and Approve are real buttons with their labels as accessible names;
  the shortcut hints are decoration
- The countdown is plain text that pauses while the pointer rests on the
  card, so nobody is rushed while reading
- While `busy` is set the buttons stay in place but do nothing, so focus is
  not lost

## Motion

- After a decision the card collapses into a compact row with a check or a
  cross
- The countdown changes once a second with no animation, and switches to
  the warning color for its final ten seconds
- Hovering the card holds the countdown still

## Responsive behavior

- The card fills its container up to 440 pixels wide
- The "always allow" checkbox never shrinks below its label, so the buttons
  wrap first in a narrow card
- Titles, descriptions and detail values truncate rather than wrap
- Colors come from the active theme, so light and dark themes work without
  extra setup

## Implementation notes

- Show one card for every tool call that needs consent, and settle the tool
  call from `on_approve` or `on_deny`
- Set `busy(true)` while the approved action is starting, so the card stays
  locked until it is under way
- Remember an approval with the "always" flag per tool and skip the card
  the next time that tool runs
- Pick the risk from what the action does: anything external, paid or
  permanent is at least `Medium`
- Word the title as a command and put recipients, amounts and targets into
  `detail` rows

## Related

- [Tool call card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/tool_call_card.rs):
  a tool call in one line that opens to its arguments and result
- [Quick decision list](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/quick_decision_list.rs):
  open questions with two fast answers each
- [Approval stack](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_stack.rs):
  many pending approvals handled one after another
- [Thinking indicator](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/thinking_indicator.rs):
  a small working state for an assistant's reply

## Guides

- Keep a person in control: ask with an approval card before anything
  irreversible, and show a permission prompt for broader access
- Before an agent acts, show what it will touch, how risky it is and how
  long the request stays open
- When many requests arrive together, batch them into an approval stack
  instead of a column of cards
