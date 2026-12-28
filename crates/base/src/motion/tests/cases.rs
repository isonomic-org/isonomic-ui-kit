use super::*;

#[gpui::test]
fn status_transition_reports_delay_running_and_finished(cx: &mut TestAppContext) {
    let fixture = StatusFixture::open(
        cx,
        Transition::new(Duration::from_millis(100)).delay(Duration::from_millis(20)),
    );
    assert_eq!(fixture.render(cx, 1.0).status, MotionStatus::Delayed);

    cx.executor().advance_clock(Duration::from_millis(20));
    assert_eq!(fixture.render(cx, 1.0).status, MotionStatus::Running);
    cx.executor().advance_clock(Duration::from_millis(100));
    assert_eq!(fixture.render(cx, 1.0).status, MotionStatus::Finished);
}

#[gpui::test]
fn negative_delay_samples_a_target_change_inside_its_interval(cx: &mut TestAppContext) {
    let fixture = StatusFixture::open(
        cx,
        Transition::new(Duration::from_millis(100))
            .delay(SignedDuration::negative(Duration::from_millis(25)))
            .ease(|t| t),
    );
    let sample = fixture.render(cx, 1.0);
    assert_eq!(sample.status, MotionStatus::Running);
    assert_eq!(sample.value, 0.25);
}

#[gpui::test]
fn a_direct_reversal_shortens_the_return_transition(cx: &mut TestAppContext) {
    let fixture = StatusFixture::open(cx, Transition::new(Duration::from_millis(100)).ease(|t| t));
    assert_eq!(fixture.render(cx, 1.0).value, 0.0);
    cx.executor().advance_clock(Duration::from_millis(50));
    assert_eq!(fixture.render(cx, 0.0).value, 0.5);
    cx.executor().advance_clock(Duration::from_millis(25));
    assert_eq!(fixture.render(cx, 0.0).value, 0.25);
}

#[gpui::test]
fn repeated_reversals_keep_the_logical_start(cx: &mut TestAppContext) {
    let fixture = StatusFixture::open(cx, Transition::new(Duration::from_millis(1000)).ease(|t| t));
    fixture.render(cx, 1.0);
    cx.executor().advance_clock(Duration::from_millis(400));
    assert!((fixture.render(cx, 0.0).value - 0.4).abs() < 1e-6);
    cx.executor().advance_clock(Duration::from_millis(100));
    assert!((fixture.render(cx, 1.0).value - 0.3).abs() < 1e-6);
    cx.executor().advance_clock(Duration::from_millis(100));
    assert!((fixture.render(cx, 0.0).value - 0.4).abs() < 1e-6);
    cx.executor().advance_clock(Duration::from_millis(401));
    assert_eq!(fixture.render(cx, 0.0).status, MotionStatus::Finished);
    assert_eq!(fixture.render(cx, 0.0).value, 0.0);
    fixture.render(cx, 1.0);
    cx.executor().advance_clock(Duration::from_millis(500));
    assert!((fixture.render(cx, 1.0).value - 0.5).abs() < 1e-6);
}

#[gpui::test]
fn reversal_scales_negative_delay(cx: &mut TestAppContext) {
    let fixture = StatusFixture::open(
        cx,
        Transition::new(Duration::from_millis(1000))
            .delay(SignedDuration::negative(Duration::from_millis(200)))
            .ease(|t| t),
    );
    assert_eq!(fixture.render(cx, 1.0).value, 0.2);
    cx.executor().advance_clock(Duration::from_millis(200));
    // At 0.4, reverse with duration 400ms and delay -80ms.
    assert!((fixture.render(cx, 0.0).value - 0.32).abs() < 1e-6);
    cx.executor().advance_clock(Duration::from_millis(321));
    assert_eq!(fixture.render(cx, 0.0).status, MotionStatus::Finished);
}

