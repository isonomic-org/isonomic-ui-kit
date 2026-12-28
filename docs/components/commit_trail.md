# Commit trail

A branch's history drawn as a single trail, one row per commit. Each row
holds the message, a coloured label naming what sort of change it is, and its
age. Opening a row shows who wrote it and what it changed, and a merge
folds away the commits it brought in until you unfold it.

## When to use

- A branch where people and agents both commit, and readers want to see who
  wrote what without opening each commit
- A side panel or review page listing recent work, with merged branches kept
  folded until someone asks for them
- Watching an agent commit live: its row reads "Committing" and settles once
  the work is saved

## When not to use

- Reading the change itself line by line: use the inline diff review or the
  file change review
- Following the steps an agent takes rather than what it committed: use the
  agent run tree or the checkpoint timeline
- A full graph of many parallel branches crossing each other: this shows one
  branch plus the branches merged into it

## Usage

The trail is an entity. Create it with an id and the branch name, then give
it the commits, newest first.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::commit_trail::{CommitPerson, CommitTrail, TrailCommit};

fn history() -> Vec<TrailCommit> {
    vec![
        TrailCommit::new(
            "a41",
            "Cache tiles in `map_cache.rs`",
            CommitPerson::new("Lena Brandt"),
        )
        .kind("perf")
        .when("8m", "Dec 3, 2026, 2:10 PM")
        .change("a41c09e", 1, 54, 12),
        TrailCommit::new(
            "a40",
            "Write the offline guide",
            CommitPerson::agent("Scribe"),
        )
        .kind("docs")
        .when("2h", "Dec 3, 2026, 12:02 PM")
        .change("a40f7b1", 3, 120, 0),
    ]
}

fn trail(window: &mut Window, cx: &mut App) -> Entity<CommitTrail> {
    cx.new(|cx| CommitTrail::new("maps", "main", window, cx).commits(history()))
}
```

## Examples

### An agent committing live

Add the commit with `pending(true)` while it is being written. When it lands,
hand the trail the finished list with `set_commits`; the open commit stays
open if it is still there.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::commit_trail::{CommitPerson, CommitTrail, TrailCommit};

fn writing() -> TrailCommit {
    TrailCommit::new(
        "b12",
        "Add dark tiles to `style.rs`",
        CommitPerson::agent("Painter"),
    )
    .kind("feat")
    .pending(true)
}

fn landed(trail: &Entity<CommitTrail>, older: Vec<TrailCommit>, cx: &mut App) {
    let done = TrailCommit::new(
        "b12",
        "Add dark tiles to `style.rs`",
        CommitPerson::agent("Painter"),
    )
    .kind("feat")
    .when("now", "Dec 3, 2026, 2:31 PM")
    .change("b12d880", 1, 36, 2);
    let mut commits = vec![done];
    commits.extend(older);
    trail.update(cx, |trail, cx| trail.set_commits(commits, cx));
}
```

### Switch branches

With two or more `branches`, the title becomes a menu. The trail reports the
pick as `CommitTrailEvent::Branch`; load that branch's commits and pass them
to `set_branch`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::commit_trail::{CommitTrail, CommitTrailEvent, TrailCommit};

struct History {
    trail: Entity<CommitTrail>,
    _events: Subscription,
}

fn load(branch: &str) -> Vec<TrailCommit> {
    let _ = branch;
    Vec::new()
}

impl History {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let trail = cx.new(|cx| {
            CommitTrail::new("repo", "main", window, cx)
                .branches(&["main", "offline-mode"])
                .commits(load("main"))
        });
        let events = cx.subscribe_in(&trail, window, |_: &mut Self, trail, event, _, cx| {
            if let CommitTrailEvent::Branch(name) = event {
                let commits = load(name);
                let name = name.clone();
                trail.update(cx, |trail, cx| trail.set_branch(name, commits, cx));
            }
        });
        Self {
            trail,
            _events: events,
        }
    }
}

impl Render for History {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.trail.clone()
    }
}
```

### A merge, unfolded, with older history

A merge carries the commits it brought in through `commits`. Unfold it
from code with `set_unfolded`, and use `has_more` to show that the history
goes on past the last row.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::commit_trail::{CommitPerson, CommitTrail, TrailCommit};

fn merged(window: &mut Window, cx: &mut App) -> Entity<CommitTrail> {
    let merge = TrailCommit::new(
        "m7",
        "Merge `offline-mode` into `main`",
        CommitPerson::new("Ravi Nair"),
    )
    .kind("merge")
    .when("1d", "Dec 2, 2026, 4:45 PM")
    .commits(vec![
        TrailCommit::new(
            "o2",
            "Queue edits while offline",
            CommitPerson::new("Ravi Nair"),
        )
        .when("1d", "Dec 2, 2026, 3:30 PM"),
        TrailCommit::new("o1", "Detect lost connection", CommitPerson::agent("Scout"))
            .when("2d", "Dec 1, 2026, 11:00 AM"),
    ]);
    cx.new(|cx| {
        let mut trail = CommitTrail::new("merged", "main", window, cx)
            .commits(vec![merge])
            .has_more(true);
        trail.set_unfolded(&"m7".into(), true, cx);
        trail
    })
}
```

## API reference

