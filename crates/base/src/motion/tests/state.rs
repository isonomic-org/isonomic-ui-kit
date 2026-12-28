use super::*;

impl StatusFixture {
    pub(super) fn open(cx: &mut TestAppContext, policy: Transition) -> Self {
        let target = Rc::new(Cell::new(0.0));
        let samples = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.), px(100.)), {
            let target = target.clone();
            let samples = samples.clone();
            move |_, _| StatusView {
                target,
                policy,
                samples,
            }
        });
        cx.run_until_parked();
        Self {
            window,
            target,
            samples,
        }
    }
}

impl Persistent {
    pub(super) fn open(
        cx: &mut TestAppContext,
        policy: Transition,
    ) -> (Self, &mut VisualTestContext) {
        let sampled = Rc::new(Cell::new(None));
        let (view, cx) = cx.add_window_view(|_, _| PersistentTransitionView {
            state: TransitionState::default(),
            policy,
            mounted: true,
            target: 0.,
            sampled: sampled.clone(),
        });
        (Self { view, sampled }, cx)
    }
}

impl PresenceFixture {
    pub(super) fn open(cx: &mut TestAppContext, initially_present: bool) -> Self {
        let present = Rc::new(Cell::new(initially_present));
        let samples = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.), px(100.)), {
            let present = present.clone();
            let samples = samples.clone();
            move |_, _| PresenceView { present, samples }
        });
        cx.run_until_parked();
        Self {
            window,
            present,
            samples,
        }
    }
}

impl SequenceFixture {
    pub(super) fn open(cx: &mut TestAppContext, steps: Vec<SequenceStep<f32>>) -> Self {
        let steps = Rc::new(RefCell::new(steps));
        let samples = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.), px(100.)), {
            let steps = steps.clone();
            let samples = samples.clone();
            move |_, _| SequenceView { steps, samples }
        });
        cx.run_until_parked();
        Self {
            window,
            steps,
            samples,
        }
    }

    pub(super) fn linear(millis: u64) -> Transition {
        Transition::new(Duration::from_millis(millis)).ease(|t| t)
    }

    pub(super) fn last(&self) -> SequenceSample<f32> {
        *self.samples.borrow().last().unwrap()
    }

    pub(super) fn advance(&self, cx: &mut TestAppContext, millis: u64) -> SequenceSample<f32> {
        cx.executor().advance_clock(Duration::from_millis(millis));
        self.render(cx)
    }

    pub(super) fn pending_frame(&self, cx: &mut TestAppContext) -> usize {
        self.window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap()
    }
}

impl Fixture {
    pub(super) fn open(cx: &mut TestAppContext, duration: Duration) -> Self {
        let target = Rc::new(Cell::new(0.0));
        let samples = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.), px(100.)), {
            let target = target.clone();
            let samples = samples.clone();
            move |_, _| TestView {
                target,
                duration,
                samples,
            }
        });
        cx.run_until_parked();
        Self {
            window,
            target,
            samples,
        }
    }

    pub(super) fn pending_frame(&self, cx: &mut TestAppContext) -> usize {
        self.window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap()
    }
}

impl SpringFixture {
    pub(super) fn open(cx: &mut TestAppContext, policy: Spring) -> Self {
        let target = Rc::new(Cell::new(0.0));
        let policy = Rc::new(Cell::new(policy));
        let samples = Rc::new(RefCell::new(Vec::new()));
        let window = cx.open_window(size(px(100.), px(100.)), {
            let target = target.clone();
            let policy = policy.clone();
            let samples = samples.clone();
            move |_, _| SpringView {
                target,
                policy,
                samples,
            }
        });
        cx.run_until_parked();
        Self {
            window,
            target,
            policy,
            samples,
        }
    }

    pub(super) fn advance(&self, cx: &mut TestAppContext, millis: u64, target: f32) -> f32 {
        cx.executor().advance_clock(Duration::from_millis(millis));
        self.render(cx, target)
    }

    pub(super) fn pending_frame(&self, cx: &mut TestAppContext) -> usize {
        self.window
            .update(cx, |_, window, cx| window.simulate_next_frame(cx))
            .unwrap()
    }
}
