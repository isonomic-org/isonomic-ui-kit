// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Single-ink status orbs. A shared clock is advanced by visible canvases,
//! while each view keeps its own frame buffer and pause position.

use std::{
    cell::RefCell,
    collections::HashMap,
    panic::Location,
    rc::{Rc, Weak},
    time::Instant,
};

use isonomic_ui::component::ActiveTheme as _;
use isonomic_ui::{
    App, Bounds, ElementId, EntityId, Global, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, WindowId, canvas,
    clock, div, fill, point, prelude::FluentBuilder as _, px, size,
};

pub mod geometry;
pub use geometry::{AgentOrbState, AgentOrbVariant, ThinkingOrbState};
use geometry::{FrameBuffer, Look, OrbFrame};

/// Two distinct tunings for a thinking orb.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OrbSize {
    /// A 20 px inline indicator.
    #[default]
    Small,
    /// A 64 px mark for a larger surface.
    Large,
}

/// A state that can be drawn by an orb.
pub trait Movement: Copy + 'static {
    /// Resolve an alternate movement for this state.
    fn look(self, variant: AgentOrbVariant) -> Look;
}

impl Movement for AgentOrbState {
    fn look(self, variant: AgentOrbVariant) -> Look {
        Look::Agent(self, variant)
    }
}

impl Movement for ThinkingOrbState {
    fn look(self, _: AgentOrbVariant) -> Look {
        Look::Thinking(self)
    }
}

/// A cloud of particles representing one stage of work.
#[derive(IntoElement)]
pub struct Orb<S: Movement> {
    id: ElementId,
    state: S,
    variant: AgentOrbVariant,
    size: f32,
    speed: f32,
    paused: bool,
    color: Option<Hsla>,
    label: Option<SharedString>,
}

/// A small activity indicator with optional alternate movements.
pub type AgentOrb = Orb<AgentOrbState>;
/// A thinking indicator with independent small and large tunings.
pub type ThinkingOrb = Orb<ThinkingOrbState>;

impl<S: Movement> Orb<S> {
    /// An unlabelled 20 px orb in the current theme's foreground.
    #[track_caller]
    pub fn new(state: S) -> Self {
        Self {
            id: ElementId::CodeLocation(*Location::caller()),
            state,
            variant: AgentOrbVariant::Standard,
            size: 20.,
            speed: 1.,
            paused: false,
            color: None,
            label: None,
        }
    }

    /// Supply a stable id when several orbs are made at one call site.
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Scale the whole movement. Zero holds the current pose.
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = if speed.is_finite() {
            speed.clamp(0., 100.)
        } else {
            1.
        };
        self
    }

    /// Hold the last displayed frame until rejoining the shared clock.
    pub fn paused(mut self, paused: bool) -> Self {
        self.paused = paused;
        self
    }

    /// Use one ink for the entire orb.
    pub fn color(mut self, ink: Hsla) -> Self {
        self.color = Some(ink);
        self
    }

    /// Give a standalone orb a spoken name. Omit it beside a status label.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl AgentOrb {
    pub(crate) fn decorative(mut self) -> Self {
        self.label = None;
        self
    }

    pub(crate) fn quiet_label(&self) -> bool {
        self.paused || self.speed == 0. || self.state == AgentOrbState::Idle
    }

    /// The activity that determines the default words of a status row.
    pub fn state(&self) -> AgentOrbState {
        self.state
    }

    /// Use an alternate motion within this activity.
    pub fn variant(mut self, variant: AgentOrbVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Override the reference size of 20 px.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = geometry::safe_side(f32::from(size));
        self
    }
}

impl ThinkingOrb {
    /// Choose the inline or large tuning.
    pub fn size(mut self, size: OrbSize) -> Self {
        self.size = match size {
            OrbSize::Small => 20.,
            OrbSize::Large => 64.,
        };
        self
    }
}

#[derive(Default)]
struct Tick {
    last: Option<Instant>,
    time: f32,
    readers: Vec<EntityId>,
}

