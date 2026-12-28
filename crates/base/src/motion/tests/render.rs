use super::*;

impl Render for StatusView {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        self.samples.borrow_mut().push(transition_with_status(
            ("status-test", "value"),
            self.target.get(),
            self.policy.clone(),
            window,
            cx,
        ));
        Empty
    }
}

impl StatusFixture {
    pub(super) fn render(&self, cx: &mut TestAppContext, target: f32) -> MotionValue<f32> {
        self.target.set(target);
        self.window
            .update(cx, |_, window, _| window.refresh())
            .unwrap();
        cx.run_until_parked();
        *self.samples.borrow().last().unwrap()
    }
}

impl Render for PairView {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let keyed = transition_with_status(
            ("pair-test", "value"),
            self.target,
            self.policy.clone(),
            window,
            cx,
        );
        let owned = self
            .state
            .sample(self.target, self.policy.clone(), window, cx);
        self.samples.borrow_mut().push((keyed, owned));
        Empty
    }
}

impl Render for PersistentTransitionView {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        if self.mounted {
            self.sampled.set(Some(self.state.sample(
                self.target,
                self.policy.clone(),
                window,
                cx,
            )));
        }
        Empty
    }
}

impl Persistent {
    /// Draws once with `update` applied, returning the sample (if mounted)
    /// and how many animation frames that draw requested.
    pub(super) fn draw(
        &self,
        cx: &mut VisualTestContext,
        update: impl FnOnce(&mut PersistentTransitionView),
    ) -> (Option<MotionValue<f32>>, usize) {
        self.sampled.set(None);
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            self.view.update(cx, |view, _| update(view));
            window.refresh();
            window.draw(cx).clear(cx);
            (self.sampled.get(), window.simulate_next_frame(cx))
        })
    }
}

impl Render for KeyframeView {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        self.samples.borrow_mut().push(animate_keyframes(
            "keyframe-test",
            &self.track,
            self.timing.clone(),
            window,
            cx,
        ));
        Empty
    }
}

impl Render for PresenceView {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        self.samples.borrow_mut().push(
            Presence::new("presence-test", self.present.get())
                .transition(Transition::new(Duration::from_millis(100)).ease(|t| t))
                .sample(window, cx),
        );
        Empty
    }
}

impl PresenceFixture {
    pub(super) fn render(&self, cx: &mut TestAppContext, present: bool) -> PresenceSample {
        self.present.set(present);
        self.window
            .update(cx, |_, window, _| window.refresh())
            .unwrap();
        cx.run_until_parked();
        *self.samples.borrow().last().unwrap()
    }
}

impl Render for SequenceView {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        self.samples.borrow_mut().push(
            Sequence::new("sequence-test", 0.0)
                .with_steps(self.steps.borrow().iter().cloned())
                .sample(window, cx),
        );
        Empty
    }
}

impl SequenceFixture {
    pub(super) fn render(&self, cx: &mut TestAppContext) -> SequenceSample<f32> {
        self.window
            .update(cx, |_, window, _| window.refresh())
            .unwrap();
        cx.run_until_parked();
        self.last()
    }
}

impl Render for SingleStepView {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let policy = Transition::new(Duration::from_millis(100))
            .delay(Duration::from_millis(20))
            .easing(Easing::EaseInOut);
        // A plain transition adopts its first target where a sequence
        // plays from `from` at once, so the transition is primed at 0.0
        // and both leave for 10.0 on the frame that arms the view.
        if !self.armed.get() {
            transition_with_status("plain", 0.0, policy, window, cx);
            return Empty;
        }
        let sequence = Sequence::new("single-step", 0.0)
            .with_step(10.0, policy.clone())
            .sample(window, cx);
        let plain = transition_with_status("plain", 10.0, policy, window, cx);
        self.samples.borrow_mut().push((sequence, plain));
        Empty
    }
}

impl Render for TestView {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        self.samples.borrow_mut().push(transition(
            ("test", "value"),
            self.target.get(),
            Transition::new(self.duration).ease(|t| t),
            window,
            cx,
        ));
        Empty
    }
}

impl Render for DelayedView {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        self.samples.borrow_mut().push(transition(
            ("delayed-test", "value"),
            self.target.get(),
            Transition::new(Duration::from_millis(100))
                .delay(Duration::from_millis(50))
                .ease(|t| t),
            window,
            cx,
        ));
        Empty
    }
}

impl Fixture {
    pub(super) fn render(&self, cx: &mut TestAppContext, target: f32) -> f32 {
        self.target.set(target);
        self.window
            .update(cx, |_, window, _| window.refresh())
            .unwrap();
        cx.run_until_parked();
        *self.samples.borrow().last().unwrap()
    }
}

impl Render for SpringView {
    fn render(&mut self, window: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        self.samples.borrow_mut().push(spring(
            ("spring-test", "value"),
            self.target.get(),
            self.policy.get(),
            window,
            cx,
        ));
        Empty
    }
}

impl SpringFixture {
    pub(super) fn render(&self, cx: &mut TestAppContext, target: f32) -> f32 {
        self.target.set(target);
        self.window
            .update(cx, |_, window, _| window.refresh())
            .unwrap();
        cx.run_until_parked();
        *self.samples.borrow().last().unwrap()
    }
}
