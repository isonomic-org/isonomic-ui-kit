use super::*;

#[gpui::test]
fn effects_opt_in_keeps_timing_under_reduced_motion(cx: &mut TestAppContext) {
    let fixture = StatusFixture::open(
        cx,
        Transition::new(Duration::from_millis(1000))
            .ease(|t| t)
            .reduced_motion(ReducedMotion::Continue),
    );
    fixture.render(cx, 1.0);
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.update(|cx| cx.set_reduce_motion(true));
    assert!((fixture.render(cx, 1.0).value - 0.2).abs() < 1e-6);
    cx.update(|cx| assert!(cx.reduce_motion()));
    cx.executor().advance_clock(Duration::from_millis(800));
    assert_eq!(fixture.render(cx, 1.0).status, MotionStatus::Finished);
    fixture.render(cx, 0.0);
    cx.executor().advance_clock(Duration::from_millis(500));
    assert!((fixture.render(cx, 0.0).value - 0.5).abs() < 1e-6);
    cx.update(|cx| cx.set_reduce_motion(false));
    assert!((fixture.render(cx, 0.0).value - 0.5).abs() < 1e-6);
}

#[gpui::test]
fn current_reduced_motion_policy_and_zero_duration_take_effect(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let fixture = StatusFixture::open(
        cx,
        Transition::new(Duration::from_millis(1000))
            .ease(|t| t)
            .reduced_motion(ReducedMotion::Continue),
    );
    fixture.render(cx, 1.0);
    cx.executor().advance_clock(Duration::from_millis(200));
    fixture
        .window
        .update(cx, |view, _, _| {
            view.policy = view.policy.clone().reduced_motion(ReducedMotion::Finish);
        })
        .unwrap();
    assert_eq!(fixture.render(cx, 1.0).value, 1.0);
    fixture
        .window
        .update(cx, |view, _, _| {
            view.policy = view.policy.clone().reduced_motion(ReducedMotion::Continue);
        })
        .unwrap();
    assert_eq!(fixture.render(cx, 0.0).value, 1.0);
    cx.executor().advance_clock(Duration::from_millis(200));
    assert!((fixture.render(cx, 0.0).value - 0.8).abs() < 1e-6);
    fixture
        .window
        .update(cx, |view, _, _| {
            view.policy = Transition::new(Duration::ZERO).reduced_motion(ReducedMotion::Continue);
        })
        .unwrap();
    assert_eq!(fixture.render(cx, 0.0).value, 0.0);
}

#[gpui::test]
fn transition_state_matches_keyed_transition_retarget_reverse_and_delay(cx: &mut TestAppContext) {
    for policy in [
        Transition::new(Duration::from_millis(100)).easing(Easing::Linear),
        Transition::new(Duration::from_millis(100))
            .easing(Easing::Ease)
            .delay(SignedDuration::negative(Duration::from_millis(10))),
    ] {
        let samples = Rc::new(RefCell::new(Vec::new()));
        let (view, cx) = cx.add_window_view(|_, _| PairView {
            target: 0.,
            policy,
            state: TransitionState::default(),
            samples: samples.clone(),
        });
        for (millis, target) in [(0, 1.), (40, 1.), (0, 0.), (20, 0.), (0, 1.), (100, 1.)] {
            cx.executor().advance_clock(Duration::from_millis(millis));
            cx.update(|window, cx| {
                view.update(cx, |view, _| view.target = target);
                window.refresh();
                window.draw(cx).clear(cx);
            });
            let (expected, actual) = *samples.borrow().last().unwrap();
            assert_eq!(actual.status, expected.status);
            assert!((actual.value - expected.value).abs() < 0.00001);
        }
    }
}

