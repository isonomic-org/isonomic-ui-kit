use super::*;

fn run() -> (
    Vec<TokenSource>,
    Vec<TokenModel>,
    Vec<TokenOutcome>,
    Vec<TokenLink>,
) {
    (
        vec![
            TokenSource::new("system", "System prompt"),
            TokenSource::new("tools", "Tool results").kind(SourceKind::Tool),
        ],
        vec![
            TokenModel::new("big", "Big model").price(6.),
            TokenModel::new("small", "Small model").price(1.),
        ],
        vec![
            TokenOutcome::new("done", "Answered"),
            TokenOutcome::new("retry", "Retried").tone(OutcomeTone::Retried),
        ],
        vec![
            TokenLink::new("system", "big", 10_000.),
            TokenLink::new("tools", "big", 90_000.),
            TokenLink::new("tools", "small", 50_000.),
            TokenLink::new("big", "done", 80_000.),
            TokenLink::new("big", "retry", 20_000.),
            TokenLink::new("small", "done", 50_000.),
            // Same pair again adds up; a source straight to an outcome is dropped.
            TokenLink::new("big", "retry", 5_000.).cost(1.),
            TokenLink::new("system", "done", 1_000.),
        ],
    )
}

#[test]
fn links_are_cleaned_priced_and_added_up() {
    let (s, m, o, l) = run();
    let edges = clean_links(&l, &s, &m, &o);
    assert_eq!(edges.len(), 6);
    let retry = edges
        .iter()
        .find(|e| e.stage == 1 && e.from == 0 && e.to == 1)
        .unwrap();
    assert_eq!(retry.tokens, 25_000.);
    assert!((retry.cost - (0.12 + 1.)).abs() < 1e-9);
    let tools_small = edges.iter().find(|e| e.stage == 0 && e.to == 1).unwrap();
    assert!((tools_small.cost - 0.05).abs() < 1e-9);
}

#[test]
fn cards_fill_the_height_and_bands_stack_inside_them() {
    let (s, m, o, l) = run();
    let edges = clean_links(&l, &s, &m, &o);
    let values: Vec<f64> = edges.iter().map(|e| e.tokens).collect();
    let lens = [2, 2, 2];
    let sizes = node_values(&edges, &values, lens);
    // The big model takes in 100K and sends out 105K: the larger side.
    assert_eq!(sizes[1][0], 105_000.);
    let placed = place(&edges, &values, lens, 300., [CARD; 3]);
    assert_eq!(placed.height, 300.);
    for col in 0..3 {
        let (top, h) = *placed.cards[col].last().unwrap();
        assert!(top + h <= 300.01, "column {col} overflows");
        assert!(placed.cards[col][0].0 >= 0.);
    }
    for (ix, edge) in edges.iter().enumerate() {
        let (leave, _, thick) = placed.bands[ix];
        let (top, h) = placed.cards[edge.stage][edge.from];
        assert!(leave - thick / 2. >= top - 0.01 && leave + thick / 2. <= top + h + 0.01);
    }
    // Too many cards for the height: the diagram grows instead.
    let crowded = place(&edges, &values, [2, 2, 2], 60., [CARD; 3]);
    assert!(crowded.height >= 2. * CARD + GAP);
}

#[test]
fn numbers_read_well() {
    assert_eq!(format_tokens(940.), "940");
    assert_eq!(format_tokens(9_400.), "9.4K");
    assert_eq!(format_tokens(9_000.), "9K");
    assert_eq!(format_tokens(182_400.), "182K");
    assert_eq!(format_tokens(1_240_000.), "1.2M");
    assert_eq!(format_cost(0.), "$0");
    assert_eq!(format_cost(0.004), "<$0.01");
    assert_eq!(format_cost(0.87), "$0.87");
    assert_eq!(format_cost(124.4), "$124");
    assert_eq!(
        change(88., Some(100.)),
        Some(("−12% vs last run".into(), true))
    );
    assert_eq!(
        change(110., Some(100.)),
        Some(("+10% vs last run".into(), false))
    );
    assert_eq!(change(1., None), None);
}

#[test]
fn keys_walk_columns_and_paths_light_up() {
    let cards = [
        vec![(0., 40.), (100., 40.)],
        vec![(80., 40.)],
        vec![(0., 40.), (60., 40.), (200., 40.)],
    ];
    assert_eq!(step((0, 0), "down", &cards), Some((0, 1)));
    assert_eq!(step((0, 0), "up", &cards), None);
    assert_eq!(step((0, 1), "right", &cards), Some((1, 0)));
    assert_eq!(step((1, 0), "right", &cards), Some((2, 1)));
    assert_eq!(step((2, 2), "right", &cards), None);
    assert_eq!(step((2, 2), "home", &cards), Some((0, 0)));
    assert_eq!(step((0, 0), "end", &cards), Some((2, 2)));

    let (s, m, o, l) = run();
    let edges = clean_links(&l, &s, &m, &o);
    // The system prompt only feeds the big model: its path is its own band
    // and the big model's bands out, not the small model's.
    let lit = lit_edges(&edges, (0, 0));
    let lit_ids: Vec<(usize, usize, usize)> = edges
        .iter()
        .zip(&lit)
        .filter(|(_, on)| **on)
        .map(|(e, _)| (e.stage, e.from, e.to))
        .collect();
    assert_eq!(lit_ids, vec![(0, 0, 0), (1, 0, 0), (1, 0, 1)]);
}
