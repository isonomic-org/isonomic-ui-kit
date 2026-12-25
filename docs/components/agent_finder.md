# Agent finder

A run of several agents laid out like a file browser window. Each agent is a
folder that holds its subagents, each tool call is a document inside the
agent that made it, and a quick look shows what the tool received and what
it answered.

## When to use

- Letting people explore a run the way they explore files on disk: agents as
  folders, helpers nested inside, tool calls as documents
- Reviewing what each agent actually did, one document at a time, with the
  request and the response side by side in the quick look
- Runs large enough that a single picture of everything would be crowded, so
  stepping into one folder at a time keeps the view readable

## When not to use

- Showing who works on what over time, and where work changes hands: reach for
  the handoff swimlanes or the agent metro map
- Showing the whole hierarchy at once: the agent run tree or the agent org
  chart fit better
- Reading every message and call in strict time order: use a timeline or a
  message stream instead

## Usage

The finder is an entity: build the agents, then create it with a title and
the list of top level folders.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_finder::{AgentFinder, FinderAgent, FinderFile, FinderStatus};

struct ReleaseRun {
    finder: Entity<AgentFinder>,
}

impl ReleaseRun {
    fn new(cx: &mut Context<Self>) -> Self {
        let agents = vec![
            FinderAgent::new("lead", "Release lead")
                .status(FinderStatus::Running)
                .progress(0.4)
                .child(FinderAgent::new("notes", "Notes writer").status(FinderStatus::Done))
                .file(FinderFile::new("tag", "tag-v2.4.log").tool("git.tag")),
            FinderAgent::new("qa", "Smoke tester").status(FinderStatus::Waiting),
        ];
        let finder = cx.new(|cx| AgentFinder::new("Release 2.4", agents, cx));
        Self { finder }
    }
}

impl Render for ReleaseRun {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.finder.clone())
    }
}
```

## Examples

### Live

Keep the finder on screen while the run goes on and hand it fresh agents with
`set_agents`. It stays in the folder it was showing as long as that folder
still exists, and its events tell you what the reader selected or opened.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_finder::{
    AgentFinder, FinderAgent, FinderEvent, FinderItem, FinderStatus,
};

struct LiveRun {
    finder: Entity<AgentFinder>,
    status_line: SharedString,
    _events: Subscription,
}

fn snapshot(step: f32) -> Vec<FinderAgent> {
    vec![
        FinderAgent::new("crawler", "Crawler")
            .status(FinderStatus::Running)
            .progress(step)
            .tokens(52_300),
    ]
}

impl LiveRun {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let finder = cx
            .new(|cx| AgentFinder::new("Site audit", snapshot(0.1), cx).subtitle("Started 09:14"));
        let events = cx.subscribe_in(&finder, window, |this: &mut Self, _, event, _, cx| {
            this.status_line = match event {
                FinderEvent::Select(Some(FinderItem::Agent(id))) => format!("Agent {id}"),
                FinderEvent::Select(Some(FinderItem::File(id))) => format!("Document {id}"),
                FinderEvent::Select(None) => "Nothing selected".into(),
                FinderEvent::Open(id) => format!("Inside {id}"),
                FinderEvent::OpenFile(id, owner) => format!("{id}, made by {owner}"),
            }
            .into();
            cx.notify();
        });
        Self {
            finder,
            status_line: "".into(),
            _events: events,
        }
    }

    fn advance(&mut self, step: f32, cx: &mut Context<Self>) {
        self.finder
            .update(cx, |finder, cx| finder.set_agents(snapshot(step), cx));
    }
}

impl Render for LiveRun {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.finder.clone())
            .child(self.status_line.clone())
    }
}
```

### Tool calls as documents

A `FinderFile` is one tool call. The extension of its name picks its kind, and
`exchange` stores the request and the response that the quick look shows.
Mark a call that went wrong with `failed(true)`.

```rust
use isonomic_ui_extra::agent_finder::{FinderAgent, FinderFile, FinderStatus};

fn deployer() -> FinderAgent {
    FinderAgent::new("deploy", "Deployer")
        .status(FinderStatus::Failed)
        .model("Small model")
        .task("Roll the build out to staging")
        .file(
            FinderFile::new("plan", "rollout.json")
                .tool("infra.plan")
                .size("3 KB")
                .duration("1.2 s")
                .exchange("{ \"env\": \"staging\" }", "{ \"changes\": 4 }"),
        )
        .file(
            FinderFile::new("apply", "apply.log")
                .tool("shell.run")
                .duration("40.5 s")
                .failed(true)
                .exchange(
                    "infra apply --env staging",
                    "error: quota exceeded for volumes",
                ),
        )
}
```

### The list view

