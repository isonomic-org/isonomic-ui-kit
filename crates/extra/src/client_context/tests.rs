use super::*;

#[test]
fn notes_split_into_text_and_report_names() {
    assert_eq!(
        pieces("Every figure in the @[Monthly P&L] in euros"),
        vec![
            (false, "Every figure in the ".to_string()),
            (true, "Monthly P&L".to_string()),
            (false, " in euros".to_string()),
        ]
    );
    assert_eq!(pieces("plain"), vec![(false, "plain".to_string())]);
    assert_eq!(
        pieces("open @[ended"),
        vec![(false, "open @[ended".to_string())]
    );
}

#[test]
fn changes_carry_a_real_sign() {
    assert_eq!(signed(7.44), "+7.4%");
    assert_eq!(signed(-13.3), "\u{2212}13.3%");
}

#[test]
fn the_timeline_filters_by_kind_and_words() {
    let note = ContextEntry::note("a", "Ada", "today", "Renewal talks in November");
    let files = ContextEntry::files("b", "Ben", "2d ago", &["budget.pdf"]);
    assert!(keeps(&note, "renewal", None));
    assert!(!keeps(&note, "renewal", Some(EntryKind::Files)));
    assert!(keeps(&files, "BUDGET", Some(EntryKind::Files)));
    assert!(!keeps(&files, "renewal", None));
}

#[test]
fn trend_lines_fill_their_box() {
    let pts = spark_points(&[1., 3., 2.], 56., 22.);
    assert_eq!(pts.len(), 3);
    assert_eq!(pts[0], (2., 20.));
    assert_eq!(pts[1], (28., 2.));
    assert!(spark_points(&[1.], 56., 22.).is_empty());
}