#[gpui::test]
fn transition_state_requests_frames_only_while_delayed_or_running(cx: &mut TestAppContext) {
    let (fixture, cx) = Persistent::open(
        cx,
        Transition::new(Duration::from_millis(100)).delay(Duration::from_millis(20)),
    );
    let (adopted, frames) = fixture.draw(cx, |_| {});
    assert_eq!(adopted.unwrap().status, MotionStatus::Idle);
    assert_eq!(frames, 0, "the first sample adopts its target");

    let (delayed, frames) = fixture.draw(cx, |view| view.target = 1.);
    assert_eq!(delayed.unwrap().status, MotionStatus::Delayed);
    assert!(frames > 0, "a delayed transition requests the next frame");

    cx.executor().advance_clock(Duration::from_millis(70));
    let (running, frames) = fixture.draw(cx, |_| {});
    assert_eq!(running.unwrap().status, MotionStatus::Running);
    assert!(frames > 0, "a running transition requests the next frame");

    cx.executor().advance_clock(Duration::from_millis(50));
    let (finished, frames) = fixture.draw(cx, |_| {});
    assert_eq!(finished.unwrap().status, MotionStatus::Finished);
    assert_eq!(frames, 0, "a settled transition requests no frame");
}

#[gpui::test]
fn keyed_keyframes_follow_timing_and_stop_after_completion(cx: &mut TestAppContext) {
    let samples = Rc::new(RefCell::new(Vec::new()));
    let window = cx.open_window(size(px(100.), px(100.)), {
        let samples = samples.clone();
        move |_, _| KeyframeView {
            track: Keyframes::try_new([Keyframe::new(0.0, 0.0), Keyframe::new(1.0, 10.0)]).unwrap(),
            timing: Timing::new(Duration::from_millis(100)),
            samples,
        }
    });
    cx.run_until_parked();
    assert_eq!(samples.borrow().last().unwrap().value, 0.0);
    assert_eq!(
        samples.borrow().last().unwrap().status,
        MotionStatus::Running
    );

    cx.executor().advance_clock(Duration::from_millis(50));
    assert_eq!(
        window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap(),
        1
    );
    cx.run_until_parked();
    assert_eq!(samples.borrow().last().unwrap().value, 5.0);

    cx.executor().advance_clock(Duration::from_millis(50));
    window.update(cx, |_, window, _| window.refresh()).unwrap();
    cx.run_until_parked();
    assert_eq!(
        samples.borrow().last().unwrap().status,
        MotionStatus::Finished
    );
    window
        .update(cx, |_, window, cx| window.simulate_next_frame(cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap(),
        0
    );
}

#[gpui::test]
fn an_initially_absent_item_stays_unmounted_until_its_first_entry(cx: &mut TestAppContext) {
    let fixture = PresenceFixture::open(cx, false);
    let sample = *fixture.samples.borrow().last().unwrap();
    assert_eq!(sample.phase, PresencePhase::Absent);
    assert_eq!(sample.status, MotionStatus::Finished);
    assert!(!sample.should_render());
    assert_eq!(
        fixture
            .window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap(),
        0
    );

    assert_eq!(fixture.render(cx, true).phase, PresencePhase::Entering);
    cx.executor().advance_clock(Duration::from_millis(50));
    assert_eq!(fixture.render(cx, true).progress, 0.5);
}

#[gpui::test]
fn restoring_motion_does_not_replay_a_finished_presence(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let fixture = PresenceFixture::open(cx, true);
    let present = *fixture.samples.borrow().last().unwrap();
    assert_eq!(present.phase, PresencePhase::Present);
    cx.update(|cx| cx.set_reduce_motion(false));
    assert_eq!(fixture.render(cx, true), present);

    cx.update(|cx| cx.set_reduce_motion(true));
    let absent = fixture.render(cx, false);
    assert_eq!(absent.phase, PresencePhase::Absent);
    cx.update(|cx| cx.set_reduce_motion(false));
    assert_eq!(fixture.render(cx, false), absent);
    assert_eq!(
        fixture
            .window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap(),
        0
    );
}

#[gpui::test]
fn reduced_motion_resolves_presence_without_a_pending_frame(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let fixture = PresenceFixture::open(cx, true);
    assert_eq!(
        fixture.samples.borrow().last().unwrap().phase,
        PresencePhase::Present
    );
    assert_eq!(
        fixture
            .window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap(),
        0
    );
    assert_eq!(fixture.render(cx, false).phase, PresencePhase::Absent);
}

#[gpui::test]
fn a_sequence_starts_its_next_step_where_the_previous_ended_not_at_the_frame(
    cx: &mut TestAppContext,
) {
    let fixture = SequenceFixture::open(
        cx,
        vec![
            SequenceStep::new(10.0, SequenceFixture::linear(100)),
            SequenceStep::new(20.0, SequenceFixture::linear(100)),
        ],
    );
    // One frame at 50 ms, the next at 175 ms: the boundary at 100 ms fell
    // between them, and the second step is sampled as if it started there.
    fixture.advance(cx, 50);
    assert_sample(fixture.advance(cx, 125), 17.5, 1, MotionStatus::Running);
}

#[gpui::test]
fn zero_duration_steps_complete_within_the_frame_that_reaches_them(cx: &mut TestAppContext) {
    let fixture = SequenceFixture::open(
        cx,
        vec![
            SequenceStep::new(5.0, SequenceFixture::linear(0)),
            SequenceStep::new(6.0, SequenceFixture::linear(0)),
            SequenceStep::new(10.0, SequenceFixture::linear(100)),
        ],
    );
    assert_sample(fixture.last(), 6.0, 2, MotionStatus::Running);
    assert_sample(fixture.advance(cx, 50), 8.0, 2, MotionStatus::Running);
}

#[gpui::test]
fn a_sequence_reports_finished_once_and_then_stops_requesting_frames(cx: &mut TestAppContext) {
    let fixture = SequenceFixture::open(
        cx,
        vec![
            SequenceStep::new(10.0, SequenceFixture::linear(100)),
            SequenceStep::new(20.0, SequenceFixture::linear(100)),
        ],
    );
    assert_eq!(fixture.pending_frame(cx), 1);
    cx.run_until_parked();

    cx.executor().advance_clock(Duration::from_millis(100));
    assert_eq!(fixture.pending_frame(cx), 1);
    cx.run_until_parked();
    assert_eq!(fixture.last().status(), MotionStatus::Running);
    assert!(
        fixture
            .samples
            .borrow()
            .iter()
            .all(|sample| !sample.is_finished()),
        "the first step's end must not read as the sequence finishing"
    );

    assert_sample(fixture.advance(cx, 100), 20.0, 1, MotionStatus::Finished);
    fixture.pending_frame(cx);
    cx.run_until_parked();
    assert_eq!(fixture.pending_frame(cx), 0);
    assert_sample(fixture.advance(cx, 1_000), 20.0, 1, MotionStatus::Finished);
}

#[gpui::test]
fn reduced_motion_adopts_a_sequences_last_target_without_requesting_a_frame(
    cx: &mut TestAppContext,
) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let fixture = SequenceFixture::open(
        cx,
        vec![
            SequenceStep::new(10.0, SequenceFixture::linear(100)),
            SequenceStep::new(20.0, SequenceFixture::linear(100)),
        ],
    );
    assert_sample(fixture.last(), 20.0, 1, MotionStatus::Finished);
    assert_eq!(fixture.pending_frame(cx), 0);
}

