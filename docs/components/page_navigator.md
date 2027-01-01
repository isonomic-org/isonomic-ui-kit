# Page navigator

`PageNavigator` moves through a long list one page at a time. It says which
rows are on screen, such as "21–40 of 312", and offers previous and next
arrows with the page numbers around the current one. The numbered strip keeps both
endpoints and folds longer gaps into "…". When the strip cannot fit on a
line by itself, the arrows remain. An optional menu changes the page size.

## When to use

- Under a table or a list that loads a page at a time: runs, logs,
  evaluation cases or invoices
- When readers need to see how much there is in total and jump to the
  first page, the last one or a nearby one
- With `sizes`, when some readers prefer more rows on screen at once

## When not to use

- A feed that people read from top to bottom: load more rows as they
  scroll
- Showing the path from the top level down to this page: use the
  breadcrumb
- Switching between two or three presentations of one thing: use tabs
  or a segmented tab bar
- Only a handful of rows: show all of them

## Usage

The navigator is built on every render from your own state: the current
page, counted from 1, and the number of rows. Store the page and the page
size in your view and update them from the callbacks. When the size
changes, go back to a page that still exists.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::page_navigator::PageNavigator;

struct InvoiceList {
    page: usize,
    per_page: usize,
    total: usize,
}

impl Render for InvoiceList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (to_page, to_size) = (cx.entity(), cx.entity());
        PageNavigator::new("invoice-pages", self.page, self.total)
            .per_page(self.per_page)
            .sizes([25, 50, 100])
            .on_page(move |page, _window, cx| {
                to_page.update(cx, |this, cx| {
                    this.page = page;
                    cx.notify();
                })
            })
            .on_per_page(move |size, _window, cx| {
                to_size.update(cx, |this, cx| {
                    let first_row = (this.page - 1) * this.per_page;
                    this.per_page = size;
                    this.page = first_row / size + 1;
                    cx.notify();
                })
            })
    }
}
```

## Examples

### More numbers around the current page

`siblings` sets how many neighbours appear on each side of the current
page in the middle of a list. The row has up to `2 × siblings + 5` slots,
including both endpoints and any folds. At either end, spare slots show
more nearby pages. With one sibling and ten pages, the first page shows
`1 2 3 4 5 … 10` and the last shows `1 … 6 7 8 9 10`.

```rust
use isonomic_ui::*;
use isonomic_ui_extra::page_navigator::PageNavigator;

fn wide_window(page: usize) -> impl IntoElement {
    PageNavigator::new("audit-pages", page, 4_800)
        .per_page(50)
        .siblings(2)
        .on_page(|next, _window, _cx| println!("load page {next}"))
}
```

### A list that fits on one page

With fewer rows than a page holds, both arrows are off and only page 1
shows. An empty list reads "No rows".

```rust
use isonomic_ui::*;
use isonomic_ui_extra::page_navigator::PageNavigator;

fn short_list() -> impl IntoElement {
    PageNavigator::new("refund-pages", 1, 9)
}
```

### Working out the pages yourself

The helpers behind the navigator are public, so a header or a status line
can agree with it.

```rust
use isonomic_ui_extra::page_navigator::{page_count, page_window, range_label};

fn summary(page: usize, per_page: usize, total: usize) -> String {
    let pages = page_count(total, per_page);
    let shown = page_window(page, pages, 1).len();
    let range = range_label(page, per_page, total);
    format!("{range}, {pages} pages, {shown} slots in the pager")
}
```

## API reference

### PageNavigator

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `new` | `(id, page: usize, total: usize)` | none | A navigator on this page, from 1, of a list with this many rows. The page is kept between 1 and the last page. |
| `per_page` | `usize` | `20` | Rows on a page, at least one. |
| `sizes` | `impl IntoIterator<Item = usize>` | none | Shows a "per page" menu with these sizes; zero is ignored. |
| `siblings` | `usize` | `1` | How many neighbours of the current page are numbered to its left and right. |
| `on_page` | `Fn(usize, &mut Window, &mut App)` | none | Runs with the page picked from an arrow or a number. |
| `on_per_page` | `Fn(usize, &mut Window, &mut App)` | none | Runs with the size picked from the menu. |
| `Styled` methods | `StyleRefinement` | none | Size and place the row like any other element. |

### Helpers

| Method | Type | Default | Description |
| --- | --- | --- | --- |
| `page_count` | `fn(total, per_page) -> usize` | none | How many pages hold the rows, never fewer than one. |
| `page_window` | `fn(current, pages, siblings) -> Vec<Option<usize>>` | none | The slots to draw, with `None` where a gap folds into "…". |
| `range_label` | `fn(page, per_page, total) -> String` | none | "21–40 of 312", or "No rows". |

[`PageNavigator`]: https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/extra/src/page_navigator.rs

## Keyboard interactions

| Key | Action |
| --- | --- |
| `Tab` | Moves through the size menu, the arrows and the page numbers |
| `Enter` / `Space` | Goes to the focused page, or opens the size menu |

## Accessibility

- The row is a navigation region named with the current page and the
  number of pages, such as "Pages, on page 3 of 16"
- The arrows are buttons named "Previous page" and "Next page"; every
  number is a button named "Page" and its number, and the current one adds
  "current"
- A fold reads as "More pages" instead of an ellipsis
- The size menu is named with the current size, and the chosen size is
  checked in the list

## Motion

- Only the buttons' hover and press colours change; nothing moves

## Responsive behavior

- The range and the pager sit at the two ends of the row, and wrap onto two
  lines when there is not enough room for both
- The arrows stay available when the full number strip cannot fit on a line
  of its own. The numbers return as soon as there is room for them.
- Colors come from the active theme, so light and dark themes work without
  extra setup

## Performance

- The navigator never draws more than `2 × siblings + 5` page numbers, so
  ten thousand pages cost the same as ten

## Related

- [Data table](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/table):
  the kit's table, to page through with a navigator underneath
- [Breadcrumb](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/breadcrumb.rs):
  the path to the current page and the way back up
- [Select](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/select.rs):
  a single choice from a list of options
- [Tabs](https://github.com/isonomic-org/isonomic-ui-kit/blob/main/crates/component/src/tab):
  a few views of the same content, including a segmented style
