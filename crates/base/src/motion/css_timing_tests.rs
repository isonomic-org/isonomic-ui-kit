use super::{
    Easing, IterationCount, LinearStop, MotionPhase, PlaybackDirection, SignedDuration,
    StepPosition, Timing,
};
use std::{num::NonZeroU32, sync::Arc, time::Duration};

#[test]
fn css_keyword_easing_matches_published_reference_samples() {
    for (easing, samples) in [
        (Easing::Ease, [(0.2, 0.295), (0.5, 0.802), (0.8, 0.976)]),
        (Easing::EaseIn, [(0.2, 0.062), (0.5, 0.315), (0.8, 0.692)]),
        (Easing::EaseOut, [(0.2, 0.308), (0.5, 0.685), (0.8, 0.938)]),
        (Easing::EaseInOut, [(0.2, 0.082), (0.5, 0.5), (0.8, 0.918)]),
    ] {
        for (progress, expected) in samples {
            let actual = easing.sample(progress);
            assert!(
                (actual - expected).abs() < 0.002,
                "{easing:?}({progress}) = {actual}, expected {expected}"
            );
        }
    }
}

#[test]
fn cubic_bezier_easing_keeps_anticipation_and_overshoot() {
    let anticipate = Easing::cubic_bezier(1.0, -0.4, 0.35, 0.95).unwrap();
    let overshoot = Easing::cubic_bezier(0.175, 0.885, 0.32, 1.275).unwrap();

    assert!(anticipate.sample(0.2) < 0.0);
    assert!(overshoot.sample(0.8) > 1.0);
    for easing in [anticipate, overshoot] {
        assert_eq!(easing.sample(-1.0), 0.0);
        assert_eq!(easing.sample(2.0), 1.0);
    }
}

#[test]
fn step_easing_observes_css_jump_positions() {
    let start = Easing::steps(4, StepPosition::JumpStart).unwrap();
    let end = Easing::steps(4, StepPosition::JumpEnd).unwrap();

    assert_eq!(start.sample(0.0), 0.25);
    assert_eq!(start.sample(0.24), 0.25);
    assert_eq!(start.sample(0.25), 0.5);
    assert_eq!(end.sample(0.0), 0.0);
    assert_eq!(end.sample(0.24), 0.0);
    assert_eq!(end.sample(0.25), 0.25);
    assert!(Easing::steps(0, StepPosition::JumpEnd).is_err());

    let none = Easing::steps(4, StepPosition::JumpNone).unwrap();
    let both = Easing::steps(4, StepPosition::JumpBoth).unwrap();
    assert_eq!(none.sample(0.0), 0.0);
    assert!((none.sample(0.5) - 2.0 / 3.0).abs() < f32::EPSILON);
    assert_eq!(none.sample(1.0), 1.0);
    assert_eq!(both.sample(0.0), 0.2);
    assert_eq!(both.sample(1.0), 1.0);
    assert!(Easing::steps(1, StepPosition::JumpNone).is_err());
}

#[test]
fn linear_stops_fill_omitted_positions_before_sampling() {
    let easing = Easing::linear_stops([
        LinearStop::at(0.0, 0.0),
        LinearStop::new(0.2),
        LinearStop::new(0.8),
        LinearStop::at(1.0, 1.0),
    ])
    .unwrap();

    assert!((easing.sample(1.0 / 3.0) - 0.2).abs() < 1e-6);
    assert!((easing.sample(0.5) - 0.5).abs() < 1e-6);
    assert!(Easing::linear_stops([LinearStop::at(0.0, 0.8), LinearStop::at(1.0, 0.2)]).is_err());
}

#[test]
fn curves_built_without_stops_or_jumps_sample_linearly() {
    // Both are rejected by the constructors, but the variants are public.
    let no_stops = Easing::LinearStops(Arc::from([]));
    let no_jumps = Easing::Steps {
        count: NonZeroU32::MIN,
        position: StepPosition::JumpNone,
    };

    for (progress, expected) in [(-1.0, 0.0), (0.25, 0.25), (2.0, 1.0)] {
        assert_eq!(
            no_stops.sample(progress),
            expected,
            "no stops at {progress}"
        );
        assert_eq!(
            no_jumps.sample(progress),
            expected,
            "no jumps at {progress}"
        );
    }
}

#[test]
fn negative_delay_starts_inside_the_active_interval() {
    let timing = Timing::new(Duration::from_millis(100))
        .delay(SignedDuration::negative(Duration::from_millis(25)));
    let sample = timing.sample(Duration::ZERO);

    assert_eq!(sample.phase, MotionPhase::Active);
    assert!((sample.directed_progress - 0.25).abs() < f32::EPSILON);
    assert!(sample.active);
    assert!(!sample.finished);
}

#[test]
fn alternate_direction_reverses_odd_iterations() {
    let timing = Timing::new(Duration::from_millis(100))
        .iterations(IterationCount::Finite(2))
        .direction(PlaybackDirection::Alternate)
        .ease(Easing::Linear);

    let first = timing.sample(Duration::from_millis(25));
    let second = timing.sample(Duration::from_millis(125));
    let finished = timing.sample(Duration::from_millis(200));

    assert_eq!(first.iteration, 0);
    assert_eq!(first.directed_progress, 0.25);
    assert_eq!(second.iteration, 1);
    assert_eq!(second.directed_progress, 0.75);
    assert_eq!(finished.phase, MotionPhase::After);
    assert_eq!(finished.directed_progress, 0.0);
    assert!(finished.finished);
}