#[gpui::test]
fn a_single_step_sequence_matches_a_plain_transition(cx: &mut TestAppContext) {
    let armed = Rc::new(Cell::new(false));
    let samples = Rc::new(RefCell::new(Vec::new()));
    let window = cx.open_window(size(px(100.), px(100.)), {
        let armed = armed.clone();
        let samples = samples.clone();
        move |_, _| SingleStepView { armed, samples }
    });
    cx.run_until_parked();
    armed.set(true);
    for millis in [0, 10, 30, 70, 120] {
        cx.executor().advance_clock(Duration::from_millis(millis));
        window.update(cx, |_, window, _| window.refresh()).unwrap();
        cx.run_until_parked();
        let (sequence, plain) = *samples.borrow().last().unwrap();
        assert_eq!(*sequence.value(), plain.value, "value after {millis} ms");
        assert_eq!(sequence.status(), plain.status, "status after {millis} ms");
        assert_eq!(sequence.step(), 0);
    }
}

#[test]
fn transition_ids_accept_element_like_scalars_and_named_channels() {
    assert_eq!(
        TransitionId::from("opacity"),
        TransitionId::from(ElementId::from("opacity"))
    );
    assert_ne!(
        TransitionId::from(("terms", "fill")),
        TransitionId::from(("terms", "mark-opacity"))
    );
    let _: TransitionId = 7usize.into();
    let _: TransitionId = 7i32.into();
}