Start in the list with `view(FinderView::List)`. Rows show columns, and a
folder opens in place with the Right arrow instead of replacing the view.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::agent_finder::{AgentFinder, FinderAgent, FinderView};

fn as_list(agents: Vec<FinderAgent>, cx: &mut App) -> Entity<AgentFinder> {
    cx.new(|cx| AgentFinder::new("Nightly import", agents, cx).view(FinderView::List))
}
```

## API reference

### AgentFinder

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `AgentFinder::new` | `(impl Into<SharedString>, Vec<FinderAgent>, &mut Context<Self>)` | none | The top folder's name and what it holds. |
| `subtitle` | `impl Into<SharedString>` | none | A line under the title, such as when the run began. |
| `view` | `FinderView` | `FinderView::Icons` | Start with big icons or with rows. |
| `set_query` | `(impl Into<SharedString>, &mut Context<Self>)` | empty | Fills the search field; everything in the run whose name matches is listed. |
| `set_agents` | `(Vec<FinderAgent>, &mut Context<Self>)` | none | Replace the run, keeping the open folder when it still exists. |
| `selected` | `Option<&FinderItem>` | `None` | The item currently selected. |
| `FinderAgent::new` | `(id, name)` | none | One agent's folder. |
| `FinderAgent::status` | `FinderStatus` | `Idle` | The coloured tag: running, waiting, failed and done; idle shows none. |
| `FinderAgent::progress` | `f32` | none | From 0 to 1, drawn under a running folder; without it the bar sweeps back and forth. |
| `FinderAgent::model` / `task` / `tokens` | `SharedString` / `SharedString` / `u64` | none | Details shown in the list columns and the quick look. |
| `FinderAgent::child` / `file` | `FinderAgent` / `FinderFile` | none | Add a subagent or a document; subagents sort before documents. |
| `FinderFile::new` | `(id, name)` | none | One tool call; the kind comes from the name's extension. |
| `FinderFile::kind` | `impl Into<SharedString>` | from the name | Override the kind word. |
| `FinderFile::tool` / `size` / `duration` | `impl Into<SharedString>` | none | Which tool ran, how big the result was and how long it took. |
| `FinderFile::exchange` | `(request, response)` | none | The text the quick look shows. |
| `FinderFile::failed` | `bool` | `false` | Marks the call as failed. |

### Events

`AgentFinder` emits `FinderEvent`; subscribe to it with `cx.subscribe` or
`cx.subscribe_in`.

| Event | Payload | Description |
| --- | --- | --- |
| `FinderEvent::Select` | `Option<FinderItem>` | The selection changed: an agent, a document or nothing. |
| `FinderEvent::Open` | `SharedString` | An agent's folder was opened. |
| `FinderEvent::OpenFile` | `(SharedString, SharedString)` | A document was opened, with the id of the agent it belongs to. |

Source: [`agent_finder.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_finder.rs)

## Accessibility

- The icon view is a list box and the list view a tree; each item reports
  whether it is selected, and folders in the tree report whether they are open
- Arrow keys move between items; in the icon view Up and Down jump a whole
  row, while Home jumps to the first item and End to the last
- A search field in the header finds agents and documents anywhere in the
  run, and a panel on the right describes what is selected, or the whole run
- Enter steps into a folder or opens a document, Space shows or hides the quick look,
  Backspace steps up a level and Escape closes the quick look
- In the list, Right opens a folder in place and Left closes it again
- Every item is announced by its name, its status and its contents, such as
  "Ledger, Waiting, 1 subagent, 1 document" or "sync.log, Log file, failed"
- The quick look is a dialog with its own label and a close button

## Motion

- Items fade in one after another, a few milliseconds apart, when a folder
  opens
- A running agent without a known progress shows a bar that sweeps across
  its track
- Folder carets in the list turn as rows open and close
- The quick look eases in and out
- With reduced motion on, transitions finish at once

## Responsive behavior

- The finder fills the width it is given and lays its icons out in as many
  columns as fit; the arrow keys follow the columns that were painted
- Token counts gain thousands separators, and from ten million up they are
  shortened to millions or billions
- Colours come from the theme, so light and dark themes work without extra
  setup

## Notes

- Build the tree from the run itself: each agent with its helpers as
  children and one document per tool call
- Give documents an extension that matches what came back, such as `.json`
  for structured results or `.log` for command output, so the right icon and
  kind are shown
- Keep requests and responses short and readable: the quick look shows them
  as they are
- An agent waiting on a helper should not look further along than that helper

## Related

- Agent run tree: the whole tree of a run at once, with status and cost on
  every node
- Agent org chart: people and agents together, with reporting lines
- Agent timeline lanes: each agent's work laid out along a time axis
