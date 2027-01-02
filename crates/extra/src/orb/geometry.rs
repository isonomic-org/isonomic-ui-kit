// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deterministic, device-independent orb geometry. Positions and radii
//! are in pixels relative to the top left of the orb. Time is in seconds.

use std::f32::consts::{PI, TAU};

mod agent;
#[cfg(test)]
mod tests;
mod thinking;

/// Activity represented by a thinking orb.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThinkingOrbState {
    Working,
    Searching,
    Solving,
    Listening,
    Connecting,
    Weaving,
    Composing,
    Breathing,
    Shaping,
}

/// Activity represented by an agent orb.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AgentOrbState {
    Idle,
    Working,
    Reasoning,
    Searching,
    Background,
    Retrying,
    Compacting,
    Waiting,
    Using,
}

/// Alternate movements for an agent activity. Unrelated variants fall
/// back to the state's regular movement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AgentOrbVariant {
    #[default]
    Standard,
    Blink,
    Gyro,
    Twins,
    Lighthouse,
    Spiral,
    Surge,
    Squeeze,
    Fuse,
    Tap,
    Scroll,
    Type,
    Zoom,
    Snap,
    Record,
}

/// A movement, without its colour, scale or clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    Thinking(ThinkingOrbState),
    Agent(AgentOrbState, AgentOrbVariant),
}

/// A filled circle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub opacity: f32,
    depth: f32,
}

/// A line between two projected nodes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub width: f32,
    pub opacity: f32,
}

/// Draw links first, then dots in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrbFrame {
    pub dots: Vec<Dot>,
    pub links: Vec<Link>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Point(f32, f32, f32);

impl Point {
    fn dot(self, p: Self) -> f32 {
        self.0 * p.0 + self.1 * p.1 + self.2 * p.2
    }

    fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    fn unit(self) -> Self {
        self.scale(1. / self.length().max(0.00001))
    }

    fn scale(self, k: f32) -> Self {
        Self(self.0 * k, self.1 * k, self.2 * k)
    }

    fn add(self, p: Self) -> Self {
        Self(self.0 + p.0, self.1 + p.1, self.2 + p.2)
    }

    fn mix(self, p: Self, k: f32) -> Self {
        self.scale(1. - k).add(p.scale(k))
    }

    fn turn(self, yaw: f32, tilt: f32) -> Self {
        let (s, c) = yaw.sin_cos();
        let z = self.2 * c - self.0 * s;
        let (st, ct) = tilt.sin_cos();
        Self(
            self.0 * c + self.2 * s,
            self.1 * ct - z * st,
            self.1 * st + z * ct,
        )
    }

    fn depth(self) -> f32 {
        ((self.2 + 1.) * 0.5).clamp(0., 1.)
    }

    fn screen(self, side: f32, scale: f32) -> (f32, f32) {
        (side * (0.5 + self.0 * scale), side * (0.5 - self.1 * scale))
    }
}

fn sphere(i: usize, n: usize) -> Point {
    let y = 1. - (2. * i as f32 + 1.) / n as f32;
    let r = (1. - y * y).max(0.).sqrt();
    let (s, c) = (i as f32 * PI * (3. - 5_f32.sqrt())).sin_cos();
    Point(c * r, y, s * r)
}

fn hash(a: usize, b: usize) -> f32 {
    let x = (12.9898 * a as f64 + 78.233 * b as f64).sin() * 43758.5453;
    (x - x.floor()) as f32
}

fn smooth(t: f32) -> f32 {
    let k = t.clamp(0., 1.);
    k * k * (3. - 2. * k)
}

fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}

fn bell(t: f32) -> f32 {
    (-t * t).exp()
}

fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

impl OrbFrame {
    fn dot(&mut self, side: f32, scale: f32, p: Point, radius: f32, opacity: f32) {
        if opacity <= 0. {
            return;
        }
        let (x, y) = p.screen(side, scale);
        if x < 0. || y < 0. || x > side || y > side {
            return;
        }
        let radius = radius.min(side / 2.);
        self.dots.push(Dot {
            x: x.clamp(radius, side - radius),
            y: y.clamp(radius, side - radius),
            radius,
            opacity: opacity.min(1.),
            depth: p.2,
        });
    }
}

/// Buffer for a stream of frames. Reuses dot and line storage, and keeps
/// the walkers' most recent eight hops for forward playback.
#[derive(Default)]
pub struct FrameBuffer {
    frame: OrbFrame,
    walkers: agent::Walkers,
}

// At 1024 px a full-density mark already needs 4096 samples. Keep
// invalid or accidentally unbounded widget sizes out of allocations.
pub(super) fn safe_side(side: f32) -> f32 {
    if side.is_finite() {
        side.clamp(1., 1024.)
    } else {
        20.
    }
}

impl FrameBuffer {
    /// Sample a frame. With no time, use the reduced-motion pose.
    pub fn sample(&mut self, look: Look, size: f32, seconds: Option<f32>) -> &OrbFrame {
        let side = safe_side(size);
        let elapsed = seconds.map(|t| {
            if t.is_finite() {
                t.max(0.) % 86400.
            } else {
                0.
            }
        });
        self.frame.dots.clear();
        self.frame.links.clear();
        match look {
            Look::Thinking(state) => thinking::draw(&mut self.frame, state, side, elapsed),
            Look::Agent(state, variant) => {
                agent::draw(self, state, variant, side, elapsed.unwrap_or_default())
            }
        }
        &self.frame
    }
}

/// Sample a standalone frame without a clock or renderer.
pub fn frame(look: Look, size: f32, seconds: f32) -> OrbFrame {
    let mut buffer = FrameBuffer::default();
    buffer.sample(look, size, Some(seconds));
    buffer.frame
}

/// The fixed pose used when motion is reduced.
pub fn still(look: Look, size: f32) -> OrbFrame {
    let mut buffer = FrameBuffer::default();
    buffer.sample(look, size, None);
    buffer.frame
}
