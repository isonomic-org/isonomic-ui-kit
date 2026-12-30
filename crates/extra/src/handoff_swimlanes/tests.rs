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