#[gpui::test]
fn requested_animation_frames_resample_without_manual_refresh(cx: &mut TestAppContext) {
    let duration = Duration::from_millis(100);
    let fixture = Fixture::open(cx, duration);
    assert_eq!(fixture.render(cx, 10.0), 0.0);

    cx.executor().advance_clock(Duration::from_millis(50));
    assert_eq!(fixture.pending_frame(cx), 1);
    cx.run_until_parked();

    assert_eq!(*fixture.samples.borrow().last().unwrap(), 5.0);
}

#[gpui::test]
fn a_completed_transition_stops_requesting_frames(cx: &mut TestAppContext) {
    let duration = Duration::from_millis(100);
    let fixture = Fixture::open(cx, duration);
    fixture.render(cx, 1.0);
    assert_eq!(fixture.pending_frame(cx), 1);

    cx.executor().advance_clock(duration);
    assert_eq!(fixture.render(cx, 1.0), 1.0);
    fixture.pending_frame(cx);
    cx.run_until_parked();
    assert_eq!(fixture.pending_frame(cx), 0);
}

#[gpui::test]
fn reduced_motion_adopts_the_target_without_requesting_a_frame(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let duration = Duration::from_millis(100);
    let fixture = Fixture::open(cx, duration);
    assert_eq!(fixture.render(cx, 1.0), 1.0);
    assert_eq!(fixture.pending_frame(cx), 0);
}

#[gpui::test]
fn a_spring_adopts_its_first_target_immediately(cx: &mut TestAppContext) {
    let fixture = SpringFixture::open(cx, Spring::new(Duration::from_millis(300)));
    assert_eq!(*fixture.samples.borrow().first().unwrap(), 0.0);
}

#[gpui::test]
fn a_spring_travels_toward_its_target_over_time(cx: &mut TestAppContext) {
    let fixture = SpringFixture::open(cx, Spring::new(Duration::from_millis(300)));
    assert_eq!(fixture.render(cx, 1.0), 0.0);

    let early = fixture.advance(cx, 50, 1.0);
    let late = fixture.advance(cx, 50, 1.0);
    assert!(
        0.0 < early && early < late && late < 1.0,
        "expected monotonic approach, got {early} then {late}"
    );
}

#[gpui::test]
fn a_reversed_spring_keeps_its_momentum_before_turning_around(cx: &mut TestAppContext) {
    let fixture = SpringFixture::open(cx, Spring::new(Duration::from_millis(300)));
    fixture.render(cx, 1.0);
    let reversed_at = fixture.advance(cx, 100, 1.0);

    // Retarget mid-flight. A duration-based transition restarts its easing
    // here and moves away from 1.0 on the very next frame.
    assert_eq!(fixture.render(cx, 0.0), reversed_at);

    let next = fixture.advance(cx, 16, 0.0);
    assert!(
        next > reversed_at,
        "expected the spring to carry its velocity past {reversed_at}, got {next}"
    );

    assert_eq!(fixture.advance(cx, 1_000, 0.0), 0.0);
}

