use super::*;
use PermissionScope::{Always, Chat, Once, Timed};

#[test]
fn destructive_actions_are_never_offered_for_good() {
    let all = [Once, Timed, Always];
    assert_eq!(offered_scopes(&all, PermissionRisk::Risky), all);
    assert_eq!(
        offered_scopes(&all, PermissionRisk::Destructive),
        [Once, Timed]
    );
}

#[test]
fn this_chat_is_offered_beside_the_others_and_for_good_never_when_destructive() {
    let all = [Once, Chat, Timed, Always];
    assert_eq!(offered_scopes(&all, PermissionRisk::Safe), all);
    assert_eq!(offered_scopes(&all, PermissionRisk::Risky), all);
    assert_eq!(
        offered_scopes(&all, PermissionRisk::Destructive),
        [Once, Chat, Timed]
    );
    assert_eq!(offered_scopes(&[Once], PermissionRisk::Destructive), [Once]);
    assert_eq!(
        offered_scopes(&[Always], PermissionRisk::Destructive),
        [] as [PermissionScope; 0]
    );
}

#[test]
fn the_default_choices_hold_this_chat_and_never_for_good_when_destructive() {
    let prompt = PermissionPrompt::new("p", "assistant", "run a command");
    assert_eq!(prompt.scopes, [Once, Chat, Timed, Always]);
    let destructive = prompt.risk(PermissionRisk::Destructive);
    assert!(!offered_scopes(&destructive.scopes, destructive.risk).contains(&Always));
}

#[test]
fn the_allow_key_is_deliberate_for_risky_and_destructive_prompts() {
    assert!(!is_deliberate(None, PermissionRisk::Safe));
    assert!(is_deliberate(None, PermissionRisk::Risky));
    assert!(is_deliberate(None, PermissionRisk::Destructive));
    assert!(is_deliberate(Some(true), PermissionRisk::Safe));
    assert!(!is_deliberate(Some(false), PermissionRisk::Destructive));
}

fn press(key: &str, modified: bool, secondary: bool, on_prompt: bool) -> PromptKey<'_> {
    PromptKey {
        key,
        modified,
        secondary,
        on_prompt,
    }
}

#[test]
fn with_a_deliberate_key_plain_enter_does_nothing_and_escape_denies() {
    let scopes = [Once, Chat, Timed];
    let outcome = |p| key_outcome(p, true, &scopes, Once);
    assert_eq!(
        outcome(press("enter", false, false, true)),
        KeyOutcome::Swallow
    );
    assert_eq!(
        outcome(press("enter", false, false, false)),
        KeyOutcome::Pass
    );
    assert_eq!(
        outcome(press("escape", false, false, true)),
        KeyOutcome::Deny
    );
    assert_eq!(
        outcome(press("escape", false, false, false)),
        KeyOutcome::Deny
    );
    assert_eq!(outcome(press("enter", true, true, true)), KeyOutcome::Allow);
    assert_eq!(
        outcome(press("enter", true, true, false)),
        KeyOutcome::Allow
    );
    // Shift or Alt with Enter is not the allow key.
    assert_eq!(outcome(press("enter", true, false, true)), KeyOutcome::Pass);
    assert_eq!(
        outcome(press("right", false, false, true)),
        KeyOutcome::Pick(Chat)
    );
    assert_eq!(outcome(press("a", false, false, true)), KeyOutcome::Pass);
}

#[test]
fn without_a_deliberate_key_plain_enter_allows_on_the_prompt_only() {
    let scopes = [Once, Chat, Timed, Always];
    let outcome = |p| key_outcome(p, false, &scopes, Chat);
    assert_eq!(
        outcome(press("enter", false, false, true)),
        KeyOutcome::Allow
    );
    assert_eq!(
        outcome(press("enter", false, false, false)),
        KeyOutcome::Pass
    );
    assert_eq!(
        outcome(press("enter", true, true, false)),
        KeyOutcome::Allow
    );
    assert_eq!(
        outcome(press("escape", false, false, true)),
        KeyOutcome::Deny
    );
    assert_eq!(
        outcome(press("escape", true, false, true)),
        KeyOutcome::Pass
    );
    assert_eq!(
        outcome(press("left", false, false, true)),
        KeyOutcome::Pick(Once)
    );
    assert_eq!(
        outcome(press("right", false, false, true)),
        KeyOutcome::Pick(Timed)
    );
}

