use super::*;

fn machine() -> (Vec<MachineState>, Vec<MachineTransition>) {
    (
        vec![
            MachineState::new("plan", "Planning"),
            MachineState::new("tool", "Calling tool"),
            MachineState::new("ask", "Waiting for you").kind(StateKind::Waiting),
            MachineState::new("done", "Done").kind(StateKind::Final),
            MachineState::new("orphan", "Never reached"),
        ],
        vec![
            MachineTransition::new("plan", "tool", "needs data").count(2),
            MachineTransition::new("tool", "tool", "timeout, retry").count(1),
            MachineTransition::new("tool", "plan", "not enough").count(1),
            MachineTransition::new("plan", "ask", "needs approval"),
            MachineTransition::new("ask", "tool", "approved"),
            MachineTransition::new("tool", "done", "answered"),
            MachineTransition::new("tool", "nowhere", "lost"),
            MachineTransition::new("plan", "tool", "again"),
        ],
    )
}

#[test]
fn transitions_are_cleaned_and_states_arranged() {
    let (states, transitions) = machine();
    let links = clean_transitions(&states, &transitions);
    assert_eq!(links.len(), 6);
    let cells = arrange(&states, &links);
    assert_eq!(cells[0], (0, 0));
    assert_eq!(cells[1], (1, 0));
    // Planning leads to both: the second one takes the next row.
    assert_eq!(cells[2], (1, 1));
    assert_eq!(cells[3], (2, 0));
    // Nothing leads to it: after the rest.
    assert_eq!(cells[4], (3, 0));

    let pinned = vec![
        MachineState::new("a", "A"),
        MachineState::new("b", "B").at(0, 1),
    ];
    assert_eq!(arrange(&pinned, &[]), vec![(0, 0), (0, 1)]);
}

#[test]
fn lines_route_forward_back_and_round() {
    let (states, transitions) = machine();
    let links = clean_transitions(&states, &transitions);
    let cells = arrange(&states, &links);
    let geometry = lay_out(&cells, &links, 900.);
    let routes: Vec<Route> = geometry.lines.iter().map(|(_, r)| *r).collect();
    assert_eq!(
        routes,
        [
            Route::Forward,
            Route::Retry,
            Route::Over,
            Route::Forward,
            Route::Up,
            Route::Forward
        ]
    );
    let (over, _) = geometry.lines[2];
    assert!(over[4].1 < geometry.cards[0].1);
    let last = geometry.cards.iter().map(|c| c.0).fold(0., f32::max);
    assert!(last + geometry.card_w <= 900.01);

    // Narrow: cards shrink to fit before the gaps give.
    let tight = lay_out(&cells, &links, 600.);
    assert!(tight.card_w < CARD_W);
}

#[test]
fn counts_times_and_keys() {
    assert_eq!(format_count(7), "7×");
    assert_eq!(format_count(1_284), "1,284×");
    assert_eq!(format_count(12_400), "12.4K×");
    assert_eq!(format_count(250_000), "250K×");
    assert_eq!(format_time(125_000.), "2m 05s");
    let cards = [(0., 0.), (200., 0.), (200., 120.), (400., 0.)];
    assert_eq!(step(0, "right", &cards), Some(1));
    assert_eq!(step(1, "down", &cards), Some(2));
    assert_eq!(step(2, "up", &cards), Some(1));
    assert_eq!(step(1, "left", &cards), Some(0));
    assert_eq!(step(3, "right", &cards), None);
    assert_eq!(step(2, "end", &cards), Some(3));
}
