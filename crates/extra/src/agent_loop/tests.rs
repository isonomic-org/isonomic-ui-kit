use super::*;

fn steps() -> Vec<LoopStep> {
    ["plan", "build", "qa", "review"]
        .into_iter()
        .map(|id| LoopStep::new(id, id))
        .collect()
}

#[test]
fn loops_are_cleaned_and_nested() {
    let loops = [
        LoopBack::new("qa", "build", 2),
        LoopBack::new("review", "plan", 1),
        LoopBack::new("build", "qa", 1),
        LoopBack::new("qa", "missing", 1),
        LoopBack::new("qa", "build", 5),
        LoopBack::new("review", "review", 0),
    ];
    let arcs = clean_loops(&steps(), &loops);
    let ids: Vec<&str> = arcs.iter().map(|(a, _)| a.id.as_ref()).collect();
    assert_eq!(ids, ["qa-build", "review-plan", "review-review"]);
    assert_eq!(arcs[0].0.level, 0);
    assert_eq!(arcs[2].0.level, 0);
    assert_eq!(arcs[1].0.level, 1);
    assert_eq!(arcs[0].0.count, 2);
}

#[test]
fn a_row_shares_the_width_and_stacks_when_narrow() {
    let arcs: Vec<Arc> = clean_loops(&steps(), &[LoopBack::new("qa", "build", 1)])
        .into_iter()
        .map(|(a, _)| a)
        .collect();
    let row = lay_out(4, 900., &arcs);
    assert!(!row.stacked);
    assert_eq!(row.cards.len(), 4);
    let (_, _, w) = row.cards[0];
    assert!(w <= CARD_MAX && w >= CARD_MIN);
    assert!(row.cards[3].0 + w <= 900.01);
    // The arc leaves from under QA and lands under Build.
    let [start, .., end, apex] = row.arcs[0];
    assert!(start.0 > end.0);
    assert!(apex.1 > CARD_H);

    let wide = lay_out(2, 1_400., &[]);
    assert_eq!(wide.cards[0].2, CARD_MAX);

    let stack = lay_out(4, 400., &arcs);
    assert!(stack.stacked);
    assert!(stack.cards[1].1 > stack.cards[0].1);
    assert!(stack.arcs[0][4].0 > stack.cards[0].2);
}

#[test]
fn words_and_marks() {
    assert_eq!(format_time(12_000.), "12s");
    assert_eq!(format_time(125_000.), "2m 05s");
    assert_eq!(format_time(3_840_000.), "1h 04m");
    assert_eq!(format_tokens(4_800.), "4.8K");
    assert_eq!(format_tokens(48_000.), "48K");
    assert_eq!(format_tokens(1_200_000.), "1.2M");

    let mut run = steps();
    assert_eq!(run_state(&run), "Waiting");
    run[1] = run[1].clone().status(StepStatus::Running);
    assert_eq!(run_state(&run), "Running · build");
    let done: Vec<LoopStep> = steps()
        .into_iter()
        .map(|s| s.status(StepStatus::Done))
        .collect();
    assert_eq!(run_state(&done), "Done");

    let mark = mark_bits("planner");
    assert_eq!(mark, mark_bits("planner"));
    assert!(mark.iter().any(|b| *b));
    for row in 0..3 {
        assert_eq!(mark[row * 3], mark[row * 3 + 2]);
    }
}
