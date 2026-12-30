# Repo map

`RepoMap` shows open files and edits on a repository treemap.
Each file has a tile sized by line count and grouped by folder. Markers
show who has the file open. A single editor tints the tile in their colour.
Multiple editors trigger a conflict highlight. When nobody is editing,
the tile shows the last editor's tint only if they are still listed.

## When to use

- Tracking open files, edits and conflicts when several participants
  work in one repository
- The footprint of a run at a glance, as the map fills with the agents'
  colours
- Catching two agents writing the same file before their changes clash

## When not to use

- What fills a single agent's context window: use the context treemap
- The commits of a branch in order: use the commit trail
- Changes line by line: use a diff view such as the file change review

## Usage

Pass the files with their sizes, each with the edits made to it, and the
agents with the file they are at. An edit names the agent by its id. The
map is an element, so build it on every render from your current state.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::repo_map::{RepoAction, RepoAgent, RepoEdit, RepoFile, RepoMap};

fn checkout_service() -> impl IntoElement {
    let files = vec![
        RepoFile::new("src/cart/total.rs", 380).edits([RepoEdit::new("pricing", 41, 9)]),
        RepoFile::new("src/cart/coupon.rs", 210),
        RepoFile::new("src/payment/card.rs", 520).edits([RepoEdit::new("payments", 12, 30)]),
        RepoFile::new("src/payment/refund.rs", 160),
        RepoFile::new("tests/cart.rs", 290),
        RepoFile::new("Cargo.toml", 45),
    ];
    let agents = vec![
        RepoAgent::new("pricing", "Pricing")
            .at("src/cart/coupon.rs", RepoAction::Edit)
            .task("Stack coupons with sale prices"),
        RepoAgent::new("payments", "Payments")
            .at("tests/cart.rs", RepoAction::Read)
            .task("Retry declined cards once"),
    ];
    RepoMap::new("checkout-map", files, agents)
        .title("checkout")
        .branch("feat/coupon-stacking")
}
```

## Examples

### Follow your agents' tool calls

Keep the files and agents in your view and update them as tool calls
arrive: when an agent opens a file, move it there with `at`; when it
finishes writing, append a `RepoEdit` to that file. Two agents editing the
same file make the tile blink orange.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::repo_map::{RepoAction, RepoAgent, RepoEdit, RepoFile, RepoMap};

enum ToolCall {
    Open {
        agent: usize,
        path: SharedString,
        writing: bool,
    },
    Wrote {
        agent: SharedString,
        path: SharedString,
        added: u32,
        removed: u32,
    },
}

struct LiveRepo {
    files: Vec<(SharedString, u32, Vec<RepoEdit>)>,
    agents: Vec<RepoAgent>,
}

impl LiveRepo {
    fn apply(&mut self, call: ToolCall, cx: &mut Context<Self>) {
        match call {
            ToolCall::Open {
                agent,
                path,
                writing,
            } => {
                let action = if writing {
                    RepoAction::Edit
                } else {
                    RepoAction::Read
                };
                if let Some(slot) = self.agents.get_mut(agent) {
                    *slot = slot.clone().at(path, action);
                }
            }
            ToolCall::Wrote {
                agent,
                path,
                added,
                removed,
            } => {
                if let Some(file) = self.files.iter_mut().find(|file| file.0 == path) {
                    file.2.push(RepoEdit::new(agent, added, removed));
                }
            }
        }
        cx.notify();
    }
}

impl Render for LiveRepo {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let files = self
            .files
            .iter()
            .map(|(path, lines, edits)| RepoFile::new(path.clone(), *lines).edits(edits.clone()));
        RepoMap::new("live-repo", files, self.agents.clone()).title("api")
    }
}
```

### Group deeper folders

Files are grouped by their first two folder levels by default, so
`src/cart` and `src/payment` are separate groups. Raise `depth` to split
deeper trees, or set it to 1 to group by top folder only.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::repo_map::{RepoAgent, RepoFile, RepoMap};