#[gpui::test]
fn reversal_uses_absolute_shortening_for_anticipation(cx: &mut TestAppContext) {
    let fixture = StatusFixture::open(
        cx,
        Transition::new(Duration::from_millis(1000)).ease(|t| if t < 0.5 { -t } else { t }),
    );
    fixture.render(cx, 1.0);
    cx.executor().advance_clock(Duration::from_millis(250));
    assert_eq!(fixture.render(cx, 0.0).status, MotionStatus::Running);
    cx.executor().advance_clock(Duration::from_millis(250));
    assert_eq!(fixture.render(cx, 0.0).status, MotionStatus::Finished);
}

#[gpui::test]
fn non_reversing_retarget_uses_full_duration(cx: &mut TestAppContext) {
    let fixture = StatusFixture::open(cx, Transition::new(Duration::from_millis(1000)).ease(|t| t));
    fixture.render(cx, 1.0);
    cx.executor().advance_clock(Duration::from_millis(400));
    fixture.render(cx, 0.0);
    cx.executor().advance_clock(Duration::from_millis(100));
    fixture.render(cx, 2.0);
    cx.executor().advance_clock(Duration::from_millis(500));
    assert!((fixture.render(cx, 2.0).value - 1.15).abs() < 1e-6);
}

#[gpui::test]
fn active_policy_is_retained_until_retarget(cx: &mut TestAppContext) {
    let fixture = StatusFixture::open(cx, Transition::new(Duration::from_millis(1000)).ease(|t| t));
    fixture.render(cx, 1.0);
    cx.executor().advance_clock(Duration::from_millis(400));
    fixture
        .window
        .update(cx, |view, _, _| {
            view.policy = Transition::new(Duration::from_millis(1000))
                .ease(|t| t * t)
                .delay(SignedDuration::negative(Duration::from_millis(200)));
        })
        .unwrap();
    assert!((fixture.render(cx, 1.0).value - 0.4).abs() < 1e-6);
    // Old linear sample 0.4; new quadratic curve starts at 0.2^2.
    assert!((fixture.render(cx, 2.0).value - 0.464).abs() < 1e-6);
}

#[gpui::test]
fn reversal_keeps_positive_delay(cx: &mut TestAppContext) {
    let fixture = StatusFixture::open(
        cx,
        Transition::new(Duration::from_millis(1000))
            .delay(Duration::from_millis(200))
            .ease(|t| t),
    );
    fixture.render(cx, 1.0);
    cx.executor().advance_clock(Duration::from_millis(600));
    assert!((fixture.render(cx, 0.0).value - 0.4).abs() < 1e-6);
    cx.executor().advance_clock(Duration::from_millis(100));
    assert_eq!(fixture.render(cx, 0.0).status, MotionStatus::Delayed);
    cx.executor().advance_clock(Duration::from_millis(501));
    assert_eq!(fixture.render(cx, 0.0).status, MotionStatus::Finished);
}

#[gpui::test]
fn transition_state_survives_unmount_and_reverses_on_remount(cx: &mut TestAppContext) {
    let (fixture, cx) = Persistent::open(
        cx,
        Transition::new(Duration::from_millis(100)).easing(Easing::Linear),
    );
    fixture.draw(cx, |view| view.target = 1.);
    cx.executor().advance_clock(Duration::from_millis(40));
    let (sample, _) = fixture.draw(cx, |_| {});
    assert!((sample.unwrap().value - 0.4).abs() < 0.00001);

    let (sample, frames) = fixture.draw(cx, |view| view.mounted = false);
    assert_eq!(sample, None);
    assert_eq!(frames, 0, "an unmounted state requests no frames");

    // The target changes while the element is not rendered; the clock keeps
    // the forward transition, and the reversal starts at the next sample.
    cx.executor().advance_clock(Duration::from_millis(30));
    fixture.draw(cx, |view| view.target = 0.);
    let (sample, frames) = fixture.draw(cx, |view| view.mounted = true);
    let sample = sample.unwrap();
    assert_eq!(sample.status, MotionStatus::Running);
    assert!((sample.value - 0.7).abs() < 0.00001);
    assert!(frames > 0);

    cx.executor().advance_clock(Duration::from_millis(35));
    let (sample, _) = fixture.draw(cx, |_| {});
    assert!(
        (sample.unwrap().value - 0.35).abs() < 0.00001,
        "the 70ms shortened reversal continues after remount"
    );
    cx.executor().advance_clock(Duration::from_millis(35));
    let (sample, frames) = fixture.draw(cx, |_| {});
    assert_eq!(
        sample.unwrap(),
        MotionValue {
            value: 0.,
            status: MotionStatus::Finished
        }
    );
    assert_eq!(frames, 0);
}

