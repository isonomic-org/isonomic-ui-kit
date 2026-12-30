use super::*;

#[test]
fn narrow_bar_reserves_space_for_the_star() {
    let path = ["Harbor".into(), "Checkout".into(), "Sprint".into()];
    assert_eq!(visible_path(&path, 328.), &path[2..]);
    assert_eq!(visible_path(&path, 840.), &path);
    assert!(visible_path(&[], 328.).is_empty());
}

fn tasks() -> Vec<BoardTask> {
    vec![
        BoardTask::new("a", "NW-7", "Fix the banner", "todo")
            .labels(&["web"])
            .priority(TaskPriority::High)
            .assignee("mara"),
        BoardTask::new("b", "NW-12", "Billing rounding", "todo").labels(&["billing"]),
        BoardTask::new("c", "NW-9", "Ship it", "done"),
    ]
}

#[test]
fn meta_lines_join_what_is_known() {
    let t = BoardTask::new("a", "NW-1", "x", "todo")
        .estimate("M")
        .created("Oct 2");
    assert_eq!(meta_line(&t), "NW-1 · Estimate M · Created Oct 2");
    assert_eq!(meta_line(&BoardTask::new("a", "NW-1", "x", "todo")), "NW-1");
}

#[test]
fn search_and_filter_narrow_the_board() {
    let all = tasks();
    let none = BoardFilter::default();
    assert!(shows(&all[0], "banner", &none));
    assert!(shows(&all[1], "nw-12", &none));
    assert!(!shows(&all[2], "banner", &none));
    let mut labels = BoardFilter::default();
    labels.labels.insert("billing".into());
    assert_eq!(all.iter().filter(|t| shows(t, "", &labels)).count(), 1);
    let mut people = BoardFilter::default();
    people.people.insert("mara".into());
    people.priorities.insert(TaskPriority::High);
    assert_eq!(people.count(), 2);
    assert!(shows(&all[0], "", &people));
    assert!(!shows(&all[1], "", &people));
}

#[test]
fn new_keys_follow_the_highest() {
    assert_eq!(next_key(&tasks(), "NW"), "NW-13");
    assert_eq!(next_key(&[], "NW"), "NW-1");
}

#[test]
fn moving_puts_a_task_at_the_end_of_its_new_column() {
    let mut all = tasks();
    assert!(move_to(&mut all, "c", &"todo".into()));
    let ids: Vec<&str> = all.iter().map(|t| t.id.as_ref()).collect();
    assert_eq!(ids, ["a", "b", "c"]);
    assert_eq!(all[2].status.as_ref(), "todo");
    assert!(!move_to(&mut all, "c", &"todo".into()));
    assert!(move_to(&mut all, "a", &"done".into()));
    assert_eq!(all.last().map(|t| t.id.as_ref()), Some("a"));
}

#[test]
fn arrows_walk_columns_and_skip_empty_ones() {
    let ids = |v: &[&str]| {
        v.iter()
            .map(|s| SharedString::from(s.to_string()))
            .collect()
    };
    let layout: Vec<Vec<SharedString>> = vec![ids(&["a", "b", "c"]), ids(&[]), ids(&["d"])];
    assert_eq!(step_card(&layout, 0, 0, "down"), Some((0, 1)));
    assert_eq!(step_card(&layout, 0, 2, "down"), Some((0, 2)));
    assert_eq!(step_card(&layout, 0, 2, "right"), Some((2, 0)));
    assert_eq!(step_card(&layout, 2, 0, "left"), Some((0, 0)));
    assert_eq!(step_card(&layout, 0, 1, "left"), None);
    assert_eq!(step_card(&layout, 0, 0, "end"), Some((0, 2)));
    assert_eq!(step_card(&layout, 0, 0, "tab"), None);
}

#[test]
fn a_card_says_its_state_in_words() {
    let labels = vec![BoardLabel::new("web", "Website", hsla(0., 0., 0., 1.))];
    let people = vec![BoardPerson::new("mara", "Mara")];
    let t = tasks()[0]
        .clone()
        .due("2d", DueTone::Soon)
        .subtasks(2, 4)
        .change("#412");
    assert_eq!(
        spoken_card(&t, "Todo", &labels, &people),
        "NW-7 Fix the banner, Todo, High priority, Website, due in 2d, 2 of 4 subtasks done, change #412, assigned to Mara"
    );
}