#[test]
fn no_plain_key_allows_a_deliberate_prompt() {
    let scopes = [Once, Chat, Timed];
    for key in [
        "enter", "space", "a", "y", "tab", "right", "left", "up", "down",
    ] {
        for on_prompt in [true, false] {
            assert_ne!(
                key_outcome(press(key, false, false, on_prompt), true, &scopes, Once),
                KeyOutcome::Allow,
                "{key} allowed"
            );
        }
    }
}

#[test]
fn preview_keys_scroll_by_a_line_or_a_page() {
    let height = px(240.);
    assert_eq!(preview_scroll("down", height), Some(px(36.)));
    assert_eq!(preview_scroll("up", height), Some(px(-36.)));
    assert_eq!(preview_scroll("pagedown", height), Some(px(204.)));
    assert_eq!(preview_scroll("pageup", height), Some(px(-204.)));
    assert!(preview_scroll("home", height).is_some_and(|d| d < px(0.)));
    assert!(preview_scroll("end", height).is_some_and(|d| d > px(0.)));
    assert_eq!(preview_scroll("pagedown", px(10.)), Some(px(36.)));
    assert_eq!(preview_scroll("enter", height), None);
}

#[test]
fn a_preview_hides_nothing_once_it_fits_or_is_scrolled_to_its_end() {
    // Not laid out yet, or no taller than its box.
    assert!(!unseen_below(px(0.), px(0.)));
    assert!(!unseen_below(px(0.), px(0.5)));
    // Taller, at the top and part way down.
    assert!(unseen_below(px(0.), px(300.)));
    assert!(unseen_below(px(-150.), px(300.)));
    // At its end, give or take rounding.
    assert!(!unseen_below(px(-299.5), px(300.)));
    assert!(!unseen_below(px(-300.), px(300.)));
}

#[test]
fn counts_group_thousands() {
    assert_eq!(group_thousands(7), "7");
    assert_eq!(group_thousands(999), "999");
    assert_eq!(group_thousands(2000), "2,000");
    assert_eq!(group_thousands(1_234_567), "1,234,567");
}

#[test]
fn a_timed_right_holds_until_it_runs_out() {
    let at = Instant::now();
    let hour = Duration::from_secs(3600);
    let timed = PermissionDecision {
        allow: true,
        scope: Timed,
        at,
        until: Some(at + hour),
    };
    assert!(timed.permits(at + hour / 2));
    assert!(!timed.permits(at + hour));
    let denied = PermissionDecision {
        allow: false,
        scope: Once,
        at,
        until: None,
    };
    assert!(!denied.permits(at));
}

#[test]
fn durations_read_in_words() {
    assert_eq!(duration_words(Duration::from_secs(60)), "1 minute");
    assert_eq!(duration_words(Duration::from_secs(45 * 60)), "45 minutes");
    assert_eq!(duration_words(Duration::from_secs(3600)), "1 hour");
    assert_eq!(duration_words(Duration::from_secs(2 * 3600)), "2 hours");
    assert_eq!(duration_words(Duration::from_secs(90 * 60)), "1 h 30 min");
}

#[test]
fn the_time_left_reads_in_the_right_unit() {
    assert_eq!(time_left(Duration::from_secs(42)), "42 s left");
    assert_eq!(time_left(Duration::from_secs(13 * 60 + 5)), "13 min left");
    assert_eq!(time_left(Duration::from_secs(3600 + 120)), "1 h 2 min left");
}

#[test]
fn arrows_pick_how_long_and_stop_at_the_ends() {
    let scopes = [Once, Timed, Always];
    assert_eq!(step_scope(&scopes, Once, "right"), Some(Timed));
    assert_eq!(step_scope(&scopes, Always, "right"), Some(Always));
    assert_eq!(step_scope(&scopes, Once, "left"), Some(Once));
    assert_eq!(step_scope(&scopes, Once, "end"), Some(Always));
    assert_eq!(step_scope(&scopes, Always, "home"), Some(Once));
    assert_eq!(step_scope(&scopes, Once, "up"), None);
    assert_eq!(step_scope(&[Once], Timed, "right"), None);
}

#[test]
fn initials_take_two_words() {
    assert_eq!(initials("ops assistant"), "OA");
    assert_eq!(initials("Bookkeeper"), "B");
    assert_eq!(initials("  "), "");
}
