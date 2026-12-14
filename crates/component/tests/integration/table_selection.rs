// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Table selection driven from the keyboard and from code: the ends of the
//! table with and without `loop_selection`, paging, clearing, empty tables
//! and indexes that are out of range.

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use std::{cell::RefCell, rc::Rc};

use gpui::{
    App, AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, TestAppContext, VisualTestContext, Window, div, px,
};
use isonomic_ui_component::table::{
    Column, DataTable, TableDelegate, TableEvent, TableSelection, TableState,
};

const COL_WIDTH: f32 = 100.;

struct Grid {
    rows: usize,
    cols: usize,
}

impl TableDelegate for Grid {
    fn columns_count(&self, _: &App) -> usize {
        self.cols
    }

    fn rows_count(&self, _: &App) -> usize {
        self.rows
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        Column::new(format!("column-{col_ix}"), format!("Column {col_ix}")).width(COL_WIDTH)
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div().child(format!("{row_ix}:{col_ix}"))
    }
}

struct Harness {
    table: Entity<TableState<Grid>>,
    _subscription: Subscription,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(400.))
            .h(px(240.))
            .child(DataTable::new(&self.table))
    }
}

type Events = Rc<RefCell<Vec<String>>>;

fn label(event: &TableEvent) -> Option<String> {
    Some(match event {
        TableEvent::SelectRow(row_ix) => format!("row {row_ix}"),
        TableEvent::SelectColumn(col_ix) => format!("col {col_ix}"),
        TableEvent::SelectCell(row_ix, col_ix) => format!("cell {row_ix},{col_ix}"),
        TableEvent::ClearSelection => "clear".to_string(),
        _ => return None,
    })
}