### CommitTrail

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `CommitTrail::new` | `(id, branch, &mut Window, &mut Context<Self>)` | none | A trail for one branch. |
| `branches` | `&[&str]` | none | Branches the title can switch to; two or more turn it into a menu. |
| `commits` | `Vec<TrailCommit>` | empty | The commits, newest first. |
| `has_more` | `bool` | `false` | Older commits exist: the trail runs past the last row and fades, and "Show older commits" asks for them. |
| `set_has_more` | `(bool, &mut Context<Self>)` | `false` | The same, once the trail is shown. |
| `append_commits` | `(Vec<TrailCommit>, bool, &mut Context<Self>)` | none | Add older commits after the last one, and say whether still older ones exist. |
| `set_branch` | `(branch, Vec<TrailCommit>, &mut Context<Self>)` | none | Show another branch; closes and folds everything. |
| `set_commits` | `(Vec<TrailCommit>, &mut Context<Self>)` | none | Replace the commits, keeping what is open. |
| `open_commit` | `(Option<SharedString>, &mut Context<Self>)` | `None` | Open one commit, or close the open one. Only one is open at a time. |
| `set_unfolded` | `(&SharedString, bool, &mut Context<Self>)` | folded | Show or hide a merge's commits. |
| `opened` / `is_unfolded` | `Option<&SharedString>` / `bool` | none | Read the current state. |
| `TrailCommit::new` | `(id, message, CommitPerson)` | none | One commit. Names in backticks in the message show as chips. |
| `TrailCommit::with` | `CommitPerson` | none | A co-author, shown when the commit is open. |
| `TrailCommit::when` | `(ago, at)` | empty | The short time on the right, such as `"12m"`, and the full one inside. |
| `TrailCommit::kind` | `impl Into<SharedString>` | none | One of the built-in kinds (`feat`, `fix`, `perf`, `docs`, `merge` and the rest) or a word of your own. |
| `TrailCommit::tag` | `impl Into<SharedString>` | none | A release or tag, as a quiet chip after the message. |
| `TrailCommit::change` | `(sha, files, added, removed)` | empty | The short hash, with a copy button, and the size of the change. |
| `TrailCommit::body` | `impl Into<SharedString>` | none | The rest of the message. |
| `TrailCommit::commits` | `Vec<TrailCommit>` | empty | On a merge, the commits it brought in. |
| `TrailCommit::pending` | `bool` | `false` | Still being written. |
| `CommitPerson::new` / `agent` | `impl Into<SharedString>` | none | A person, or an agent with a small mark before its name. |
| `CommitPerson::color` | `Hsla` | theme | The agent mark's colour. |

### Events

| Event | Payload | Description |
| --- | --- | --- |
| `CommitTrailEvent::Open` | `Option<SharedString>` | A commit was opened, or the open one closed. |
| `CommitTrailEvent::Fold` | `(SharedString, bool)` | A merge was unfolded (`true`) or folded. |
| `CommitTrailEvent::Branch` | `SharedString` | A branch was picked from the title menu. |
| `CommitTrailEvent::More` | none | "Show older commits" was pressed; pass them to `append_commits`. |

Source: [`commit_trail.rs`](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/commit_trail.rs)

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Reaches the branch menu, then the trail, which is a single stop on the row at the cursor |
| `Up` / `Down` | Moves focus between commits, including those of an unfolded merge |
| `Down` on the branch menu | Steps into the trail, on the row at the cursor |
| `Home` / `End` | Jumps to the newest or the oldest row |
| `Enter` / `Space` | Opens the commit under the cursor, or toggles a merge's commits |
| `Escape` | Closes an open commit, or folds the current merge |
| `Tab` inside an open commit | Reaches the copy hash button |

## Accessibility

- The trail is a tree named after its branch, for example "Commits on main"
- Each row reads its message without the backticks, who wrote it and when;
  merges also say whether they are expanded
- A status line tells how many commits are listed
- The copy button is labelled with the hash it copies
- A merge's chevron says how many commits it shows or folds; it folds the
  merge as the row does and leaves focus on the row
- The branch switch is a regular menu, driven by the keyboard like any other

## Motion

- A pending commit's row shows "Committing" with a moving shimmer until it
  lands
- With reduced motion on, changes happen at once

## Responsive behavior

- Every row has a fixed height: rows around a commit that lands or a time
  that updates stay where they are
- Long messages are cut with an ellipsis; the time column keeps one width so
  the kind tags line up
- With no commits the header stays and "No commits yet" takes the place of
  the list
- Colours come from the theme, so light and dark themes work without extra
  setup

## Notes

- Use the commit hash as the id: opening, folding and landing all follow it
- Write short messages as commands, with file and branch names in
  backticks, such as "Fix rounding in `invoice.rs`"
- Give each commit a kind that matches its message; the kind tags bring the
  colour, the trail itself stays calm
- Use `CommitPerson::agent` for agents, and `with` when a person and an agent
  wrote a commit together
- Nest the commits a merge brought in under that merge rather than listing
  them on the main branch

## Related

- Checkpoint timeline: an agent's saved checkpoints in order
- Inline diff review: one change, word by word, to accept or reject
- File change review: what changed in each file of a change set
- Agent message stream: what agents say to each other while they work
