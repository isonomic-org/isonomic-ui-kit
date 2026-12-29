# Approval stack

Requests that wait on a person, shown as a deck of cards. The front card
holds one request in full: who is asking, what would happen, the details
that matter and how risky it is. Approve, reject or edit it, and the next
card moves up. An undo line names the last decision.

## When to use

- A person has to sign off before an assistant runs a tool, moves money,
  sends a message or changes something that is hard to take back
- A run waits on approvals and the reviewer needs the asker, the action and
  its details on one card
- Working through several requests in a row, with the count of what is left
  and a way to undo the last step

## When not to use

- Setting how much an assistant may do without asking: use the autonomy
  level control
- Nudging a run while it keeps going: use the run steering panel
- A single yes-or-no question inside a conversation: use the approval card
  or the permission prompt

## Usage

The stack does not keep the requests itself. Your view owns the list,
passes it in front card first, and removes a request when `on_decide`
reports it.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::approval_stack::{
    ApprovalStack, PendingRequest, RequestRisk, StackDecision,
};

struct Reviews {
    waiting: Vec<PendingRequest>,
    done: usize,
    last: Option<(SharedString, StackDecision)>,
}

impl Reviews {
    fn new() -> Self {
        let waiting = vec![
            PendingRequest::new(
                "refund",
                "Support desk",
                "Refund order 8812",
                RequestRisk::High,
            )
            .detail("Amount", "$86.00")
            .detail("Customer", "Since 2021")
            .asked("4 min ago"),
            PendingRequest::new(
                "tag",
                "Inbox helper",
                "Tag 31 threads as billing",
                RequestRisk::Low,
            )
            .asked("10 min ago"),
        ];
        Self {
            waiting,
            done: 0,
            last: None,
        }
    }
}

impl Render for Reviews {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let decide = cx.entity().downgrade();
        let undo = decide.clone();
        ApprovalStack::new("reviews", self.waiting.clone())
            .decided(self.done)
            .last(self.last.clone())
            .on_decide(move |id, decision, _window, cx| {
                let id = id.clone();
                let _ = decide.update(cx, |this, cx| {
                    if let Some(at) = this.waiting.iter().position(|r| r.id == id) {
                        let request = this.waiting.remove(at);
                        this.last = Some((request.action, decision));
                        this.done += 1;
                    }
                    cx.notify();
                });
            })
            .on_undo(move |_window, cx| {
                let _ = undo.update(cx, |this, cx| {
                    this.last = None;
                    cx.notify();
                });
            })
    }
}
```

## Examples

### A request to edit before approving

Edit is a decision like the others: `on_decide` receives
`StackDecision::Edit`, and your view opens whatever editor fits the request,
then puts the changed request back at the front.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::approval_stack::{
    ApprovalStack, PendingRequest, RequestRisk, StackDecision,
};

fn editable(on_edit: impl Fn(&SharedString) + 'static) -> impl IntoElement {
    let request = PendingRequest::new(
        "mail",
        "Outreach",
        "Email the spring offer",
        RequestRisk::Medium,
    )
    .detail("Recipients", "1,904 trial users")
    .detail("Subject", "Your trial, extended");
    ApprovalStack::new("outreach", vec![request]).on_decide(move |id, decision, _window, _cx| {
        if decision == StackDecision::Edit {
            on_edit(id);
        }
    })
}
```

### Decided elsewhere

When a request is settled somewhere else, drop it from the list you pass
in and show your own words on the undo line with `note`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::approval_stack::{ApprovalStack, PendingRequest};

fn settled_elsewhere(waiting: Vec<PendingRequest>, settled: usize) -> impl IntoElement {
    ApprovalStack::new("shared-queue", waiting)
        .decided(settled)
        .note(Some("Approved by a teammate: Rotate the API keys".into()))
}
```

## API reference

### ApprovalStack

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ApprovalStack::new` | `(impl Into<ElementId>, Vec<PendingRequest>)` | none | The id and the waiting requests; the first one is the front card. |
| `decided` | `usize` | `0` | How many requests were decided already, for the counter. |
| `last` | `Option<(SharedString, StackDecision)>` | `None` | The last decision as the action and what was decided, for the undo line. |
| `note` | `Option<SharedString>` | `None` | Your own words for the undo line, in place of `last`. |
| `on_decide` | `Fn(&SharedString, StackDecision, &mut Window, &mut App)` | none | Called with the front request's id and the decision. |
| `on_undo` | `Fn(&mut Window, &mut App)` | none | Called when the reviewer undoes the last decision. |
| `grant_scopes` | `bool` | `false` | Approving asks for how long: once, for this session or always. |
| `queue` | `bool` | `false` | Shows the requests as a triage queue instead of a deck. |
| `on_grant` | `Fn(&[SharedString], GrantScope, &mut Window, &mut App)` | none | Called with the granted ids and the scope. |
| `on_reject_many` | `Fn(&[SharedString], &mut Window, &mut App)` | none | Called with the ids rejected together in the queue. |
| `goal` | `impl Into<SharedString>` | none | What the run is for, in the header. |
| `run_status` | `impl Into<SharedString>` | none | How the run stands, under the header. |
| `history` | `Vec<DecidedRequest>` | empty | Decided requests, newest first, listed under the deck in place of the undo line. |

### Decided rows

