use gpui::{App, Entity, TestAppContext};

use super::*;

struct WidthsDelegate;

struct BounceDelegate;

impl TableDelegate for BounceDelegate {
    fn columns_count(&self, _: &App) -> usize {
        1
    }
    fn rows_count(&self, _: &App) -> usize {
        40
    }
    fn column(&self, _: usize, _: &App) -> Column {
        Column::new("value", "Value")
    }
    fn render_td(
        &mut self,
        row: usize,
        _: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div().child(row.to_string())
    }
}

struct BounceTable(Entity<TableState<BounceDelegate>>);

impl Render for BounceTable {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(240.))
            .h(px(200.))
            .child(DataTable::new(&self.0).scroll_bounce(true))
    }
}

#[gpui::test]
fn scroll_bounce_table_keeps_headers_fixed_and_accepts_new_wheel_input(cx: &mut TestAppContext) {
    cx.update(crate::init);
    let (view, cx) = cx.add_window_view(|window, cx| {
        BounceTable(cx.new(|cx| TableState::new(BounceDelegate, window, cx)))
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let state = view.read_with(cx, |view, _| view.0.clone());
    let header = state.read_with(cx, |state, _| state.col_groups[0].bounds);
    let wheel = |cx: &mut gpui::VisualTestContext, dy| {
        cx.simulate_event(gpui::ScrollEvent {
            position: gpui::point(px(100.), px(100.)),
            delta: gpui::ScrollDelta::Lines(gpui::point(0., dy)),
            ..Default::default()
        });
    };
    for (dy, phase) in [
        (-10000., gpui::TouchPhase::Started),
        (0., gpui::TouchPhase::Ended),
    ] {
        cx.simulate_event(gpui::ScrollEvent {
            position: gpui::point(px(100.), px(100.)),
            delta: gpui::ScrollDelta::Pixels(gpui::point(px(0.), px(dy))),
            touch_phase: phase,
            ..Default::default()
        });
    }
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let end = state.read_with(cx, |state, _| {
        state
            .vertical_scroll_handle
            .0
            .borrow()
            .base_handle
            .offset()
            .y
    });
    assert!(end < px(0.));
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        state.read_with(cx, |state, _| state.col_groups[0].bounds),
        header
    );
    wheel(cx, 2.);
    assert!(
        state.read_with(cx, |state, _| state
            .vertical_scroll_handle
            .0
            .borrow()
            .base_handle
            .offset()
            .y)
            > end
    );
}

impl TableDelegate for WidthsDelegate {
    fn columns_count(&self, _: &App) -> usize {
        6
    }

    fn rows_count(&self, _: &App) -> usize {
        0
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        match col_ix {
            0 => Column::new("narrow", "Narrow")
                .min_width(px(80.))
                .width(px(40.)),
            1 => Column::new("wide", "Wide")
                .max_width(px(120.))
                .width(px(300.)),
            // `width` alone below the default `min_width` of 20px.
            2 => Column::new("tiny", "Tiny").width(px(10.)),
            // The default resize protection does not limit initial width.
            3 => Column::new("wide_default", "Wide Default").width(px(2000.)),
            // Applications can explicitly allow wider resize ranges.
            4 => Column::new("wide_explicit", "Wide Explicit")
                .max_width(px(2400.))
                .width(px(2000.)),
            // `min_width` above `max_width` must not panic.
            _ => Column::new("inverted", "Inverted")
                .min_width(px(200.))
                .max_width(px(100.)),
        }
    }

    fn render_td(
        &mut self,
        _: usize,
        _: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        div()
    }
}

#[gpui::test]
fn column_resize_bounds_preserve_initial_widths(cx: &mut TestAppContext) {
    cx.skip_drawing();
    let window = cx.add_window(|window, cx| TableState::new(WidthsDelegate, window, cx));

    window
        .update(cx, |table, window, cx| {
            let widths = |table: &TableState<WidthsDelegate>| {
                table
                    .col_groups
                    .iter()
                    .map(|col_group| col_group.width)
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                widths(table),
                [px(40.), px(300.), px(10.), px(2000.), px(2000.), px(100.)]
            );

            for ix in 0..table.col_groups.len() {
                table.resize_cols(ix, px(10000.), window, cx);
            }
            assert_eq!(
                widths(table),
                [
                    px(1200.),
                    px(120.),
                    px(1200.),
                    px(1200.),
                    px(2400.),
                    px(100.)
                ]
            );

            for ix in 0..table.col_groups.len() {
                table.resize_cols(ix, px(-100.), window, cx);
            }
            assert_eq!(
                widths(table),
                [px(80.), px(20.), px(20.), px(20.), px(20.), px(100.)]
            );
        })
        .unwrap();
}