fn by_top_folder(files: Vec<RepoFile>) -> impl IntoElement {
    RepoMap::new("top-level", files, Vec::<RepoAgent>::new())
        .title("monorepo")
        .depth(1)
}

fn three_levels(files: Vec<RepoFile>, agents: Vec<RepoAgent>) -> impl IntoElement {
    RepoMap::new("three-levels", files, agents)
        .title("monorepo")
        .depth(3)
}
```

## API reference

### RepoMap

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, impl IntoIterator<Item = RepoFile>, impl IntoIterator<Item = RepoAgent>)` | none | A map of these files with these agents in them. |
| `title` | `impl Into<SharedString>` | none | The repository's name, in the header. |
| `branch` | `impl Into<SharedString>` | none | The branch the agents work on, beside the name. |
| `depth` | `usize` | `2` | How many folder levels group the files; at least one. |
| `Styled` methods | `StyleRefinement` | none | Size and place the map like any other element. |

## More props

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `RepoFile::new` | `(path, lines: u32)` | none | A file; its folder groups it and its lines set its area. Repeated paths are drawn only once. |
| `RepoFile::edits` | `impl IntoIterator<Item = RepoEdit>` | none | Who changed it and by how much, oldest first; the latest editor tints the tile. |
| `RepoEdit::new` | `(agent_id, added: u32, removed: u32)` | none | One change, shown on the tile as "+added −removed". |
| `RepoAgent::new` | `(id, name)` | none | An agent; edits refer to it by id, and its mark is drawn from the id. |
| `RepoAgent::color` | `impl Into<Hsla>` | from the palette | Its colour on the map and in the bar. |
| `RepoAgent::at` | `(path, RepoAction)` | none | The file it is at and what it does there. |
| `RepoAgent::task` | `impl Into<SharedString>` | none | What it is working on. |
| `RepoAction` | `Edit`, `Read` | `Edit` | `Edit` fills the file with the agent's colour; `Read` outlines it in that colour. |

The layout helpers are public too: `squarify`, `folder`, `group` and
`format_lines`.

[`RepoMap`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/repo_map.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the agents in the bar, then onto the map as one stop |
| `Left` / `Right` / `Up` / `Down` | Steps through the files, folder after folder, showing each one's card |
| `Home` / `End` | Goes to the first or the last file |
| `Enter` / `Space` | On an agent in the bar, keeps its files clear and fades the others |
| `Escape` | Hides the file's card, or lets go of the agent you picked |

## Accessibility

- The file in focus is described in full: its path, its lines, who is
  editing or reading it, and who changed what, with "conflict" when two
  agents write it at once
- Each agent in the bar is a button that stays pressed while picked, and
  its name includes how many files it touched
- A status region announces each time an agent opens a different file
- Focus rings appear only when the keyboard is used

## Motion

- An agent's mark glides from one file to the next
- A file being written shimmers in the agent's colour, and a conflict
  blinks orange until one of the agents moves on
- When reduced motion is on, marks jump, tiles take their colour at once
  and conflicts stay a steady orange

## Responsive behavior

- The map keeps a fixed height and recomputes the tiles whenever its width
  changes; a tile shows the file's name and line count when it is big
  enough
- Below 480 pixels the map grows taller and the agents in the bar wrap
- Long paths and names are cut short with an ellipsis; the file's card
  holds the full text
- Colors come from the active theme, so light and dark themes work without
  extra setup

## Implementation notes

- Keep agent ids stable: an agent's colour and mark come from them
- Keep the order of the files stable, so neighbouring tiles stay together
  and the map does not jump
- Add an edit when an agent leaves a file it wrote, and move the agent with
  `at` to where it is now

## Related

- [Context treemap](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/context_treemap.rs):
  the parts of one agent's context window as tiles
- [Commit trail](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/commit_trail.rs):
  the commits of a branch, one line each
- [File change review](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/file_change_review.rs):
  changed files with hunks to keep or revert
