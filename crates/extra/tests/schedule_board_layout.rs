// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The run schedule board keeps its waiting sessions in a column at the
//! left, heads every day with a pill and a usage bar, and marks the current
//! time, in a headless window.

use isonomic_ui::{
    Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _, TestAppContext,
    Window, div, px,
};
use isonomic_ui_extra::run_schedule_board::{RunScheduleBoard, ScheduledSession};

struct Board;

impl Render for Board {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().w(px(900.)).p_4().child(
            RunScheduleBoard::new(
                "week",
                ["Mon", "Tue", "Wed"].map(SharedString::from).to_vec(),
                (9, 15),
                4,
            )
            .sessions(vec![
                ScheduledSession::new("a", "Reconcile", 2).at(0, 9),
                ScheduledSession::new("b", "Payroll", 1),
            ])
            .now(0, 10.5),
        )
    }
}

#[isonomic_ui::test]
fn waiting_sessions_sit_left_of_the_week(cx: &mut TestAppContext) {
    cx.update(isonomic_ui::init);
    let (_, view) = cx.add_window_view(|_, _| Board);
    view.update(|window, cx| window.draw(cx).clear(cx));
    let mut bounds = |name: &'static str| view.debug_bounds(name).expect(name);

    let waiting = bounds("schedule-waiting");
    let monday = bounds("schedule-day-0");
    let column = bounds("schedule-column-0");
    assert_eq!(waiting.size.width, px(220.));
    assert!(waiting.right() < monday.left(), "{waiting:?} {monday:?}");
    assert!(bounds("schedule-head").bottom() <= waiting.top());

    // The waiting tile sits in the column, the placed one in Monday.
    let pending = bounds("schedule-tile-b");
    let placed = bounds("schedule-tile-a");
    assert!(waiting.left() < pending.left() && pending.right() < waiting.right());
    assert!(column.left() < placed.left() && placed.right() < column.right());
    assert_eq!(placed.size.height, px(26. * 2. - 4.));

    // Day pill, then 6px, then the hours.
    assert_eq!(monday.size.height, px(44.));
    assert_eq!(column.top() - monday.bottom(), px(6.));
    assert_eq!(column.size.height, px(26. * 6. + 1.));
    assert_eq!(bounds("schedule-usage-0").size.height, px(4.));

    // Half past ten is a hour and a half down.
    let now = bounds("schedule-now");
    let middle = now.top() + now.size.height / 2.;
    assert!(
        (middle - (column.top() + px(0.5) + px(26. * 1.5))).abs() < px(1.),
        "{now:?}"
    );
}
