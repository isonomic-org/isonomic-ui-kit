# Run panel

Show a run's progress, outputs and sources beside the conversation.
`RunPanel` fills the height of its parent and reads the side pane width
from the theme (300 px by default). The close button stays above the
scrolling lists.

```rust
use isonomic_ui::component::IconName;
use isonomic_ui::*;
use isonomic_ui_extra::run_panel::{
    RunAction, RunContext, RunOutput, RunPanel, RunStep, StepState,
};

fn details(on_action: impl Fn(&RunAction, &mut Window, &mut App) + 'static) -> RunPanel {
    RunPanel::new("run", on_action)
        .step(RunStep::new("read", "Read responses", StepState::Done))
        .step(RunStep::new("draft", "Write report", StepState::Current))
        .step(RunStep::new("review", "Check citations", StepState::Waiting))
        .output(
            RunOutput::new("report", IconName::File, "Survey report")
                .description("First draft")
                .writing(true),
        )
        .output(RunOutput::new("notes", IconName::FileText, "Notes").state("Ready"))
        .context(RunContext::new("survey", IconName::File, "Survey.csv", "File"))
}
```

Supply the newest output first. It gets the preview card. While the owner
sets `.writing(true)`, the card shows skeleton lines. An older output in
this state gets the label “Still writing”. Use `.state(...)` for a custom
label and `.labels(RunPanelLabels { .. })` on the panel to translate the
headings and status words.

| Activation | Owner receives |
| --- | --- |
| Progress, Outputs or Context | `OpenSection(RunSection)` to open the full list |
| Step | `OpenStep(id)` |
| Preview card or output row | `OpenOutput(id)` |
| File, skill or other source | `OpenContext(id)` |
| Close button | `Close` to dismiss the pane |

Use a stable id unique within each list. The same handler receives clicks,
Enter and Space. Screen readers hear the step's state with its name.
The spinner and skeleton follow the system's reduced motion preference.
