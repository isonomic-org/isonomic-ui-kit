use super::{
    Discrete, Easing, Interpolate as _, Keyframe, KeyframeError, Keyframes, MotionTransform,
    Stagger, StaggerOrigin,
};
use gpui::{Bounds, Point, Size, point, px, size};
use std::time::Duration;

#[test]
fn keyframes_validate_offsets_and_sample_each_segments_easing() {
    assert!(matches!(
        Keyframes::try_new([Keyframe::new(0.2, 0.0_f32), Keyframe::new(1.0, 1.0_f32),]),
        Err(KeyframeError::MissingEndpoint)
    ));
    assert!(matches!(
        Keyframes::try_new([
            Keyframe::new(0.0, 0.0_f32),
            Keyframe::new(0.8, 1.0_f32),
            Keyframe::new(0.7, 2.0_f32),
            Keyframe::new(1.0, 3.0_f32),
        ]),
        Err(KeyframeError::OffsetsNotMonotonic)
    ));

    let track = Keyframes::try_new([
        Keyframe::new(0.0, 0.0_f32).ease(Easing::steps(2, super::StepPosition::JumpEnd).unwrap()),
        Keyframe::new(0.5, 10.0_f32).ease(Easing::Linear),
        Keyframe::new(1.0, 20.0_f32),
    ])
    .unwrap();

    assert_eq!(track.sample(0.2), 0.0);
    assert_eq!(track.sample(0.3), 5.0);
    assert_eq!(track.sample(0.75), 15.0);
    assert_eq!(track.sample(1.0), 20.0);
}

#[test]
fn discrete_values_switch_only_at_the_requested_progress() {
    let value = Discrete::new("old", "new").switch_at(0.75).unwrap();
    assert_eq!(value.sample(0.749), "old");
    assert_eq!(value.sample(0.75), "new");
    assert!(Discrete::new(0, 1).switch_at(f32::NAN).is_err());
}

#[test]
fn stagger_origins_produce_stable_delays_without_allocating_a_schedule() {
    let interval = Duration::from_millis(20);
    let first = Stagger::new(interval, StaggerOrigin::First);
    let last = Stagger::new(interval, StaggerOrigin::Last);
    let center = Stagger::new(interval, StaggerOrigin::Center);

    assert_eq!(first.delay(3, 5), Duration::from_millis(60));
    assert_eq!(last.delay(3, 5), Duration::from_millis(20));
    assert_eq!(center.delay(2, 5), Duration::ZERO);
    assert_eq!(center.delay(0, 5), Duration::from_millis(40));
    assert_eq!(first.delay(7, 0), Duration::ZERO);
}

#[test]
fn common_gpui_geometry_interpolates_channel_by_channel() {
    let from_size = size(px(10.0), px(20.0));
    let to_size = size(px(30.0), px(60.0));
    assert_eq!(
        from_size.interpolate(&to_size, 0.25),
        size(px(15.0), px(30.0))
    );

    let from = Bounds::new(point(px(0.0), px(10.0)), from_size);
    let to = Bounds::new(point(px(40.0), px(50.0)), to_size);
    assert_eq!(
        from.interpolate(&to, 0.5),
        Bounds::new(point(px(20.0), px(30.0)), size(px(20.0), px(40.0)))
    );

    let _: Point<gpui::Pixels> = from.origin;
    let _: Size<gpui::Pixels> = from.size;

    let transform = MotionTransform::identity().interpolate(
        &MotionTransform {
            translation: point(px(20.0), px(40.0)),
            scale: point(2.0, 0.5),
            rotation_radians: std::f32::consts::PI,
            opacity: 0.0,
        },
        0.5,
    );
    assert_eq!(transform.translation, point(px(10.0), px(20.0)));
    assert_eq!(transform.scale, point(1.5, 0.75));
    assert_eq!(transform.rotation_radians, std::f32::consts::FRAC_PI_2);
    assert_eq!(transform.opacity, 0.5);
}