#[gpui::test]
fn presence_enters_exits_and_only_unmounts_after_exit(cx: &mut TestAppContext) {
    let fixture = PresenceFixture::open(cx, true);
    let entering = *fixture.samples.borrow().last().unwrap();
    assert_eq!(entering.phase, PresencePhase::Entering);
    assert_eq!(entering.progress, 0.0);
    assert!(entering.should_render());

    cx.executor().advance_clock(Duration::from_millis(100));
    let present = fixture.render(cx, true);
    assert_eq!(present.phase, PresencePhase::Present);
    assert_eq!(present.progress, 1.0);

    let exiting = fixture.render(cx, false);
    assert_eq!(exiting.phase, PresencePhase::Exiting);
    assert_eq!(exiting.progress, 1.0);
    assert!(exiting.should_render());

    cx.executor().advance_clock(Duration::from_millis(100));
    let absent = fixture.render(cx, false);
    assert_eq!(absent.phase, PresencePhase::Absent);
    assert_eq!(absent.progress, 0.0);
    assert!(!absent.should_render());
}

#[gpui::test]
fn presence_reentry_reverses_from_the_exit_sample(cx: &mut TestAppContext) {
    let fixture = PresenceFixture::open(cx, true);
    cx.executor().advance_clock(Duration::from_millis(100));
    fixture.render(cx, true);
    fixture.render(cx, false);
    cx.executor().advance_clock(Duration::from_millis(40));
    let reentering = fixture.render(cx, true);

    assert_eq!(reentering.phase, PresencePhase::Entering);
    assert_eq!(reentering.progress, 0.6);
}

#[gpui::test]
fn sequence_steps_advance_in_order_at_their_boundaries(cx: &mut TestAppContext) {
    let fixture = SequenceFixture::open(
        cx,
        vec![
            SequenceStep::new(10.0, SequenceFixture::linear(100)),
            SequenceStep::new(
                20.0,
                SequenceFixture::linear(100).delay(Duration::from_millis(50)),
            ),
        ],
    );
    assert_sample(fixture.last(), 0.0, 0, MotionStatus::Running);
    assert_sample(fixture.advance(cx, 50), 5.0, 0, MotionStatus::Running);

    // The first step ends and the second begins within one frame; nothing
    // reports the first step as finished in between.
    assert_sample(fixture.advance(cx, 50), 10.0, 1, MotionStatus::Delayed);
    assert_sample(fixture.advance(cx, 50), 10.0, 1, MotionStatus::Running);
    assert_sample(fixture.advance(cx, 50), 15.0, 1, MotionStatus::Running);
    assert_sample(fixture.advance(cx, 50), 20.0, 1, MotionStatus::Finished);
}

#[gpui::test]
fn a_changed_step_target_restarts_the_sequence_from_the_sampled_value(cx: &mut TestAppContext) {
    let fixture = SequenceFixture::open(
        cx,
        vec![
            SequenceStep::new(10.0, SequenceFixture::linear(100)),
            SequenceStep::new(20.0, SequenceFixture::linear(100)),
        ],
    );
    fixture.advance(cx, 150);
    assert_sample(fixture.last(), 15.0, 1, MotionStatus::Running);

    *fixture.steps.borrow_mut() = vec![
        SequenceStep::new(10.0, SequenceFixture::linear(100)),
        SequenceStep::new(35.0, SequenceFixture::linear(100)),
    ];
    assert_sample(fixture.render(cx), 15.0, 0, MotionStatus::Running);
    assert_sample(fixture.advance(cx, 50), 12.5, 0, MotionStatus::Running);
    assert_sample(fixture.advance(cx, 100), 22.5, 1, MotionStatus::Running);

    // Fewer steps than the one being played is a different sequence too.
    *fixture.steps.borrow_mut() = vec![SequenceStep::new(0.0, SequenceFixture::linear(100))];
    assert_sample(fixture.render(cx), 22.5, 0, MotionStatus::Running);
    assert_sample(fixture.advance(cx, 100), 0.0, 0, MotionStatus::Finished);
}

