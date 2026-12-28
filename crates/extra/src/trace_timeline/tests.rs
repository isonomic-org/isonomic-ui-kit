use super::*;

#[test]
fn rows_and_totals_follow_the_tree() {
    let spans = vec![
        TraceSpan::new("a", "A", 0, 100)
            .usage(10, 5)
            .child(TraceSpan::new("b", "B", 10, 50).usage(20, 7))
            .child(TraceSpan::new("c", "C", 60, 0).running().usage(5, 1)),
    ];
    assert_eq!(spans[0].totals(), (35, 13));
    assert_eq!(trace_rows(&spans, &[]).len(), 1);
    let open: Vec<SharedString> = vec!["a".into()];
    let rows: Vec<_> = trace_rows(&spans, &open)
        .iter()
        .map(|(s, d)| (s.id.to_string(), *d))
        .collect();
    assert_eq!(rows, [("a".into(), 0), ("b".into(), 1), ("c".into(), 1)]);
    assert_eq!(span_time(2_400), "2.4 s");
}

fn tree() -> Vec<TraceSpan> {
    vec![
        TraceSpan::new("a", "A", 0, 100)
            .usage(10, 4)
            .child(
                TraceSpan::new("b", "B", 10, 50)
                    .usage(20, 6)
                    .child(TraceSpan::new("d", "D", 20, 30).usage(5, 1)),
            )
            .child(TraceSpan::new("c", "C", 40, 80).usage(30, 10)),
        TraceSpan::new("e", "E", 100, 0).running().usage(2, 1),
    ]
}

#[test]
fn paths_lead_down_to_a_span() {
    let spans = tree();
    let ids: Vec<_> = span_path(&spans, "d")
        .iter()
        .map(|s| s.id.to_string())
        .collect();
    assert_eq!(ids, ["a", "b", "d"]);
    assert!(span_path(&spans, "zz").is_empty());
}

#[test]
fn coverage_counts_overlaps_once() {
    assert_eq!(covered(vec![]), 0);
    assert_eq!(covered(vec![(10, 50), (40, 80)]), 70);
    assert_eq!(covered(vec![(40, 80), (0, 5), (10, 20)]), 55);
}

#[test]
fn flame_blocks_clip_to_the_window() {
    let spans = tree();
    let all = flame_blocks(&spans, (0, 200), 200);
    assert_eq!(all.len(), 5);
    assert_eq!(all[2].id.as_ref(), "d");
    assert_eq!(all[2].depth, 2);
    assert!((all[4].to - 1.).abs() < 1e-6, "running span reaches now");
    let b = find(&spans, "b").unwrap();
    let zoomed = flame_blocks(std::slice::from_ref(b), zoom_window(b, 200), 200);
    assert_eq!(zoomed.len(), 2);
    assert_eq!((zoomed[0].from, zoomed[0].to), (0., 1.));
    assert!((zoomed[1].from - 0.25).abs() < 1e-6);
    // C starts after B's window ends: it is left out entirely.
    let a = find(&spans, "a").unwrap();
    let narrow = flame_blocks(std::slice::from_ref(a), (0, 30), 200);
    assert!(narrow.iter().all(|b| b.id.as_ref() != "c"));
}

#[test]
fn arrows_walk_the_tree() {
    let spans = tree();
    assert_eq!(flame_step(&spans, None, "right").as_deref(), Some("a"));
    assert_eq!(flame_step(&spans, Some("a"), "right").as_deref(), Some("e"));
    assert_eq!(flame_step(&spans, Some("a"), "left"), None);
    assert_eq!(flame_step(&spans, Some("a"), "down").as_deref(), Some("b"));
    assert_eq!(flame_step(&spans, Some("b"), "right").as_deref(), Some("c"));
    assert_eq!(flame_step(&spans, Some("d"), "up").as_deref(), Some("b"));
    assert_eq!(flame_step(&spans, Some("c"), "down"), None);
    assert_eq!(flame_step(&spans, Some("d"), "home").as_deref(), Some("a"));
    assert_eq!(flame_step(&spans, Some("d"), "x"), None);
    // Zoomed into B, the cursor stays inside it.
    let b = find(&spans, "b").unwrap().clone();
    let roots = [b];
    assert_eq!(flame_step(&roots, Some("b"), "right"), None);
    assert_eq!(flame_step(&roots, Some("a"), "down").as_deref(), Some("b"));
}

#[test]
fn breakdown_splits_the_zoomed_span() {
    let spans = tree();
    let a = find(&spans, "a").unwrap();
    let time = breakdown_parts(&spans, Some(a), TraceMetric::Time, 200);
    let values: Vec<_> = time
        .iter()
        .map(|p| (p.label.to_string(), p.value))
        .collect();
    assert_eq!(
        values,
        [("B".into(), 40), ("C".into(), 40), ("Own work".into(), 30)]
    );
    let tokens = breakdown_parts(&spans, Some(a), TraceMetric::Tokens, 200);
    assert_eq!(
        tokens.iter().map(|p| p.value).collect::<Vec<_>>(),
        [25, 30, 10]
    );
    let top = breakdown_parts(&spans, None, TraceMetric::Cost, 200);
    assert_eq!(top.iter().map(|p| p.value).collect::<Vec<_>>(), [21, 1]);
    assert!(top.iter().all(|p| p.id.is_some()));
}

#[test]
fn shares_add_up_to_a_hundred() {
    let part = |value| BreakdownPart {
        id: None,
        label: "x".into(),
        value,
    };
    let shares = breakdown_shares(&[part(1), part(1), part(1)]);
    assert_eq!(shares.iter().sum::<u32>(), 100);
    assert_eq!(breakdown_shares(&[part(3), part(1)]), [75, 25]);
    assert_eq!(breakdown_shares(&[part(0)]), [0]);
}

#[test]
fn metric_amounts_and_spoken_words() {
    assert_eq!(TraceMetric::Time.amount(1_500), "1.5 s");
    assert_eq!(TraceMetric::Tokens.amount(12_300), "12.3k");
    assert_eq!(TraceMetric::Cost.amount(250), "2.5\u{a2}");
    let spans = tree();
    let words = flame_words(find(&spans, "a"), find(&spans, "c"), 200);
    assert!(words.starts_with("Flame graph, zoomed to A, 100 ms. On C, 40 ms"));
    assert!(flame_words(None, None, 1_000).contains("whole run, 1.0 s"));
}
