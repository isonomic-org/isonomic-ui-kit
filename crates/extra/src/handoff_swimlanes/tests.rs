use super::*;

#[test]
fn diagram_scrolls_before_task_labels_collapse() {
    let markers = [true, false, false, false, false, false, true, false, true];
    let room = diagram_room(&markers, 296. - MARKS_W - 2. * PAD);
    let (lefts, w) = fitted_columns(&markers, room);
    assert_eq!(w, BOX_MIN);
    assert_eq!(lefts[8] + MARK_COL, room);
    assert_eq!(diagram_room(&markers, 1200.), 1200.);
    assert_eq!(diagram_room(&[], 0.), 0.);
}

fn run() -> (Vec<SwimLane>, Vec<SwimTask>) {
    (
        vec![
            SwimLane::new("you", "You").kind(LaneKind::Person),
            SwimLane::new("lead", "Lead"),
            SwimLane::new("coder", "Coder"),
            SwimLane::new("docs", "Docs"),
        ],
        vec![
            SwimTask::new("start", "you", "Start").kind(TaskKind::Start),
            SwimTask::new("plan", "lead", "Plan").status(TaskStatus::Done),
            SwimTask::new("fix", "coder", "Fix").status(TaskStatus::Active),
            SwimTask::new("notes", "docs", "Notes").after(["plan"]),
            SwimTask::new("ghost", "nobody", "Lost"),
            SwimTask::new("plan", "lead", "Again"),
            SwimTask::new("ok", "you", "Approve")
                .kind(TaskKind::Gate)
                .after(["fix", "notes", "later"]),
            SwimTask::new("end", "you", "Shipped").kind(TaskKind::End),
        ],
    )
}

#[test]
fn tasks_are_placed_in_columns_by_their_handovers() {
    let (lanes, tasks) = run();
    let placed = place(&lanes, &tasks);
    assert_eq!(placed.len(), 6);
    let cols: Vec<usize> = placed.iter().map(|p| p.col).collect();
    assert_eq!(cols, vec![0, 1, 2, 2, 3, 4]);
    assert_eq!(placed[3].from, vec![1]);
    assert_eq!(placed[4].from, vec![2, 3]);
}

#[test]
fn run_state_follows_the_tasks() {
    let (lanes, mut tasks) = run();
    let placed = place(&lanes, &tasks);
    assert_eq!(run_state(&tasks, &placed), RunState::Running);
    tasks[6] = tasks[6].clone().status(TaskStatus::Waiting);
    assert_eq!(run_state(&tasks, &placed), RunState::Waiting);
    // A failure that was handed on doesn't fail the run.
    tasks[2] = tasks[2].clone().status(TaskStatus::Failed);
    assert_eq!(run_state(&tasks, &placed), RunState::Waiting);
    tasks[6] = tasks[6]
        .clone()
        .status(TaskStatus::Failed)
        .kind(TaskKind::Task);
    let placed = place(&lanes, &tasks[..7]);
    assert_eq!(run_state(&tasks, &placed), RunState::Failed);
}

#[test]
fn columns_share_the_room() {
    let (lefts, w) = columns(3, 600.);
    assert_eq!(lefts.len(), 3);
    assert!((w - BOX_MAX).abs() < 0.01);
    assert!((lefts[2] + w - 600.).abs() < 0.01);
    let (lefts, w) = columns(6, 300.);
    assert!(w < BOX_MIN);
    assert!(lefts[5] + w <= 300.5);
}

#[test]
fn marker_columns_stay_narrow_and_boxes_get_the_room() {
    let narrow = [true, false, false, true, false, true];
    let (lefts, w) = fitted_columns(&narrow, 700.);
    let (_, even) = columns(narrow.len(), 700.);
    assert!(w > even, "boxes are wider than with even columns");
    assert!(lefts[5] + MARK_COL <= 700.5, "the last marker fits");
    assert_eq!(fitted_columns(&[false, false], 400.), columns(2, 400.));
}

#[cfg(debug_assertions)]
mod viewport {
    use super::*;
    use isonomic_ui::{Context, Render, TestAppContext};

    struct Page(f32);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().w(px(self.0)).child(HandoffSwimlanes::new(
                "run",
                [SwimLane::new("lane", "Release")],
                [
                    SwimTask::new("build", "lane", "Build"),
                    SwimTask::new("check", "lane", "Check"),
                    SwimTask::new("test", "lane", "Test"),
                    SwimTask::new("gate", "lane", "Sign off build").kind(TaskKind::Gate),
                    SwimTask::new("deploy", "lane", "Deploy"),
                    SwimTask::new("verify", "lane", "Verify"),
                    SwimTask::new("publish", "lane", "Publish"),
                    SwimTask::new("end", "lane", "End").kind(TaskKind::End),
                ],
            ))
        }
    }

    fn exercise(cx: &mut TestAppContext, reduced: bool) {
        cx.update(isonomic_ui::init);
        cx.update(|cx| cx.set_reduce_motion(reduced));
        let (page, cx) = cx.add_window_view(|_, _| Page(720.));
        let resize = |cx: &mut isonomic_ui::VisualTestContext, width| {
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
                page.update(cx, |page, _| page.0 = width);
                window.refresh();
                window.draw(cx).clear(cx);
                assert!(
                    window.simulate_next_frame(cx) > 0,
                    "missing measurement frame"
                );
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
        };
        let visible = |cx: &mut isonomic_ui::VisualTestContext, selector: &'static str| {
            let clip = cx.debug_bounds("swim-scroll").unwrap();
            let task = cx.debug_bounds(selector).unwrap();
            assert!(task.left() >= clip.left() + px(2.), "{selector} left ring");
            assert!(
                task.right() <= clip.right() - px(2.),
                "{selector} right ring"
            );
        };
        resize(cx, 360.);
        assert_eq!(
            cx.debug_bounds("swim-lane-0").unwrap().size.width,
            px(MARKS_W)
        );
        let tasks = [
            "swim-task-0",
            "swim-task-1",
            "swim-task-2",
            "swim-task-3",
            "swim-task-4",
            "swim-task-5",
            "swim-task-6",
            "swim-task-7",
        ];
        cx.update(|window, cx| window.focus_next(cx)); // Lane
        for task in tasks {
            cx.update(|window, cx| {
                window.focus_next(cx);
                window.draw(cx).clear(cx);
            });
            visible(cx, task);
            if task == tasks[3] {
                visible(cx, "swim-caption-3");
                resize(cx, 960.);
                resize(cx, 360.);
                visible(cx, task);
                visible(cx, "swim-caption-3");
            }
        }
        resize(cx, 960.);
        assert_eq!(
            cx.debug_bounds("swim-lane-0").unwrap().size.width,
            px(NAMES_W - 28.)
        );
        visible(cx, tasks[0]);
        visible(cx, tasks[7]);
        resize(cx, 360.);
        visible(cx, tasks[7]);
        for task in tasks[..7].iter().rev() {
            cx.update(|window, cx| {
                window.focus_prev(cx);
                window.draw(cx).clear(cx);
            });
            visible(cx, task);
            if *task == tasks[3] {
                visible(cx, "swim-caption-3");
            }
        }
    }

    #[isonomic_ui::test]
    fn static_diagram_reveals_tab_stops_after_resize(cx: &mut TestAppContext) {
        exercise(cx, false);
    }

    #[isonomic_ui::test]
    fn reduced_motion_reveals_tab_stops_after_resize(cx: &mut TestAppContext) {
        exercise(cx, true);
    }
}
