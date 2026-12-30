use super::*;

fn team() -> Vec<OrgNode> {
    vec![
        OrgNode::person("lena", "Lena Hoffmann").role("Operations lead"),
        OrgNode::person("noah", "Noah Bennett")
            .role("Support lead")
            .parent("lena"),
        OrgNode::agent("triage", "Triage")
            .parent("noah")
            .status(OrgStatus::Working),
        OrgNode::agent("refunds", "Refunds")
            .parent("noah")
            .status(OrgStatus::Working),
        OrgNode::person("mara", "Mara Lindqvist")
            .role("Engineering lead")
            .parent("lena"),
        OrgNode::agent("review", "Code review")
            .parent("mara")
            .status(OrgStatus::Working),
        OrgNode::agent("tests", "Test runner")
            .parent("review")
            .status(OrgStatus::Working),
        OrgNode::agent("docs", "Docs writer").parent("review"),
    ]
}

#[test]
fn people_lead_people_and_own_agents() {
    let nodes = team();
    assert_eq!(foot_line(&nodes, 0), "Leads 2 people");
    assert_eq!(foot_line(&nodes, 1), "Owns 2 agents");
    assert_eq!(foot_line(&nodes, 4), "Owns 1 agent");
    assert_eq!(children_of(&nodes, None), vec![0]);
    assert_eq!(chain(&nodes, 6), vec![6, 5, 4, 0]);
}

#[test]
fn an_escalation_goes_to_the_nearest_person_above() {
    let nodes = team();
    let esc = OrgEscalation::new("e1", "tests", "Skip the flaky test?");
    assert_eq!(escalation_target(&nodes, &esc), Some(4));
    let past = esc.clone().to("lena");
    assert_eq!(escalation_target(&nodes, &past), Some(0));
    assert_eq!(
        count_line(&nodes, &[]),
        "3 people · 4/5 working",
        "five agents, four of them at work"
    );
    assert_eq!(count_line(&nodes, &[esc]), "3 people · 3/5 working");
}

#[test]
fn highlighting_keeps_the_root_visible_and_lifts_lower_cards() {
    let lay = layout(&team(), false);
    let root = lay.at[0].1;
    let child = lay.at[1].1;
    assert_eq!(render_card::card_top(root, 1., 1.), 0.);
    assert_eq!(render_card::card_top(root, 1., 0.5), 1.);
    assert_eq!(render_card::card_top(child, 1., 1.), child - 1.);
}

#[test]
fn the_tree_centres_each_card_over_the_ones_under_it() {
    let nodes = team();
    let lay = layout(&nodes, false);
    // Noah's two agents, then Mara over Code review over its two.
    assert_eq!(lay.width, 4. * CARD_W + 3. * GAP);
    assert_eq!(lay.height, 4. * CARD_H + 3. * LEVEL_GAP);
    let centre = |ix: usize| lay.at[ix].0 + CARD_W / 2.;
    assert!((centre(1) - (centre(2) + centre(3)) / 2.).abs() < 0.01);
    assert!((centre(0) - lay.width / 2.).abs() < 0.01);
    assert_eq!(lay.at[6].1, 3. * (CARD_H + LEVEL_GAP));
}

#[test]
fn the_list_indents_each_level() {
    let nodes = team();
    let lay = layout(&nodes, true);
    assert_eq!(lay.at[0], (0., 0.));
    assert_eq!(lay.at[1], (INDENT, CARD_H + ROW_GAP));
    assert_eq!(lay.at[6].0, 3. * INDENT);
    assert_eq!(lay.height, 8. * (CARD_H + ROW_GAP) - ROW_GAP);
}

#[test]
fn a_light_runs_part_of_the_way() {
    let points = [(0., 0.), (0., 10.), (10., 10.)];
    assert_eq!(partial(&points, 0.5), vec![(0., 0.), (0., 10.)]);
    assert_eq!(partial(&points, 0.25), vec![(0., 0.), (0., 5.)]);
    assert_eq!(partial(&points, 1.), points.to_vec());
}

#[test]
fn cards_read_what_they_show() {
    let nodes = team();
    let esc = OrgEscalation::new("e1", "refunds", "Refund 640 on order 48213?");
    assert_eq!(
        spoken(&nodes, 1, std::slice::from_ref(&esc)),
        "Noah Bennett, Support lead, Owns 2 agents, Refunds asks: Refund 640 on order 48213?"
    );
    assert_eq!(spoken(&nodes, 3, &[esc]), "Refunds, agent, waiting");
}

#[test]
fn details_follow_the_panned_card_and_stay_inside_the_view() {
    let chart = layout(&team(), false).width;
    assert_eq!(details_left(0., chart, 360., 0., false), 0.);
    assert_eq!(
        details_left(chart - CARD_W, chart, 360., 360. - chart, false),
        360. - POP_W
    );
    assert_eq!(details_left(0., chart, chart + 200., 0., false), 100.);
    assert_eq!(details_left(0., chart, chart + 200., 0., true), 0.);
}