#[gpui::test]
fn a_change_to_a_step_not_being_played_does_not_restart_the_sequence(cx: &mut TestAppContext) {
    let fixture = SequenceFixture::open(
        cx,
        vec![
            SequenceStep::new(10.0, SequenceFixture::linear(100)),
            SequenceStep::new(20.0, SequenceFixture::linear(100)),
        ],
    );
    fixture.advance(cx, 50);
    *fixture.steps.borrow_mut() = vec![
        SequenceStep::new(10.0, SequenceFixture::linear(100)),
        SequenceStep::new(30.0, SequenceFixture::linear(100)),
    ];
    assert_sample(fixture.render(cx), 5.0, 0, MotionStatus::Running);
    assert_sample(fixture.advance(cx, 100), 20.0, 1, MotionStatus::Running);
}

#[gpui::test]
fn an_empty_sequence_idles_at_its_starting_value(cx: &mut TestAppContext) {
    let fixture = SequenceFixture::open(cx, Vec::new());
    assert_sample(fixture.last(), 0.0, 0, MotionStatus::Idle);
    assert_eq!(fixture.pending_frame(cx), 0);
}

#[gpui::test]
fn a_zero_duration_target_change_is_immediate(cx: &mut TestAppContext) {
    let fixture = Fixture::open(cx, Duration::ZERO);
    assert_eq!(fixture.render(cx, 1.0), 1.0);
}

#[gpui::test]
fn a_changed_target_transitions_over_time(cx: &mut TestAppContext) {
    let duration = Duration::from_millis(100);
    let fixture = Fixture::open(cx, duration);
    assert_eq!(fixture.render(cx, 10.0), 0.0);

    cx.executor().advance_clock(Duration::from_millis(50));
    assert_eq!(fixture.render(cx, 10.0), 5.0);
}

#[gpui::test]
fn reversing_uses_the_current_sample_and_shortens_the_return(cx: &mut TestAppContext) {
    let duration = Duration::from_millis(100);
    let fixture = Fixture::open(cx, duration);
    assert_eq!(fixture.render(cx, 10.0), 0.0);

    cx.executor().advance_clock(Duration::from_millis(50));
    assert_eq!(fixture.render(cx, 0.0), 5.0);
    cx.executor().advance_clock(Duration::from_millis(25));
    assert_eq!(fixture.render(cx, 0.0), 2.5);
}

#[gpui::test]
fn delay_holds_the_previous_value_before_interpolation(cx: &mut TestAppContext) {
    let target = Rc::new(Cell::new(0.0));
    let samples = Rc::new(RefCell::new(Vec::new()));
    let window = cx.open_window(size(px(100.), px(100.)), {
        let target = target.clone();
        let samples = samples.clone();
        move |_, _| DelayedView { target, samples }
    });
    cx.run_until_parked();

    target.set(10.0);
    window.update(cx, |_, window, _| window.refresh()).unwrap();
    cx.run_until_parked();
    assert_eq!(*samples.borrow().last().unwrap(), 0.0);

    cx.executor().advance_clock(Duration::from_millis(50));
    window.update(cx, |_, window, _| window.refresh()).unwrap();
    cx.run_until_parked();
    assert_eq!(*samples.borrow().last().unwrap(), 0.0);

    cx.executor().advance_clock(Duration::from_millis(50));
    window.update(cx, |_, window, _| window.refresh()).unwrap();
    cx.run_until_parked();
    assert_eq!(*samples.borrow().last().unwrap(), 5.0);
}