With a `history`, each decided request is a row naming the action, who asked
and what was decided. Clicking a row, or Enter or Space on it, opens it to say
who asked and when; clicking it again closes it. Only one row is open at a
time, and a new decision or an undo closes it. The newest row keeps its Undo
button beside it whether it is open or not.

### DecidedRequest

`DecidedRequest::new(action, from, decision, when)`: what it did, who asked,
the `StackDecision` and when, as written.

### PendingRequest

| Field | Type | Description |
| --- | --- | --- |
| `id` | `SharedString` | Identifies the request in callbacks. |
| `from` | `SharedString` | Who is asking. |
| `action` | `SharedString` | What would happen, in one line. |
| `details` | `Vec<(SharedString, SharedString)>` | Label and value pairs, added with `detail`. |
| `risk` | `RequestRisk` | `Low`, `Medium` or `High`. |
| `asked` | `SharedString` | When it was asked, as written, set with `asked`. |

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves focus to the stack. |
| `A` | Approves the front card (once, when scopes are on). |
| `S` / `W` | With scopes on: approves for this session or always. |
| `R` | Rejects the front card. |
| `E` | Asks to edit the front card. |
| `U` | Undoes the last decision. |
| `Escape` | Closes the full context or an open decided row; with nothing open, lets go of the stack. |
| `Up` / `Down` | In the queue: moves between rows. |
| `Space` | In the queue: picks or unpicks the row. |
| `F` | In the queue: steps the risk filter. |

## Accessibility

- The stack is a labelled region; its label counts the waiting requests and
  names the action at the front
- Every button names the request it acts on, such as "Reject: Refund order
  8812", so it makes sense out of context
- Risk is written as a word on the card, never shown by colour alone
- In the queue, rows form a list; each row reads its action and whether it
  is picked

## Motion

- The two cards after the front one peek out underneath, so the reviewer
  sees at a glance that more are waiting
- When the front card is decided and removed, the next one takes its place

## Responsive behavior

- The stack fills the width it is given up to 440 pixels and sits directly
  in your panel, with no frame of its own around it
- Colours come from the active theme, so light and dark follow the
  application

## Implementation notes

- Add a request the moment it is asked, and take it out of the list only
  once `on_decide` or `on_grant` reports it
- Keep `action` to what exactly happens ("Refund order 8812") and put the
  why and the numbers in `details`
- Keep your own history of decisions if the reviewer needs to undo more
  than the last one; the stack shows only the latest

## Related

- [Approval card](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_card.rs):
  one request to approve or decline inside a conversation
- [Permission prompt](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/permission_prompt.rs):
  asks to let a tool run, with how long the permission lasts
- [Autonomy level control](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/autonomy_level_control.rs):
  sets how much an assistant may do without asking
- [Run steering panel](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/run_steering_panel.rs):
  guides a run while it works

## Overview

Tool calls waiting on the user, sorted by risk. Turn on `queue` and the
requests become rows, riskiest first under a risk filter, with a box on each
row so many can be granted or rejected together; every grant says how long
it lasts, and the last step can be undone.

## Usage with your data

Feed the queue your own requests and pass each grant on to your runtime.
`grant_note` and `reject_note` give ready-made words for the undo line.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::approval_stack::{
    ApprovalStack, GrantScope, PendingRequest, RequestRisk, grant_note,
};

struct ToolCalls {
    waiting: Vec<PendingRequest>,
    note: Option<SharedString>,
}

impl ToolCalls {
    fn new() -> Self {
        let waiting = vec![
            PendingRequest::new(
                "ls",
                "Build helper",
                "List the assets folder",
                RequestRisk::Low,
            ),
            PendingRequest::new(
                "rm",
                "Build helper",
                "Delete the cache folder",
                RequestRisk::High,
            ),
        ];
        Self {
            waiting,
            note: None,
        }
    }
}

impl Render for ToolCalls {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity().downgrade();
        ApprovalStack::new("tool-calls", self.waiting.clone())
            .queue(true)
            .note(self.note.clone())
            .on_grant(move |ids, scope: GrantScope, _window, cx| {
                let ids = ids.to_vec();
                let _ = me.update(cx, |this, cx| {
                    let actions: Vec<SharedString> = this
                        .waiting
                        .iter()
                        .filter(|r| ids.contains(&r.id))
                        .map(|r| r.action.clone())
                        .collect();
                    this.waiting.retain(|r| !ids.contains(&r.id));
                    this.note = Some(grant_note(&actions, scope).into());
                    cx.notify();
                });
            })
    }
}
```

## Props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `queue` | `bool` | `false` | Rows sorted riskiest first, filtered by risk, with a box to pick each. |
| `on_grant` | `Fn(&[SharedString], GrantScope, &mut Window, &mut App)` | none | One row or every picked row was granted; without it each counts as approved. |
| `on_reject_many` | `Fn(&[SharedString], &mut Window, &mut App)` | none | Every picked row was rejected; without it each is rejected in turn. |
| `on_undo` | `Fn(&mut Window, &mut App)` | none | The reviewer undid the last step. |
| `note` | `Option<SharedString>` | `None` | The undo line, for example from `grant_note` or `reject_note`. |

`GrantScope` is `Once`, `Session` or `Always`; `label`, `words` and `key`
give its button text, its phrase for the undo line and its shortcut.

```rust
use isonomic_ui_extra::approval_stack::GrantScope;

fn scope_buttons() -> Vec<&'static str> {
    GrantScope::ALL.into_iter().map(GrantScope::label).collect()
}
```
