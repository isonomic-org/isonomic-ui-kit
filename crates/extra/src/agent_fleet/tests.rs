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

#[isonomic_ui::test]
fn fading_and_pressing_a_fleet_card_preserve_its_labels(cx: &mut isonomic_ui::TestAppContext) {
    use crate::contrast_color_picker::contrast_ratio;
    use isonomic_ui::component::{Theme, ThemeMode, press_fills};

    cx.update(isonomic_ui::component::init);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|cx| {
            Theme::change(mode, None, cx);
            let theme = cx.theme();
            let page = theme.background;
            let (hover, held) = press_fills(page, cx);
            for fade in [0.45, 0.6, 0.85, 1.] {
                let colors = CardInk::new(fade, true, cx);
                for bg in [page, hover, held] {
                    for ink in [
                        theme.foreground,
                        look::ink::muted(cx),
                        theme.muted_foreground,
                        theme.warning,
                        theme.danger,
                    ] {
                        let text = colors.label(ink, cx);
                        let ratio = contrast_ratio(bg.blend(text), bg);
                        assert!(
                            ratio >= 4.5,
                            "{mode:?} {fade} {ink:?} on {bg:?} reads at {ratio}"
                        );
                    }
                    let (mark, tint, text) = colors.badge(FleetStatus::Running, cx);
                    let (accent, _) = FleetStatus::Running.colors(cx);
                    assert_eq!(mark, accent.opacity(fade));
                    let chip = bg.blend(tint);
                    let ratio = contrast_ratio(chip.blend(text), chip);
                    assert!(
                        ratio >= 4.5,
                        "{mode:?} {fade} running badge reads at {ratio}"
                    );
                }
            }
            let still = CardInk::new(1., false, cx);
            assert_eq!(still.label(theme.foreground, cx), theme.foreground);
        });
    }
}
