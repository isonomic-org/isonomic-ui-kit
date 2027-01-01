# Folder tree

Folders and files nested inside each other. Folders open and close with a chevron,
thin guide lines show how deep each row sits, one row is picked at a time,
and the arrow keys walk the whole tree.

## When to use

- Folders and files: the files an agent works on, a project's sources, a
  shared drive, what a run produced.
- Any hierarchy you browse to pick one item, such as clients and their
  documents, an outline of chapters or nested categories.
- A side panel beside a viewer, where the picked or opened file decides
  what the viewer shows.

## When not to use

- Which agent started which, with a status and a cost on each: use the
  agent run tree.
- Rows with several columns, sorting or more than one row selected: use
  the data table.
- Showing where a page sits in a hierarchy, in a header: use the
  breadcrumb.
- Choosing from a list with no nesting: use a select, a dropdown menu or
  the command palette.

## Usage

Describe the hierarchy with [`TreeNode::folder`] and [`TreeNode::file`],
then create a [`FolderTree`] entity with a label that names the tree for
screen readers. The tree holds which folders are open and which row is
picked; it emits a [`TreeEvent`] when a row is picked or a file is opened.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::folder_tree::{FolderTree, TreeEvent, TreeNode};

fn project() -> Vec<TreeNode> {
    vec![
        TreeNode::folder(
            "src",
            "src",
            vec![
                TreeNode::file("src/main", "main.rs"),
                TreeNode::file("src/config", "config.rs"),
            ],
        ),
        TreeNode::file("readme", "README.txt"),
    ]
}

struct Explorer {
    tree: Entity<FolderTree>,
    showing: Option<SharedString>,
    _events: Subscription,
}

impl Explorer {
    fn new(cx: &mut Context<Self>) -> Self {
        let tree = cx.new(|cx| FolderTree::new("Project files", project(), cx).opened(["src"]));
        let events = cx.subscribe(&tree, |this, _tree, event: &TreeEvent, cx| {
            if let TreeEvent::Open(id) = event {
                this.showing = Some(id.clone());
                cx.notify();
            }
        });
        Self {
            tree,
            showing: None,
            _events: events,
        }
    }
}

impl Render for Explorer {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let shown = self.showing.clone().unwrap_or_else(|| "Pick a file".into());
        div()
            .flex()
            .gap_4()
            .child(div().w(px(260.)).child(self.tree.clone()))
            .child(div().flex_1().child(shown))
    }
}
```

## Examples

### Folders open from the start

`opened` takes the ids of the folders to show open when the tree first
appears. Read `picked` on the entity to know which row is picked now.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::folder_tree::{FolderTree, TreeNode};

fn opened_tree(nodes: Vec<TreeNode>, cx: &mut App) -> Entity<FolderTree> {
    cx.new(|cx| FolderTree::new("Runs", nodes, cx).opened(["today", "today/morning"]))
}

fn picked_now(tree: &Entity<FolderTree>, cx: &App) -> Option<SharedString> {
    tree.read(cx).picked().cloned()
}
```

### A count beside each folder

`count` writes a number at the end of a row, such as how many items a
folder holds or how many are unread.

```rust
use isonomic_ui_extra::folder_tree::TreeNode;

struct Project {
    id: &'static str,
    name: &'static str,
    chats: Vec<(&'static str, &'static str)>,
}

fn project_nodes(projects: &[Project]) -> Vec<TreeNode> {
    projects
        .iter()
        .map(|project| {
            let chats: Vec<TreeNode> = project
                .chats
                .iter()
                .map(|(id, title)| TreeNode::file(*id, *title))
                .collect();
            let total = chats.len();
            TreeNode::folder(project.id, project.name, chats).count(total)
        })
        .collect()
}
```

## API reference

### FolderTree

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `FolderTree::new` | `(label, Vec<TreeNode>, &mut Context<FolderTree>)` | required | The tree's accessible name and its top-level nodes. Every folder starts closed. |
| `opened` | `IntoIterator<Item = impl Into<SharedString>>` | none | Folders to open at the start. |
| `picked` | `-> Option<&SharedString>` | `None` | The id of the picked row. |
| `TreeEvent::Pick` | `SharedString` | | A different row was picked by a click, Enter or Space. |
| `TreeEvent::Open` | `SharedString` | | A file was opened with Enter or a double click. |
| `TreeNode::file` | `(id, label)` | | A row without children. No two nodes may share an id. |
| `TreeNode::folder` | `(id, label, Vec<TreeNode>)` | | A row holding others. A folder with no children behaves as a file. |
| `TreeNode::count` | `usize` | none | A number shown at the end of the row. |
| `visible_rows` | `fn(&[TreeNode], &HashSet<SharedString>) -> Vec<TreeRow>` | | The rows showing for a set of open folders, with depth and parent. |

A single click on a folder picks it and opens or closes it. Clicking the
chevron opens or closes the folder without changing the selection.

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Down` or `Up` | Focuses the next or the previous row that is showing. |
| `Home` or `End` | Focuses the first or the last row that is showing. |
| `Right` | Opens a closed folder; on an open one, steps to its first child. |
| `Left` | Closes an open folder; otherwise steps to the parent. |
| `Enter` | Picks the focused row and opens the file or toggles the folder. |
| `Space` | Picks the focused row without opening it. |

In right-to-left layouts, Left enters a folder and Right leaves it.

## Accessibility

- The tree has the tree role and is named by the label you pass; every row
  is a tree item with its depth level.
- Folders announce whether they are open or closed, and report it as
  expanded state.
- The picked row is marked as selected. The active row has a keyboard focus
  ring and can move independently of the selection.
- The whole tree is one focus stop; the arrow keys move inside it.

## Motion

- Rows fade their hover tint in and out. Folders open and close at once,
  and the chevron switches between the inline direction and down.

## Responsive behavior

- One line per row, 26 px tall: long names end in an ellipsis, and the
  count stays at the end.
- Each level indents by 16 px, with a guide line in every step of the
  indent.
- Colours come from the active theme, so light and dark themes need no
  extra setup.

## Performance

- Only the rows of open folders are built on each render; a closed
  folder's contents cost nothing until it opens.

## Related

- [Agent run tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/agent_run_tree.rs):
  an orchestrator and the sub-agents it started, as a live tree.
- [Data table](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/table/data_table.rs):
  rows with columns, sorting and editing.
- [Breadcrumb](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/breadcrumb.rs):
  the path to the current page, with links back.
- [Command palette](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/command_palette.rs):
  search and run anything from one field.
- [Source of the tree](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/folder_tree.rs).

[`FolderTree`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/folder_tree.rs
[`TreeNode::folder`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/folder_tree.rs
[`TreeNode::file`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/folder_tree.rs
[`TreeEvent`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/folder_tree.rs
