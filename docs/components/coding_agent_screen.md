# Repository task screen

A full screen for an agent working inside a repository. The conversation
sits on one side, with the tool calls the agent made, the commands it ran,
its live status and the composer for the next instruction. The other side
holds the change to review and the requests waiting for approval. The
screen is not a single type: it is assembled from components of
`isonomic-ui-extra`, and this page shows how.

## Usage

Keep the composer as an entity in your view and listen to its events.
Render the transcript and the status bar in a scrolling column, and the
review panel and approvals in a fixed-width column beside it. Feed each
part from your agent runtime.

```rust
use std::time::Duration;

use isonomic_ui::component::{ActiveTheme as _, IconName, h_flex, v_flex};
use isonomic_ui::*;
use isonomic_ui_extra::approval_stack::{ApprovalStack, PendingRequest, RequestRisk};
use isonomic_ui_extra::file_change_review::{
    ChangeKind, FileChange, FileChangeReview, Hunk, HunkLine,
};
use isonomic_ui_extra::prompt_composer::{PromptComposer, PromptComposerEvent};
use isonomic_ui_extra::run_status_bar::{RunStatus, RunStatusBar};
use isonomic_ui_extra::terminal_output::{
    RunStatus as CommandStatus, TerminalLine, TerminalOutput,
};
use isonomic_ui_extra::tool_call_card::{ToolCallCard, ToolCallGroup, ToolCallStatus};

struct AgentScreen {
    composer: Entity<PromptComposer>,
    pending: Vec<PendingRequest>,
    _composer_events: Subscription,
}

impl AgentScreen {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer =
            cx.new(|cx| PromptComposer::new("Ask the agent to change something", window, cx));
        let events = cx.subscribe(&composer, |_this: &mut Self, _, event, _cx| {
            if let PromptComposerEvent::Submit { text, .. } = event {
                println!("send to the agent: {text}");
            }
        });
        let pending = vec![
            PendingRequest::new(
                "push",
                "Parser task",
                "Push the branch and open a pull request",
                RequestRisk::Medium,
            )
            .asked("just now"),
        ];
        Self {
            composer,
            pending,
            _composer_events: events,
        }
    }

    fn changes() -> Vec<FileChange> {
        vec![
            FileChange::new("parser", "src/parser.rs", ChangeKind::Modified).hunk(
                Hunk::new("trim", 14, 14).lines([
                    HunkLine::context("fn parse(input: &str) -> Doc {"),
                    HunkLine::removed("    let text = input;"),
                    HunkLine::added("    let text = input.trim_end();"),
                    HunkLine::context("}"),
                ]),
            ),
        ]
    }
}

impl Render for AgentScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line = cx.theme().border;
        let tools = ToolCallGroup::new("turn-tools").call(
            ToolCallCard::new("find", "code.search", ToolCallStatus::Success)
                .icon(IconName::Search)
                .summary("Looked for the parser entry point")
                .duration(Duration::from_millis(180)),
        );
        let tests = TerminalOutput::new("turn-tests", "cargo test parser")
            .lines(vec![TerminalLine::info("test result: ok. 12 passed")])
            .status(CommandStatus::Succeeded)
            .exit_code(0)
            .max_height(px(140.));
        let conversation = v_flex()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .id("transcript")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .child(v_flex().gap_4().child(tools).child(tests)),
            )
            .child(
                v_flex()
                    .gap_2()
                    .p_4()
                    .child(
                        RunStatusBar::new("run", RunStatus::Running)
                            .message("Waiting for approval to push")
                            .elapsed(Duration::from_secs(48)),
                    )
                    .child(self.composer.clone()),
            );
        let review = v_flex()
            .w(px(400.))
            .border_l_1()
            .border_color(line)
            .p_4()
            .gap_4()
            .child(FileChangeReview::new("change", Self::changes()).stacked())
            .child(ApprovalStack::new("approvals", self.pending.clone()));
        h_flex().size_full().child(conversation).child(review)
    }
}
```

## Props

The parts of the screen and what each one takes from your runtime.

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `PromptComposer::new` | `(placeholder, &mut Window, &mut Context<PromptComposer>)` | none | The composer entity. Subscribe to `PromptComposerEvent::Submit` for the text and `Stop` to halt the run. |
| `PromptComposer::set_modes` | `(Vec<ComposerMode>, Option<SharedString>, cx)` | none | Ask, plan and act modes, or any you define. |
| `PromptComposer::set_context` | `(Vec<ContextItem>, Option<usize>, cx)` | none | The files in the agent's context and the token budget. |
| `PromptComposer::set_busy` | `(bool, cx)` | `false` | While the agent works the composer shows Stop instead of Send. |
| `ToolCallGroup::call` | `ToolCallCard` | none | One line per tool call, folding open to its arguments and result. |
| `TerminalOutput::new` | `(id, command)` | none | The latest command, its output, status and exit code. |
| `RunStatusBar::new` | `(id, RunStatus)` | none | The live status line above the composer, with `on_stop` for a Stop button. |
| `FileChangeReview::new` | `(id, Vec<FileChange>)` | none | The changed files with hunks to keep or revert. |
| `FileChangeReview::on_apply` | `Fn(&[KeptHunks], &mut Window, &mut App)` | none | Applies the hunks that were kept. |
| `FileChangeReview::on_discard` | `Fn(&mut Window, &mut App)` | none | Throws every change away. |
| `FileChangeReview::applying` | `bool` | `false` | Shows Apply as busy. |
| `ApprovalStack::new` | `(id, Vec<PendingRequest>)` | none | Requests waiting for a person, decided one at a time with `on_decide`. |
| `CheckpointTimeline::on_rewind` | `Fn(&Checkpoint, &mut Window, &mut App)` | none | Optional: the run's checkpoints, with rewind to any of them. |

Hold the screen's data in one struct of your own and build each part from
it on every render:

```rust
use isonomic_ui::*;
use isonomic_ui_extra::approval_stack::PendingRequest;
use isonomic_ui_extra::checkpoint_timeline::Checkpoint;
use isonomic_ui_extra::file_change_review::FileChange;
use isonomic_ui_extra::terminal_output::TerminalLine;

struct CodingRun {
    title: SharedString,
    repo: SharedString,
    branch: SharedString,
    model: SharedString,
    working: bool,
    status_line: Option<SharedString>,
    changes: Vec<FileChange>,
    last_command: SharedString,
    output: Vec<TerminalLine>,
    checkpoints: Vec<Checkpoint>,
    waiting: Vec<PendingRequest>,
}
```

The two columns sit side by side at any width: the review column keeps a
fixed width and the conversation takes the rest. Give the screen's parent a
height so both columns can scroll.