/// Opens a focused, drawn table of `rows` by `cols` and records the
/// selection events it emits.
fn open(
    cx: &mut TestAppContext,
    rows: usize,
    cols: usize,
    configure: impl FnOnce(TableState<Grid>) -> TableState<Grid> + 'static,
) -> (Entity<TableState<Grid>>, Events, &mut VisualTestContext) {
    cx.update(isonomic_ui_component::init);
    let events = Events::default();
    let recorded = events.clone();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let table = cx.new(|cx| configure(TableState::new(Grid { rows, cols }, window, cx)));
        let subscription = cx.subscribe(&table, move |_, _, event: &TableEvent, _| {
            recorded.borrow_mut().extend(label(event));
        });
        Harness {
            table,
            _subscription: subscription,
        }
    });
    let table = view.read_with(cx, |view, _| view.table.clone());
    cx.update(|window, cx| {
        let handle = table.focus_handle(cx);
        window.focus(&handle, cx);
    });
    draw(cx);
    (table, events, cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn selection(table: &Entity<TableState<Grid>>, cx: &mut VisualTestContext) -> TableSelection {
    table.read_with(cx, |table, _| table.selection())
}

/// Presses `key` and returns the selection it leaves.
fn press(
    key: &str,
    table: &Entity<TableState<Grid>>,
    cx: &mut VisualTestContext,
) -> TableSelection {
    cx.simulate_keystrokes(key);
    draw(cx);
    selection(table, cx)
}

fn take(events: &Events) -> Vec<String> {
    std::mem::take(&mut *events.borrow_mut())
}

#[gpui::test]
fn row_keys_wrap_at_both_ends_by_default(cx: &mut TestAppContext) {
    let (table, events, cx) = open(cx, 3, 2, |table| table);
    assert!(table.read_with(cx, |table, _| table.loop_selection));

    assert_eq!(press("down", &table, cx), TableSelection::Row(0));
    assert_eq!(press("down", &table, cx), TableSelection::Row(1));
    assert_eq!(press("down", &table, cx), TableSelection::Row(2));
    assert_eq!(press("down", &table, cx), TableSelection::Row(0));
    assert_eq!(press("up", &table, cx), TableSelection::Row(2));
    assert_eq!(press("up", &table, cx), TableSelection::Row(1));
    assert_eq!(
        take(&events),
        ["row 0", "row 1", "row 2", "row 0", "row 2", "row 1"]
    );
}

#[gpui::test]
fn row_keys_stop_at_both_ends_without_looping(cx: &mut TestAppContext) {
    let (table, _, cx) = open(cx, 3, 2, |table| table.loop_selection(false));

    assert_eq!(press("up", &table, cx), TableSelection::Row(0));
    assert_eq!(press("up", &table, cx), TableSelection::Row(0));
    for expected in [1, 2, 2, 2] {
        assert_eq!(press("down", &table, cx), TableSelection::Row(expected));
    }
    assert_eq!(press("up", &table, cx), TableSelection::Row(1));
}

#[gpui::test]
fn a_single_row_stays_selected_whichever_way_the_keys_go(cx: &mut TestAppContext) {
    for loop_selection in [true, false] {
        let (table, _, cx) = open(cx, 1, 1, move |table| table.loop_selection(loop_selection));
        for key in [
            "down", "down", "up", "up", "pagedown", "pageup", "end", "home",
        ] {
            assert_eq!(
                press(key, &table, cx),
                TableSelection::Row(0),
                "`{key}` (loop_selection: {loop_selection})"
            );
        }
    }
}

#[gpui::test]
fn column_keys_wrap_or_stop_at_both_ends(cx: &mut TestAppContext) {
    let (table, events, cx) = open(cx, 3, 3, |table| table);
    table.update(cx, |table, cx| table.set_selected_col(1, cx));
    take(&events);
    assert_eq!(press("right", &table, cx), TableSelection::Column(2));
    assert_eq!(press("right", &table, cx), TableSelection::Column(0));
    assert_eq!(press("left", &table, cx), TableSelection::Column(2));
    assert_eq!(take(&events), ["col 2", "col 0", "col 2"]);

    let (table, _, cx) = open(cx, 3, 3, |table| table.loop_selection(false));
    table.update(cx, |table, cx| table.set_selected_col(1, cx));
    for expected in [2, 2] {
        assert_eq!(press("right", &table, cx), TableSelection::Column(expected));
    }
    for expected in [1, 0, 0] {
        assert_eq!(press("left", &table, cx), TableSelection::Column(expected));
    }
}

#[gpui::test]
fn cell_keys_wrap_at_every_edge_by_default(cx: &mut TestAppContext) {
    let (table, events, cx) = open(cx, 3, 4, |table| table.cell_selectable(true));
    table.update(cx, |table, cx| table.set_selected_cell(0, 0, cx));
    take(&events);

    assert_eq!(press("left", &table, cx), TableSelection::Cell(0, 3));
    assert_eq!(press("up", &table, cx), TableSelection::Cell(2, 3));
    assert_eq!(press("right", &table, cx), TableSelection::Cell(2, 0));
    assert_eq!(press("down", &table, cx), TableSelection::Cell(0, 0));
    assert_eq!(press("right", &table, cx), TableSelection::Cell(0, 1));
    assert_eq!(press("down", &table, cx), TableSelection::Cell(1, 1));
    assert_eq!(
        take(&events),
        [
            "cell 0,3", "cell 2,3", "cell 2,0", "cell 0,0", "cell 0,1", "cell 1,1"
        ]
    );
    // A selected cell is neither a selected row nor a selected column.
    table.read_with(cx, |table, _| {
        assert_eq!(table.selected_row(), None);
        assert_eq!(table.selected_col(), None);
        assert_eq!(table.selected_cell(), Some((1, 1)));
    });
}

#[gpui::test]
fn cell_keys_stop_at_every_edge_without_looping(cx: &mut TestAppContext) {
    let (table, _, cx) = open(cx, 3, 4, |table| {
        table.cell_selectable(true).loop_selection(false)
    });
    table.update(cx, |table, cx| table.set_selected_cell(0, 0, cx));
    assert_eq!(press("left", &table, cx), TableSelection::Cell(0, 0));
    assert_eq!(press("up", &table, cx), TableSelection::Cell(0, 0));

    table.update(cx, |table, cx| table.set_selected_cell(2, 3, cx));
    assert_eq!(press("right", &table, cx), TableSelection::Cell(2, 3));
    assert_eq!(press("down", &table, cx), TableSelection::Cell(2, 3));
    assert_eq!(press("left", &table, cx), TableSelection::Cell(2, 2));
    assert_eq!(press("up", &table, cx), TableSelection::Cell(1, 2));
}

#[gpui::test]
fn home_and_end_move_a_selected_cell_along_its_row(cx: &mut TestAppContext) {
    let (table, _, cx) = open(cx, 3, 4, |table| table.cell_selectable(true));
    table.update(cx, |table, cx| table.set_selected_cell(1, 2, cx));
    assert_eq!(press("end", &table, cx), TableSelection::Cell(1, 3));
    assert_eq!(press("end", &table, cx), TableSelection::Cell(1, 3));
    assert_eq!(press("home", &table, cx), TableSelection::Cell(1, 0));
    assert_eq!(press("home", &table, cx), TableSelection::Cell(1, 0));
}

#[gpui::test]
fn page_keys_clamp_to_the_first_and_last_row(cx: &mut TestAppContext) {
    // Paging never wraps, whatever `loop_selection` says.
    let (table, _, cx) = open(cx, 200, 2, |table| table.loop_selection(true));

    let TableSelection::Row(page) = press("pagedown", &table, cx) else {
        panic!("page down selects a row");
    };
    assert!((1..30).contains(&page), "a page is {page} rows");
    assert_eq!(press("pagedown", &table, cx), TableSelection::Row(2 * page));
    assert_eq!(press("pageup", &table, cx), TableSelection::Row(page));
    assert_eq!(press("pageup", &table, cx), TableSelection::Row(0));
    assert_eq!(press("pageup", &table, cx), TableSelection::Row(0));

    table.update(cx, |table, cx| table.set_selected_row(198, cx));
    assert_eq!(press("pagedown", &table, cx), TableSelection::Row(199));
    assert_eq!(press("pagedown", &table, cx), TableSelection::Row(199));
    assert_eq!(press("pageup", &table, cx), TableSelection::Row(199 - page));
    // The selected row is drawn after each jump.
    let rows = table.read_with(cx, |table, _| table.visible_range().rows().clone());
    assert!(rows.contains(&(199 - page)), "{rows:?}");
}

#[gpui::test]
fn page_keys_keep_a_selected_cell_in_its_column(cx: &mut TestAppContext) {
    let (table, _, cx) = open(cx, 200, 3, |table| table.cell_selectable(true));
    table.update(cx, |table, cx| table.set_selected_cell(0, 2, cx));

    let TableSelection::Cell(page, 2) = press("pagedown", &table, cx) else {
        panic!("page down keeps the cell's column");
    };
    assert!((1..30).contains(&page), "a page is {page} rows");
    assert_eq!(press("pageup", &table, cx), TableSelection::Cell(0, 2));
    assert_eq!(press("pageup", &table, cx), TableSelection::Cell(0, 2));
    table.update(cx, |table, cx| table.set_selected_cell(199, 2, cx));
    assert_eq!(press("pagedown", &table, cx), TableSelection::Cell(199, 2));
}

#[gpui::test]
fn escape_clears_any_selection_once(cx: &mut TestAppContext) {
    let (table, events, cx) = open(cx, 3, 3, |table| table.cell_selectable(true));
    for value in [
        TableSelection::Row(2),
        TableSelection::Column(1),
        TableSelection::Cell(1, 2),
    ] {
        table.update(cx, |table, cx| table.set_selection(value, cx));
        take(&events);
        assert_eq!(press("escape", &table, cx), TableSelection::None);
        assert_eq!(take(&events), ["clear"], "clearing {value:?}");
        // With nothing selected the key is not the table's to handle.
        assert_eq!(press("escape", &table, cx), TableSelection::None);
        assert_eq!(take(&events), Vec::<String>::new());
    }
}

#[gpui::test]
fn keys_start_over_from_the_first_row_after_a_clear(cx: &mut TestAppContext) {
    let (table, _, cx) = open(cx, 5, 3, |table| table.cell_selectable(true));
    table.update(cx, |table, cx| {
        table.set_selected_cell(3, 2, cx);
        table.clear_selection(cx);
        // Clearing twice is harmless.
        table.clear_selection(cx);
        assert_eq!(table.selected_row(), None);
        assert_eq!(table.selected_col(), None);
        assert_eq!(table.selected_cell(), None);
    });
    // Nothing of the cleared cell (3, 2) is left behind.
    assert_eq!(press("down", &table, cx), TableSelection::Row(0));
    table.update(cx, |table, cx| table.clear_selection(cx));
    assert_eq!(press("right", &table, cx), TableSelection::Column(1));
}

#[gpui::test]
fn keys_select_nothing_in_a_table_without_rows(cx: &mut TestAppContext) {
    for cell_selectable in [false, true] {
        let (table, events, cx) = open(cx, 0, 2, move |table| {
            table.cell_selectable(cell_selectable)
        });
        for key in ["down", "up", "home", "end", "pagedown", "escape"] {
            assert_eq!(
                press(key, &table, cx),
                TableSelection::None,
                "`{key}` (cell_selectable: {cell_selectable})"
            );
        }
        assert_eq!(take(&events), Vec::<String>::new());
    }
}

#[gpui::test]
fn a_table_without_columns_draws_and_selects_rows(cx: &mut TestAppContext) {
    let (table, _, cx) = open(cx, 3, 0, |table| table);
    assert_eq!(press("down", &table, cx), TableSelection::Row(0));
    assert_eq!(press("end", &table, cx), TableSelection::Row(2));

    let (table, _, cx) = open(cx, 0, 0, |table| table);
    for key in ["down", "up", "home", "end", "pagedown"] {
        assert_eq!(press(key, &table, cx), TableSelection::None, "`{key}`");
    }
    table.update(cx, |table, cx| {
        table.scroll_to_row(0, cx);
        table.scroll_to_col(0, cx);
    });
    draw(cx);
}

#[gpui::test]
fn out_of_range_selections_draw_without_panicking(cx: &mut TestAppContext) {
    let (table, _, cx) = open(cx, 3, 2, |table| table.cell_selectable(true));
    for value in [
        TableSelection::Row(3),
        TableSelection::Row(usize::MAX),
        TableSelection::Column(2),
        TableSelection::Column(usize::MAX),
        TableSelection::Cell(3, 2),
        TableSelection::Cell(usize::MAX, usize::MAX),
        TableSelection::Cell(0, usize::MAX),
        TableSelection::Cell(usize::MAX, 0),
    ] {
        table.update(cx, |table, cx| table.set_selection(value, cx));
        draw(cx);
        assert_eq!(selection(&table, cx), value);
    }
    // Looping keys bring an out-of-range selection back into the table.
    table.update(cx, |table, cx| table.set_selected_row(usize::MAX, cx));
    assert_eq!(press("down", &table, cx), TableSelection::Row(0));
    table.update(cx, |table, cx| table.set_selected_col(usize::MAX, cx));
    assert_eq!(press("right", &table, cx), TableSelection::Column(0));
}

#[gpui::test]
fn scrolling_to_rows_and_columns_that_do_not_exist_is_harmless(cx: &mut TestAppContext) {
    let (table, events, cx) = open(cx, 200, 10, |table| table);
    let offset_x = |cx: &mut VisualTestContext| {
        table.read_with(cx, |table, _| table.horizontal_scroll_handle.offset().x)
    };
    let rows = |cx: &mut VisualTestContext| {
        table.read_with(cx, |table, _| table.visible_range().rows().clone())
    };

    table.update(cx, |table, cx| table.scroll_to_row(150, cx));
    draw(cx);
    assert!(rows(cx).contains(&150), "{:?}", rows(cx));
    for row_ix in [200, usize::MAX] {
        table.update(cx, |table, cx| table.scroll_to_row(row_ix, cx));
        draw(cx);
        let rows = rows(cx);
        assert!(rows.end <= 200 && rows.contains(&199), "{rows:?}");
    }
    table.update(cx, |table, cx| table.scroll_to_row(0, cx));
    draw(cx);
    assert_eq!(rows(cx).start, 0);

    // The last column ends at the right edge of the 400px viewport.
    table.update(cx, |table, cx| table.scroll_to_col(9, cx));
    draw(cx);
    let at_last = offset_x(cx);
    assert!(at_last < px(-500.), "{at_last:?}");
    for col_ix in [10, usize::MAX] {
        table.update(cx, |table, cx| table.scroll_to_col(col_ix, cx));
        draw(cx);
        assert_eq!(offset_x(cx), at_last, "column {col_ix}");
    }
    // A column that is already in view keeps the offset.
    table.update(cx, |table, cx| table.scroll_to_col(8, cx));
    draw(cx);
    assert_eq!(offset_x(cx), at_last);
    table.update(cx, |table, cx| table.scroll_to_col(0, cx));
    draw(cx);
    assert_eq!(offset_x(cx), px(0.));

    // Scrolling selects nothing.
    assert_eq!(selection(&table, cx), TableSelection::None);
    assert_eq!(take(&events), Vec::<String>::new());
}

#[gpui::test]
fn selecting_a_column_or_cell_scrolls_it_into_view(cx: &mut TestAppContext) {
    let (table, _, cx) = open(cx, 200, 10, |table| table.cell_selectable(true));
    let visible = |cx: &mut VisualTestContext| {
        table.read_with(cx, |table, _| {
            (
                table.visible_range().rows().clone(),
                table.visible_range().cols().clone(),
            )
        })
    };

    table.update(cx, |table, cx| table.set_selected_cell(120, 9, cx));
    draw(cx);
    let (rows, cols) = visible(cx);
    assert!(rows.contains(&120), "{rows:?}");
    assert!(cols.contains(&9), "{cols:?}");

    table.update(cx, |table, cx| table.set_selected_col(0, cx));
    draw(cx);
    let (rows, cols) = visible(cx);
    // Selecting a column leaves the rows where they were.
    assert!(rows.contains(&120), "{rows:?}");
    assert!(cols.contains(&0), "{cols:?}");

    table.update(cx, |table, cx| table.set_selected_row(0, cx));
    draw(cx);
    let (rows, cols) = visible(cx);
    assert!(rows.contains(&0), "{rows:?}");
    assert!(cols.contains(&0), "{cols:?}");
}

#[gpui::test]
fn end_selects_the_last_of_a_billion_rows(cx: &mut TestAppContext) {
    const ROWS: usize = 1_000_000_000;
    let (table, _, cx) = open(cx, ROWS, 2, |table| table);
    assert_eq!(press("end", &table, cx), TableSelection::Row(ROWS - 1));
    assert_eq!(press("pagedown", &table, cx), TableSelection::Row(ROWS - 1));
    assert_eq!(press("down", &table, cx), TableSelection::Row(0));
    assert_eq!(press("up", &table, cx), TableSelection::Row(ROWS - 1));
}

#[gpui::test]
fn a_row_box_in_the_select_column_selects_its_row(cx: &mut TestAppContext) {
    let (table, _events, cx) = open(cx, 3, 2, |t| t.cell_selectable(true));
    let head = cx.debug_bounds("table-select-head").expect("the head cell");
    let row = cx.debug_bounds("table-select-1").expect("row 1's cell");
    assert_eq!(head.size.width, px(40.), "{head:?}");
    assert_eq!(row.size.width, px(40.), "{row:?}");
    // Medium rows are 40px tall, their 1px rule included, under a 36px
    // header.
    assert_eq!(head.size.height, px(36.), "{head:?}");
    assert_eq!(row.size.height, px(39.), "{row:?}");
    cx.simulate_click(row.center(), gpui::Modifiers::default());
    draw(cx);
    assert_eq!(table.read_with(cx, |t, _| t.selected_row()), Some(1));
}
