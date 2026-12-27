# Permission prompt

An assistant asks for one specific right, and says who is asking, why, and
exactly what will happen. The right can be given just once, for this chat,
for a while, or always; once answered the prompt folds into a single line
with the time left and a way to revoke it.

## When to use

- An assistant reaches an action it may not take yet and asks for that one
  right: publishing a site, sending mail on someone's behalf, moving money
- Giving access for a limited time instead of for good: one use, the rest of
  the chat, a set number of minutes, or until revoked
- Any case where the exact effect, the files, the recipients or the sums,
  should be visible before someone agrees

## When not to use

- Deciding in advance how much an assistant may do in general: use
  [`AutonomyLevelControl`]
- Signing off on finished work before it is sent: use [`ApprovalCard`]
- Connecting a service for the first time: that belongs to the service's own
  sign-in and consent screen

[`AutonomyLevelControl`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/autonomy_level_control.rs
[`ApprovalCard`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/approval_card.rs

## Usage

Say who asks and what for, where it happens, why, and list what will
happen. Without `decision` the prompt keeps the answer itself and reports it
through `on_decision_change`.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::permission_prompt::{PermissionItem, PermissionPrompt};

fn publish_request() -> impl IntoElement {
    PermissionPrompt::new("publish-docs", "Docs assistant", "publish the handbook")
        .target("handbook site, production")
        .target_icon(IconName::Globe)
        .reason("The review thread signed off on every changed page this morning.")
        .preview_title("Pages that change")
        .item(PermissionItem::new("onboarding.md").meta("+42 -7").icon(IconName::FileText))
        .item(PermissionItem::new("expenses.md").meta("+3 -3").icon(IconName::FileText))
        .on_decision_change(|decision, _window, _cx| match decision {
            Some(answer) if answer.allow => println!("allowed: {:?}", answer.scope),
            Some(_) => println!("denied"),
            None => println!("ask again"),
        })
}
```

## Examples

### Keep the answer and check it at run time

Hold the decision in your view, pass it back with `decision`, and ask
`permits` where the assistant acts. A timed right stops holding when it runs
out.

```rust
use std::time::Instant;

use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::permission_prompt::{
    PermissionDecision, PermissionItem, PermissionPrompt, PermissionRisk,
};

struct PayoutGate {
    decision: Option<PermissionDecision>,
}

impl PayoutGate {
    fn may_pay(&self) -> bool {
        self.decision
            .is_some_and(|decision| decision.permits(Instant::now()))
    }
}

impl Render for PayoutGate {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let gate = cx.entity();
        PermissionPrompt::new("payouts", "Payroll assistant", "send 6 contractor payouts")
            .target("Business account")
            .target_icon(IconName::Building2)
            .risk(PermissionRisk::Risky)
            .item(PermissionItem::new("Studio Halden").meta("2,400.00"))
            .item(PermissionItem::new("R. Achterberg").meta("980.00"))
            .item(PermissionItem::new("Four more contractors").meta("5,115.00"))
            .decision(self.decision)
            .on_decision_change(move |decision, _window, cx| {
                let decision = decision.copied();
                gate.update(cx, |this, cx| {
                    this.decision = decision;
                    cx.notify();
                })
            })
    }
}
```

### Only short grants

`scopes` limits the choices of how long, and `duration` sets how long a
timed right lasts. With a single choice the switch is hidden.

```rust
use std::time::Duration;

use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::permission_prompt::{PermissionPrompt, PermissionScope};

fn short_grants() -> impl IntoElement {
    PermissionPrompt::new("calendar-write", "Scheduling assistant", "move your meetings")
        .target("Work calendar")
        .target_icon(IconName::Calendar)
        .scopes([PermissionScope::Once, PermissionScope::Timed])
        .default_scope(PermissionScope::Timed)
        .duration(Duration::from_secs(15 * 60))
}

fn once_only() -> impl IntoElement {
    PermissionPrompt::new("wipe-cache", "Build assistant", "clear the build cache")
        .scopes([PermissionScope::Once])
}
```

### A command or a change shown whole

`preview` shows long text in full, in the mono face and wrapped, such as the
exact command to run. It can also hold a diff.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::inline_diff_review::InlineDiffReview;
use isonomic_ui_extra::permission_prompt::{PermissionPreview, PermissionPrompt};

fn command_request() -> impl IntoElement {
    PermissionPrompt::new("migrate", "Database assistant", "run a migration")
        .target("orders database")
        .target_icon(IconName::HardDrive)
        .preview(
            PermissionPreview::new("bin/migrate --to 2026_11_30_add_refunds --lock-timeout 5s")
                .title("Command")
                .max_height(px(160.)),
        )
}

fn edit_request() -> impl IntoElement {
    PermissionPrompt::new("policy-edit", "Writing assistant", "edit the leave policy")
        .target("policies/leave.md")
        .target_icon(IconName::File)
        .preview(PermissionPreview::new("").title("Change").diff(InlineDiffReview::new(
            "leave-diff",
            "Leave requests need two weeks' notice.",
            "Leave requests need ten working days' notice.",
        )))
}
```

## API reference

### PermissionPrompt

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `PermissionPrompt::new` | `(id, who, action)` | none | `who` wants to `action`, as in "Build assistant wants to run a command". |
| `target` | `impl Into<SharedString>` | none | Where it happens, such as a repository or an account. |
| `target_icon` | `IconName` | none | An icon for the tool, beside the target. |
| `risk` | `PermissionRisk` | `Risky` | `Safe`, `Risky` or `Destructive`; destructive never offers Always and says "This can't be undone." as labelled text. |
| `reason` | `impl Into<SharedString>` | none | Why the right is needed, in the assistant's words. |
| `item` | `PermissionItem` | none | One concrete thing that will happen. |
| `preview_title` | `impl Into<SharedString>` | `"What it will do"` | The heading over the items. |
| `preview_limit` | `usize` | `3` | Items shown before "N more". |
| `preview` | `PermissionPreview` | none | Long text shown whole, optionally with a diff. |
| `scopes` | `IntoIterator<Item = PermissionScope>` | all four | The choices of how long: `Once`, `Chat`, `Timed`, `Always`. |
| `default_scope` | `PermissionScope` | `Once` | The choice picked at first. |
| `duration` | `Duration` | one hour | How long a timed right holds. |
| `deliberate_allow` | `bool` | on for risky and destructive | Only the modified `Enter` allows; a plain `Enter` does nothing. |
| `decision` | `Option<PermissionDecision>` | none | Holds the answer from outside; `None` while waiting. |
| `on_decision_change` | `Fn(Option<&PermissionDecision>, &mut Window, &mut App)` | none | Allow and Deny give the answer; Revoke, Change and Ask again give `None`. |
| `Styled` methods | `w`, `mt_4`, ... | full width up to 400 px | Size and place the card. |
| `frozen` | `bool` | `false` | Draws an answered prompt read-only: its folded line without Change, Revoke or Ask again. This is how a decision is drawn again from history. |
| `unanswered` | `Option<Unanswered>` | `None` | Shows that nobody answered, `Expired` or `Withdrawn`: one quiet line with the cause, never drawn as a refusal, taking no input. |

### PermissionItem

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `PermissionItem::new` | `impl Into<SharedString>` | none | A file, a recipient, an amount. |
| `meta` | `impl Into<SharedString>` | none | A short value on the right, such as "+12 -4" or a sum. |
| `icon` | `IconName` | `IconName::File` | The icon in front of the label. |

### PermissionPreview

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `PermissionPreview::new` | `impl Into<SharedString>` | none | The text to show whole; empty for a diff alone. |
| `title` | `impl Into<SharedString>` | `"Preview"` | The heading over the box. |
| `diff` | `impl IntoElement` | none | A diff under the text. |
| `max_height` | `impl Into<Pixels>` | 240 px | How tall the box grows before it scrolls. |

### PermissionDecision

| Field / method | Type | Description |
| --- | --- | --- |
| `allow` | `bool` | Whether the right was given. |
| `scope` | `PermissionScope` | For how long. |
| `at` | `Instant` | When the answer was given. |
| `until` | `Option<Instant>` | When a timed right runs out. |
| `permits(now)` | `bool` | Whether the right holds at `now`. |

[`PermissionPrompt`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/permission_prompt.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Enter` | Allows with the chosen length, for a safe prompt |
| `Cmd` or `Ctrl` with `Enter` | Allows a risky or destructive prompt; a plain `Enter` does nothing there |
| `Escape` | Denies |
| Left or Right | Picks how long; stops at the ends |
| Arrow keys in the preview | Scroll a long preview once it has focus |

## Accessibility

- While it waits the card is a group named by its question, such as "Docs
  assistant wants to publish the handbook"
- How long is a radio group named "How long"; the Allow button names the
  choice, such as "Allow for 1 hour"
- The keys for Allow and Deny are shown beside the buttons as key caps
- The preview box is a document named by its title, so long text can be
  read in full
- Once answered, the single line says "Allowed for 1 hour", "Allowed this
  once" or that it was denied, with a check or a cross

## Motion

- Answering folds the card into its single line at once
- While a timed right runs, the time left counts down every second

## Responsive behavior

- Fills its container up to 400 px wide
- Long text in the preview wraps and never cuts off with an ellipsis; past
  its height it scrolls
- Light and dark follow the active theme

## Implementation notes

- The prompt only asks: keep the decision and call `permits(now)` where the
  assistant acts
- A destructive action is never offered for good, even when `scopes` lists
  `Always`
- Revoke, Change and Ask again all report `None`: treat that as not allowed,
  ask again
- A right given once is yours to use up: clear the decision after the
  action runs
- Keep the items concrete, file names, addresses, sums: that is what lets
  people say yes with confidence

## Related

- [`AutonomyLevelControl`]: how much an assistant may do on its own, set in
  advance
- [`ApprovalCard`]: an assistant asks before it acts, with approve and deny
- [`TaskInboxBoard`]: every background task in one list, with what needs a
  person
- [`ToolActivity`]: an assistant's tool calls, one line each

[`TaskInboxBoard`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/task_inbox_board.rs
[`ToolActivity`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/tool_activity.rs

## Guides

- [`AgentWorkbench`]: one place for what is running, who started it and what
  needs a person
- [`AutonomyLevelControl`]: keeping people in control, from standing levels
  to single requests like this one
- [`ApprovalCard`]: what to show before an assistant acts, and how to answer
  many requests at once

[`AgentWorkbench`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_workbench.rs