#[gpui::test]
fn a_bouncy_spring_overshoots_its_target(cx: &mut TestAppContext) {
    let fixture = SpringFixture::open(
        cx,
        Spring::new(Duration::from_millis(350)).with_damping(0.7),
    );
    fixture.render(cx, 1.0);
    for _ in 0..30 {
        fixture.advance(cx, 16, 1.0);
    }

    let peak = fixture
        .samples
        .borrow()
        .iter()
        .copied()
        .fold(f32::MIN, f32::max);
    assert!(peak > 1.0, "expected an overshoot past 1.0, got {peak}");
}

#[gpui::test]
fn a_settled_spring_stops_requesting_frames(cx: &mut TestAppContext) {
    let fixture = SpringFixture::open(cx, Spring::new(Duration::from_millis(300)));
    fixture.render(cx, 1.0);
    assert_eq!(fixture.pending_frame(cx), 1);

    assert_eq!(fixture.advance(cx, 2_000, 1.0), 1.0);
    fixture.pending_frame(cx);
    cx.run_until_parked();
    assert_eq!(fixture.pending_frame(cx), 0);
}

#[gpui::test]
fn a_spring_that_is_not_travelling_adopts_its_target_on_the_spot(cx: &mut TestAppContext) {
    let travelling = Spring::new(Duration::from_millis(300));
    let fixture = SpringFixture::open(cx, travelling.with_travel(false));

    assert_eq!(fixture.render(cx, 1.0), 1.0);
    assert_eq!(fixture.pending_frame(cx), 0);
    assert_eq!(fixture.advance(cx, 100, 5.0), 5.0);

    // Travel resumes from the value the suspension left behind. A spring
    // that had kept the state it held beforehand would jump back to it here.
    fixture.policy.set(travelling);
    assert_eq!(fixture.render(cx, 6.0), 5.0);
    let next = fixture.advance(cx, 50, 6.0);
    assert!(
        5.0 < next && next < 6.0,
        "expected travel to resume from 5.0, got {next}"
    );
}

#[gpui::test]
fn a_zero_response_spring_resolves_instead_of_dividing_by_its_period(cx: &mut TestAppContext) {
    let fixture = SpringFixture::open(cx, Spring::new(Duration::ZERO));
    assert_eq!(fixture.render(cx, 1.0), 1.0);
    assert_eq!(fixture.pending_frame(cx), 0);
}

#[test]
fn spring_rejects_non_finite_or_negative_physical_parameters() {
    let spring = Spring::new(Duration::from_millis(300));

    assert_eq!(
        spring.try_with_damping(f32::NAN).unwrap_err(),
        SpringError::InvalidDamping
    );
    assert_eq!(
        spring.try_with_damping(-0.1).unwrap_err(),
        SpringError::InvalidDamping
    );
    assert_eq!(
        spring.try_with_epsilon(f32::INFINITY).unwrap_err(),
        SpringError::InvalidEpsilon
    );
    assert_eq!(
        spring.try_with_epsilon(-0.1).unwrap_err(),
        SpringError::InvalidEpsilon
    );
}

#[test]
fn spring_reports_its_unit_specific_settling_tolerance() {
    let normalized = Spring::new(Duration::from_millis(180));
    let pixels = Spring::new(Duration::from_millis(180)).with_epsilon(0.1);

    assert!(normalized.epsilon() < 0.01);
    assert_eq!(pixels.epsilon(), 0.1);
}

#[gpui::test]
fn reduced_motion_adopts_the_spring_target_without_requesting_a_frame(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let fixture = SpringFixture::open(
        cx,
        Spring::new(Duration::from_millis(350)).with_damping(0.7),
    );
    assert_eq!(fixture.render(cx, 1.0), 1.0);
    assert_eq!(fixture.pending_frame(cx), 0);
}
