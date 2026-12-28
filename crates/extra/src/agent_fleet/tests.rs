use super::*;

fn fleet() -> Vec<FleetAgent> {
    vec![
        FleetAgent::new("launch", "Launch lead", "Ship the pricing page")
            .status(FleetStatus::Running)
            .cost(0.4)
            .child(
                FleetAgent::new("copy", "Copy", "Write it")
                    .status(FleetStatus::Waiting)
                    .cost(0.2),
            )
            .child(FleetAgent::new("art", "Art", "Draw it").status(FleetStatus::Done)),
        FleetAgent::new("support", "Support lead", "Answer the queue")
            .status(FleetStatus::Running)
            .child(
                FleetAgent::new("a", "A", "a")
                    .status(FleetStatus::Done)
                    .cost(1.),
            )
            .child(FleetAgent::new("b", "B", "b").status(FleetStatus::Running))
            .child(FleetAgent::new("c", "C", "c").status(FleetStatus::Queued)),
        FleetAgent::new("report", "Analyst", "Weekly report")
            .status(FleetStatus::Done)
            .child(FleetAgent::new("d", "D", "d").status(FleetStatus::Done))
            .child(FleetAgent::new("e", "E", "e").status(FleetStatus::Done)),
    ]
}

#[test]
fn the_line_under_a_card_says_what_matters_most() {
    let agents = fleet();
    assert_eq!(summary(&agents[0]), ("1 needs you".to_string(), 0.5));
    let (line, share) = summary(&agents[1]);
    assert_eq!(line, "1/3 running");
    assert!((share - 1. / 3.).abs() < 1e-6);
    assert_eq!(summary(&agents[2]), ("All 2 done".to_string(), 1.));
}

#[test]
fn totals_add_up_the_whole_fleet() {
    let totals = totals(&fleet());
    assert_eq!(totals.agents, 3);
    assert_eq!(totals.subagents, 7);
    assert_eq!(totals.running, 3);
    assert_eq!(totals.waiting, 1);
    assert!((totals.cost - 1.6).abs() < 1e-9);
}

#[test]
fn a_branch_costs_its_own_and_its_sub_agents() {
    assert!((fleet()[0].branch_cost() - 0.6).abs() < 1e-9);
}

#[test]
fn costs_and_times_read_plainly() {
    assert_eq!(format_cost(0.042), "$0.04");
    assert_eq!(format_cost(12.3), "$12.30");
    assert_eq!(format_took(Duration::from_secs(42)), "42s");
    assert_eq!(format_took(Duration::from_secs(846)), "14m 06s");
    assert_eq!(format_took(Duration::from_secs(3720)), "1h 02m");
}
