# Path breadcrumb

A trail that shows where the current place sits and lets people step back
up to any level above it. Places are joined by small chevrons with the
current one last; a long middle folds into a "…" menu, and a copy button
puts the whole path on the clipboard.

## Overview

`PathBreadcrumb` takes the places from the top down. The first place and
the last few always show; the ones between fold into a "…" button whose
menu lists them in order. Every place except the current one is a link
that reports its index, and long names are cut short with an ellipsis.

## When to use

- Telling people how deep they are: a workspace, then a project, a
  folder and the file.
- Climbing several levels in one press, such as from a document back to
  the team folder that holds it.
- Deep trails, where the middle should fold away rather than wrap.

## When not to use

- Paging through a long list: the kit's pagination does that.
- Views that sit side by side at one level: tabs or a segmented control
  fit better.
- The steps of a flow people go through in order: use a stepper.

## Usage

Pass the names from the top level down to the current place.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::path_breadcrumb::PathBreadcrumb;

fn invoice_header(customer: SharedString, invoice: SharedString) -> impl IntoElement {
    PathBreadcrumb::new(
        "invoice-path",
        vec!["Billing".into(), "Customers".into(), customer, invoice],
    )
}
```

## Examples

### Moving with your own navigation

`on_go` receives the index of the place that was pressed, whether it was
on the trail or in the folded menu. Keep the path in your view and cut it
back to that level.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::path_breadcrumb::PathBreadcrumb;

struct FolderView {
    path: Vec<SharedString>,
}

impl Render for FolderView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        PathBreadcrumb::new("folder-path", self.path.clone()).on_go(move |level, _window, cx| {
            view.update(cx, |this, cx| {
                this.path.truncate(level + 1);
                cx.notify();
            })
        })
    }
}
```

## More examples

### Folding and copying

`keep_last` sets how many places stay at the end before the middle folds.
`separator` sets the text placed between names when the path is copied.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::path_breadcrumb::PathBreadcrumb;

fn deep_file() -> impl IntoElement {
    let places = [
        "Drive",
        "Design",
        "2026",
        "Spring launch",
        "Posters",
        "A2 final.pdf",
    ];
    PathBreadcrumb::new(
        "deep-file",
        places.into_iter().map(SharedString::from).collect(),
    )
    .keep_last(3)
    .separator(">")
}
```

## API reference

### PathBreadcrumb

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `PathBreadcrumb::new` | `impl Into<ElementId>`, `Vec<SharedString>` | none | An id and the places from the top down; the last is the current one. |
| `keep_last` | `usize` | `2` | How many places stay at the end before the middle folds; at least one. |
| `separator` | `impl Into<SharedString>` | `"/"` | Joins the names in the copied text and the spoken path. |
| `on_go` | `Fn(usize, &mut Window, &mut App)` | none | Runs with the index of the place pressed. |
| `Styled` methods | | | Refine the row. |

## More API reference

### Which places fold

`trail_layout(count, keep_last)` returns the slots the trail draws: the
index of each place shown, with `None` where the "…" goes. Nothing folds
while the trail has at most `keep_last + 2` places.

```rust
use isonomic_ui_extra::path_breadcrumb::trail_layout;

fn folds(count: usize) -> bool {
    trail_layout(count, 2).contains(&None)
}
```

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves to the "…" button and the copy button |
| `Enter` / `Space` | Opens the menu on the first folded place, or copies the path |
| `Up` / `Down` | Moves through the folded places in the open menu |
| `Enter` | Goes to the folded place that is highlighted |
| `Escape` | Closes the menu and returns focus to the button |

## Accessibility

- The trail is a navigation region named after the whole path, such as
  "Path: Billing / Customers / Acme / INV-204".
- Each place is a link; the current one is read with ", current" after
  its name.
- The "…" button says how many places it holds, such as "3 more places",
  and the copy button is named "Copy the path".

## Motion

- A place's tint fades in on hover and out again when the pointer leaves.
- The folded menu opens as the kit's dropdown menu does.

## Responsive behavior

- The trail stays on one line; each name is cut at 180 pixels with an
  ellipsis.
- Fold earlier with a smaller `keep_last` where space is tight.
- Colors come from the active theme, light or dark.

## Related

- [Path breadcrumb source](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/path_breadcrumb.rs)
- [Breadcrumb](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/breadcrumb.rs):
  the kit's plain breadcrumb with items of your own.
- [Pagination](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/pagination.rs):
  moving through pages of one list.
