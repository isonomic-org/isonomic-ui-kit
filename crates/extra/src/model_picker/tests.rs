use super::*;

#[test]
fn arrows_move_through_the_models_and_stop_at_the_ends() {
    assert_eq!(step_active(None, 4, "down"), Some(0));
    assert_eq!(step_active(None, 4, "up"), Some(3));
    assert_eq!(step_active(Some(1), 4, "down"), Some(2));
    assert_eq!(step_active(Some(3), 4, "down"), Some(3));
    assert_eq!(step_active(Some(0), 4, "up"), Some(0));
    assert_eq!(step_active(Some(2), 4, "home"), Some(0));
    assert_eq!(step_active(Some(0), 4, "end"), Some(3));
    assert_eq!(step_active(Some(0), 4, "left"), None);
    assert_eq!(step_active(None, 0, "down"), None);
}

#[test]
fn a_more_models_row_takes_the_footer_only_when_it_was_not_asked_for() {
    let look = Look::default();
    assert!(footer_shows(&look, false));
    assert!(!footer_shows(&look, true));
    let asked = ModelPicker::new("p").footer(true).look;
    assert!(footer_shows(&asked, true));
    let off = ModelPicker::new("p").footer(false).look;
    assert!(!footer_shows(&off, false));
}

#[test]
fn the_arrows_reach_the_more_models_row_after_the_models() {
    // The row sits one past the last model.
    let steps = [0, 2, 3];
    assert_eq!(list::step_visible(Some(2), &steps, "down"), Some(3));
    assert_eq!(list::step_visible(Some(3), &steps, "down"), Some(3));
    assert_eq!(list::step_visible(Some(3), &steps, "up"), Some(2));
}

#[test]
fn a_meter_lights_at_most_all_of_its_steps() {
    assert_eq!(lit_steps(0), 0);
    assert_eq!(lit_steps(3), 3);
    assert_eq!(lit_steps(9), STEPS);
}

#[test]
fn a_model_without_a_mark_shows_the_maker_monogram() {
    let mark = maker_mark(&ModelOption::new("tally", "tally")).expect("a monogram");
    assert!(!mark.has_logo());
    assert_eq!(mark.monogram(), "T");
    let router = maker_mark(&ModelOption::new("r", " 4-way router")).expect("a monogram");
    assert_eq!(router.monogram(), "4");
}

#[test]
fn a_mark_wins_over_a_logo_and_a_logo_over_an_icon() {
    let icon = ModelOption::new("a", "Atlas").icon(IconName::Globe);
    assert!(maker_mark(&icon).is_none());
    let logo = icon.logo("logos/atlas.svg");
    assert!(maker_mark(&logo).is_some_and(|mark| mark.has_logo()));
    let marked = logo.mark(MakerMark::new("atlas").letters("At"));
    assert_eq!(
        maker_mark(&marked).map(|mark| mark.monogram()).as_deref(),
        Some("At")
    );
}

#[test]
fn rows_with_a_tagline_take_two_lines() {
    assert_eq!(row_height(true), 48.);
    assert_eq!(row_height(false), 32.);
}

#[test]
fn a_setting_without_a_switch_starts_on() {
    let effort = PickerSetting::new("effort", "Effort")
        .switchable(false)
        .levels(["Low", "Medium", "High"]);
    assert!(setting_on(&effort, false));
    let thinking = PickerSetting::new("think", "Think longer");
    assert!(!setting_on(&thinking, false));
    assert!(setting_on(&thinking, true));
    assert!(!setting_on(&thinking.on(false), true));
}

#[test]
fn the_menu_meets_the_trigger_at_the_asked_corner() {
    assert!(matches!(menu_anchor(false, false), Anchor::TopLeft));
    assert!(matches!(menu_anchor(false, true), Anchor::TopRight));
    assert!(matches!(menu_anchor(true, false), Anchor::BottomLeft));
    assert!(matches!(menu_anchor(true, true), Anchor::BottomRight));
}
