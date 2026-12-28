use super::*;

#[test]
fn the_level_follows_the_share_used() {
    assert_eq!(usage_level(790., 1000., 0.8), UsageLevel::Fine);
    assert_eq!(usage_level(800., 1000., 0.8), UsageLevel::Low);
    assert_eq!(usage_level(1000., 1000., 0.8), UsageLevel::Out);
    assert_eq!(usage_level(1200., 1000., 0.8), UsageLevel::Out);
    // With nothing to measure against there is nothing to warn about.
    assert_eq!(usage_level(5., 0., 0.8), UsageLevel::Fine);
}

#[test]
fn amounts_group_thousands_and_keep_one_decimal() {
    assert_eq!(amount_words(0.), "0");
    assert_eq!(amount_words(7420.), "7,420");
    assert_eq!(amount_words(1_250_000.), "1,250,000");
    assert_eq!(amount_words(3.2), "3.2");
    assert_eq!(amount_words(999.96), "1,000");
    assert_eq!(amount_words(-12.5), "-12.5");
}

#[test]
fn percentages_round_and_survive_an_empty_whole() {
    assert_eq!(percent(3980., 7420.), 54);
    assert_eq!(percent(1., 3.), 33);
    assert_eq!(percent(5., 0.), 0);
}

#[test]
fn the_renewal_counts_whole_days() {
    assert_eq!(renewal_words(Duration::from_secs(3600)), "renews today");
    assert_eq!(
        renewal_words(Duration::from_secs(86_400)),
        "renews in 1 day"
    );
    assert_eq!(
        renewal_words(Duration::from_secs(12 * 86_400 + 60)),
        "renews in 12 days"
    );
}

#[test]
fn the_average_skips_days_to_come() {
    assert_eq!(daily_average(&[Some(10.), Some(20.), None]), Some(15.));
    assert_eq!(daily_average(&[None, None]), None);
    assert_eq!(daily_average(&[]), None);
}

fn models() -> Vec<UsageModel> {
    vec![
        UsageModel::new("Large", [(1000., 2.), (3000., 6.)]),
        UsageModel::new("Small", [(500., 0.5), (100., 0.1), (200., 0.2)]),
    ]
}

#[test]
fn days_stack_by_model_for_either_metric() {
    let tokens = stack_days(&models(), UsageMetric::Tokens);
    assert_eq!(
        tokens,
        [vec![1000., 500.], vec![3000., 100.], vec![0., 200.]]
    );
    let cost = stack_days(&models(), UsageMetric::Cost);
    assert_eq!(cost[1], [6., 0.1]);
    assert!(stack_days(&[], UsageMetric::Cost).is_empty());
}

#[test]
fn the_running_cost_projects_to_the_period_end() {
    let running = running_cost(&models());
    assert_eq!(running.len(), 3);
    assert!((running[2] - 8.8).abs() < 1e-9);
    // 8.8 over 3 days kept up for 30 days.
    assert!((projected_spend(&running, 30) - 88.).abs() < 1e-9);
    assert_eq!(projected_spend(&[], 30), 0.);
    // A period shorter than the data does not shrink the spend.
    assert!((projected_spend(&running, 2) - 8.8).abs() < 1e-9);
}

#[test]
fn pace_words_compare_against_the_budget() {
    assert_eq!(
        pace_words("$", 40., 90., Some(100.)),
        "$40.00 spent, on pace for $90.00, within the $100.00 budget"
    );
    assert_eq!(
        pace_words("$", 60., 130., Some(100.)),
        "$60.00 spent, on pace for $130.00, $30.00 over the $100.00 budget"
    );
    assert_eq!(
        pace_words("$", 120., 150., Some(100.)),
        "$120.00 spent, on pace for $150.00, over the $100.00 budget"
    );
    assert_eq!(
        pace_words("€", 1500., 3000., None),
        "€1,500 spent, on pace for €3,000"
    );
    assert_eq!(token_words(1_260_000.), "1.3M");
    assert_eq!(token_words(48_200.), "48K");
}

#[test]
fn arrow_keys_step_through_known_days() {
    assert_eq!(step_day(None, "right", 5), Some(Some(0)));
    assert_eq!(step_day(None, "left", 5), Some(Some(4)));
    assert_eq!(step_day(Some(4), "right", 5), Some(Some(4)));
    assert_eq!(step_day(Some(0), "left", 5), Some(Some(0)));
    assert_eq!(step_day(Some(2), "end", 5), Some(Some(4)));
    assert_eq!(step_day(Some(2), "escape", 5), Some(None));
    assert_eq!(step_day(Some(2), "x", 5), None);
    assert_eq!(step_day(None, "right", 0), None);
}

#[test]
fn rows_and_periods_step_and_stop_at_the_ends() {
    assert_eq!(step_along("down", 0, 4, "down", "up"), Some(1));
    assert_eq!(step_along("down", 3, 4, "down", "up"), Some(3));
    assert_eq!(step_along("home", 3, 4, "down", "up"), Some(0));
    assert_eq!(step_along("end", 0, 4, "down", "up"), Some(3));
    assert_eq!(step_along("left", 1, 4, "down", "up"), None);
}

#[test]
fn later_parts_fade_and_then_turn_grey() {
    assert_eq!(part_strength(0), Some(1.));
    assert!(part_strength(3) < part_strength(2));
    assert_eq!(part_strength(4), None);
}