impl Tick {
    fn advance(&mut self, now: Instant, speed: f32) {
        if let Some(last) = self.last {
            self.time += now.saturating_duration_since(last).as_secs_f32().min(0.1) * speed;
        }
        self.last = Some(now);
    }
}

type ClockKey = (WindowId, Look, u32);
type SharedTick = Rc<RefCell<Tick>>;

#[derive(Default)]
struct Timers(HashMap<ClockKey, Weak<RefCell<Tick>>>);
impl Global for Timers {}

fn tick(key: ClockKey, cx: &mut App) -> SharedTick {
    let timers = cx.default_global::<Timers>();
    if let Some(timer) = timers.0.get(&key).and_then(Weak::upgrade) {
        return timer;
    }
    timers.0.retain(|_, weak| weak.strong_count() > 0);
    let timer = SharedTick::default();
    timers.0.insert(key, Rc::downgrade(&timer));
    timer
}

#[derive(Default)]
struct CanvasState {
    timer: Option<(ClockKey, SharedTick)>,
    time: f32,
    buffer: FrameBuffer,
}

impl CanvasState {
    fn advance(&mut self, look: Look, speed: f32, window: &Window, cx: &mut App) {
        let key = (window.window_handle().window_id(), look, speed.to_bits());
        if self.timer.as_ref().is_none_or(|(old, _)| *old != key) {
            self.timer = Some((key, tick(key, cx)));
        }
        let timer = &self.timer.as_ref().unwrap().1;
        let mut sample = timer.borrow_mut();
        if sample.readers.is_empty() {
            sample.advance(clock::instant(cx), speed);
            let timer = timer.clone();
            window.on_next_frame(move |_, cx| {
                for view in timer.borrow_mut().readers.drain(..) {
                    cx.notify(view);
                }
            });
        }
        let view = window.current_view();
        if !sample.readers.contains(&view) {
            sample.readers.push(view);
        }
        self.time = sample.time;
    }
}

fn paint(frame: &OrbFrame, bounds: Bounds<Pixels>, ink: Hsla, window: &mut Window) {
    let at = |x, y| point(bounds.left() + px(x), bounds.top() + px(y));
    for link in &frame.links {
        let mut path = PathBuilder::stroke(px(link.width));
        path.move_to(at(link.from.0, link.from.1));
        path.line_to(at(link.to.0, link.to.1));
        if let Ok(path) = path.build() {
            window.paint_path(path, ink.opacity(link.opacity));
        }
    }
    for dot in &frame.dots {
        let radius = px(dot.radius);
        let area = Bounds::centered_at(at(dot.x, dot.y), size(radius * 2., radius * 2.));
        window.paint_quad(fill(area, ink.opacity(dot.opacity)).corner_radii(radius));
    }
}

impl<S: Movement> RenderOnce for Orb<S> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window
            .use_keyed_state((self.id.clone(), "orb-frame"), cx, |_, _| {
                Rc::new(RefCell::new(CanvasState::default()))
            })
            .read(cx)
            .clone();
        let ink = self.color.unwrap_or(cx.theme().foreground);
        let look = self.state.look(self.variant);
        let still = cx.reduce_motion();
        let side = self.size;
        let mark = canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let clip = bounds
                    .intersect(&window.content_mask().bounds)
                    .intersect(&Bounds::new(Default::default(), window.viewport_size()));
                if clip.size.width <= px(0.) || clip.size.height <= px(0.) {
                    return;
                }
                let mut state = state.borrow_mut();
                if !still && !self.paused && self.speed > 0. {
                    state.advance(look, self.speed, window, cx);
                }
                let elapsed = (!still).then_some(state.time);
                paint(
                    state.buffer.sample(look, side, elapsed),
                    bounds,
                    ink,
                    window,
                );
            },
        )
        .size_full();
        div()
            .id(self.id)
            .test_support()
            .flex_none()
            .size(px(side))
            .when_some(
                self.label.filter(|label| !label.trim().is_empty()),
                |this, label| this.role(Role::Image).aria_label(label),
            )
            .child(mark)
    }
}

#[cfg(test)]
mod tests;
