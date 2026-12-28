# Project summary card

A small card that sums a project up in two lines and opens for quick edits.
Closed, it shows the name, the status, who is on it, when it is due and how
many subtasks are done. Open, the status becomes a menu, people can be taken
off and subtasks can be ticked, and a footer counts what is left beside an
Open button that takes people to the whole project.

## When to use

- Boards, lists and side panels holding many projects at once, where each
  project's details should take a single click to reach
- Any item with a one-line summary and a little more underneath, such as a
  ticket, a sales deal or an agent's run
- Small changes that do not deserve a page or drawer of their own

## When not to use

- Long text or complete forms: give those a drawer or a page, since the card
  only covers a glance and a quick change
- Packed tables: opening a row would shove every row below it down
- Details that should never be hidden: show them on a plain card

## Usage

The card is a plain element and holds no state of its own: pass the project
in, and apply each edit it reports.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::project_summary_card::{ProjectStatus, ProjectSummaryCard, Subtask};

fn launch_card() -> impl IntoElement {
    ProjectSummaryCard::new("launch", "Spring launch", ProjectStatus::AtRisk)
        .people(vec!["Hana Ito".into(), "Marco Silva".into()])
        .due("Mar 14")
        .subtasks(vec![
            Subtask::new("copy", "Write the landing copy").done(true),
            Subtask::new("video", "Cut the teaser video"),
            Subtask::new("press", "Brief the press list"),
        ])
}
```

## Examples

### Saving what people change

Keep the project in your view and update it from `on_edit`. The card reports
opening and closing too, so the open state lives with you as well, and
`ProjectEdit::Open` when the footer's Open button asks for the full project.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::project_summary_card::{
    ProjectEdit, ProjectStatus, ProjectSummaryCard, Subtask,
};

struct Project {
    open: bool,
    showing_page: bool,
    status: ProjectStatus,
    people: Vec<SharedString>,
    subtasks: Vec<Subtask>,
}

impl Project {
    fn apply(&mut self, edit: ProjectEdit) {
        match edit {
            ProjectEdit::Toggle => self.open = !self.open,
            ProjectEdit::Open => self.showing_page = true,
            ProjectEdit::Status(status) => self.status = status,
            ProjectEdit::RemovePerson(name) => self.people.retain(|person| *person != name),
            ProjectEdit::Subtask(id, done) => {
                if let Some(task) = self.subtasks.iter_mut().find(|task| task.id == id) {
                    task.done = done;
                }
            }
        }
    }
}

impl Render for Project {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity();
        ProjectSummaryCard::new("audit", "Year end audit", self.status)
            .people(self.people.clone())
            .due("Jan 31")
            .subtasks(self.subtasks.clone())
            .open(self.open)
            .on_edit(move |edit, _window, cx| {
                this.update(cx, |project, cx| {
                    project.apply(edit);
                    cx.notify();
                })
            })
            .w(px(300.))
    }
}
```

### Starting open

Pass `open(true)` to show the card ready for edits, for instance on the
project that was just created.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::project_summary_card::{ProjectStatus, ProjectSummaryCard, Subtask};

fn fresh_project() -> impl IntoElement {
    ProjectSummaryCard::new("onboard", "Onboard new hires", ProjectStatus::OnTrack)
        .people(vec!["Femi Adeyemi".into()])
        .subtasks(vec![Subtask::new("laptops", "Order laptops")])
        .open(true)
}
```

## API reference

### ProjectSummaryCard

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `ProjectSummaryCard::new` | `(impl Into<ElementId>, impl Into<SharedString>, ProjectStatus)` | none | The project's name and how it is going. |
| `people` | `Vec<SharedString>` | empty | Who is on it, shown by the first letter of their name; each can be taken off when the card is open. |
| `due` | `impl Into<SharedString>` | none | A ready to show date, such as `"Mar 14"`, written as "Due Mar 14". |
| `subtasks` | `Vec<Subtask>` | empty | Each becomes a row with a checkbox; the head counts how many are done. |
| `open` | `bool` | `false` | Whether the card shows its edits. |
| `on_edit` | `Fn(ProjectEdit, &mut Window, &mut App)` | none | Called with every edit; apply it and render again. |
| `Subtask::new` / `done` | `(id, label)` / `bool` | not done | One subtask. |
| `ProjectStatus` | `OnTrack`, `AtRisk`, `OffTrack`, `Done` | none | The status, each with its own tone. |

The card also implements `Styled`, so width and margins work as on any
element.

### Edits

| Edit | Payload | Description |
| --- | --- | --- |
| `ProjectEdit::Toggle` | none | The head was pressed: open or close the card. |
| `ProjectEdit::Status` | `ProjectStatus` | A new status was picked from the menu. |
| `ProjectEdit::RemovePerson` | `SharedString` | A person was taken off. |
| `ProjectEdit::Subtask` | `(SharedString, bool)` | A subtask was ticked (`true`) or unticked. |
| `ProjectEdit::Open` | none | The footer's Open button was pressed: show the whole project. |

Source: [`project_summary_card.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/project_summary_card.rs)

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Enter` / `Space` | On the head, opens or closes the card |
| `Tab` | Moves through the status menu, the people, the subtasks and the Open button |
| `Space` | Toggles the focused subtask's checkbox |
| `Escape` | Closes the status menu |

## Accessibility

- A ring on the left fills as subtasks are done, with how many are left in
  the middle
- The head is a single button that reports whether the card is open, and its
  label carries the summary: name, status and how many subtasks are done
- Subtasks are checkboxes named after their label
- Each person's remove button says whom it takes off the project
- The status menu is a regular menu, walked with the arrow keys
- The footer's Open button is named after the project, such as "Open Year
  end audit"

## Motion

- Opening keeps the header fixed and reveals the editing rows under it

## Responsive behavior

- The card takes the width you give it; a long name is cut short with an
  ellipsis
- Colours and tones come from the theme, so light and dark themes work
  without extra setup

## Notes

- An open card is taller than a closed one, so leave space below it in a list
- Twelve or so subtasks are about the most a quick card can show well; group
  them before that

## Related

- Grouped setup checklist: steps with ticks and a progress count
- Agent loop: an agent's plan and how far it has got
- Activity recap: a short summary of what changed
