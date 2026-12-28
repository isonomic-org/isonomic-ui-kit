use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui::{Empty, IntoElement, Render, TestAppContext, VisualTestContext, WindowHandle, px, size};

use super::*;

struct StatusView {
    target: Rc<Cell<f32>>,
    policy: Transition,
    samples: Rc<RefCell<Vec<MotionValue<f32>>>>,
}

struct StatusFixture {
    window: WindowHandle<StatusView>,
    target: Rc<Cell<f32>>,
    samples: Rc<RefCell<Vec<MotionValue<f32>>>>,
}

struct PairView {
    target: f32,
    policy: Transition,
    state: TransitionState<f32>,
    samples: Rc<RefCell<Vec<(MotionValue<f32>, MotionValue<f32>)>>>,
}

struct PersistentTransitionView {
    state: TransitionState<f32>,
    policy: Transition,
    mounted: bool,
    target: f32,
    sampled: Rc<Cell<Option<MotionValue<f32>>>>,
}

struct Persistent {
    view: gpui::Entity<PersistentTransitionView>,
    sampled: Rc<Cell<Option<MotionValue<f32>>>>,
}

struct KeyframeView {
    track: Keyframes<f32>,
    timing: Timing,
    samples: Rc<RefCell<Vec<MotionValue<f32>>>>,
}

struct PresenceView {
    present: Rc<Cell<bool>>,
    samples: Rc<RefCell<Vec<PresenceSample>>>,
}

struct PresenceFixture {
    window: WindowHandle<PresenceView>,
    present: Rc<Cell<bool>>,
    samples: Rc<RefCell<Vec<PresenceSample>>>,
}

struct SequenceView {
    steps: Rc<RefCell<Vec<SequenceStep<f32>>>>,
    samples: Rc<RefCell<Vec<SequenceSample<f32>>>>,
}

struct SequenceFixture {
    window: WindowHandle<SequenceView>,
    steps: Rc<RefCell<Vec<SequenceStep<f32>>>>,
    samples: Rc<RefCell<Vec<SequenceSample<f32>>>>,
}

fn assert_sample(sample: SequenceSample<f32>, value: f32, step: usize, status: MotionStatus) {
    assert_eq!(
        (*sample.value(), sample.step(), sample.status()),
        (value, step, status)
    );
}

struct SingleStepView {
    armed: Rc<Cell<bool>>,
    samples: Rc<RefCell<Vec<(SequenceSample<f32>, MotionValue<f32>)>>>,
}

struct TestView {
    target: Rc<Cell<f32>>,
    duration: Duration,
    samples: Rc<RefCell<Vec<f32>>>,
}

struct DelayedView {
    target: Rc<Cell<f32>>,
    samples: Rc<RefCell<Vec<f32>>>,
}

struct Fixture {
    window: WindowHandle<TestView>,
    target: Rc<Cell<f32>>,
    samples: Rc<RefCell<Vec<f32>>>,
}

struct SpringView {
    target: Rc<Cell<f32>>,
    policy: Rc<Cell<Spring>>,
    samples: Rc<RefCell<Vec<f32>>>,
}

struct SpringFixture {
    window: WindowHandle<SpringView>,
    target: Rc<Cell<f32>>,
    policy: Rc<Cell<Spring>>,
    samples: Rc<RefCell<Vec<f32>>>,
}

mod animation;
mod cases;
mod render;
mod state;
