// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{
    AgentOrbState as State, AgentOrbVariant as Variant, FrameBuffer, PI, Point, TAU, bell,
    ease_out, hash, mix, smooth, sphere,
};

mod tools;
use tools::{click, keyboard, scroll};

// 325 hops at 220 ms give exactly eleven 6.5 second turns. Keeping
// the walk periodic also bounds the work needed to seek a late frame.
const WALK_PERIOD: usize = 325;

#[derive(Default)]
struct Walker {
    opening: [usize; 8],
    trail: [usize; 8],
    len: usize,
}

impl Walker {
    fn start(at: usize) -> Self {
        Self {
            opening: [at; 8],
            trail: [at; 8],
            len: 1,
        }
    }

    fn hop(&mut self, count: usize, step: usize, other: Option<Point>) {
        let at = sphere(self.trail[0], count);
        let mut near = [(f32::INFINITY, 0usize); 24];
        for i in 0..count {
            let distance = 1. - at.dot(sphere(i, count));
            if distance >= near[23].0 || i == self.trail[0] {
                continue;
            }
            let insert = near.partition_point(|(d, _)| *d < distance);
            near.copy_within(insert..23, insert + 1);
            near[insert] = (distance, i);
        }
        let mut best = (f32::NEG_INFINITY, 0);
        for (d, i) in near {
            if !d.is_finite() || self.trail[..self.len.min(count - 1)].contains(&i) {
                continue;
            }
            // The last eight hops also exclude the overlapping part of
            // the next cycle's opening trail.
            let overlap = (step + 9).saturating_sub(WALK_PERIOD);
            if count >= 17 && self.opening[..overlap].contains(&i) {
                continue;
            }
            let candidate = sphere(i, count);
            let yaw = TAU * (step as f32 * 0.22 / 6.5);
            let repel = other.map_or(0., |p| (candidate.dot(p) - (PI / 4.).cos()).max(0.) * 4.);
            let score = candidate.turn(yaw, PI / 9.).2 + hash(i, step) * 0.35 - repel;
            if score > best.0 {
                best = (score, i);
            }
        }
        if step < self.opening.len() {
            self.opening[step] = best.1;
        }
        self.trail.rotate_right(1);
        self.trail[0] = best.1;
        self.len = (self.len + 1).min(8);
    }

    fn light(&self, index: usize, k: f32) -> f32 {
        match self.trail[..self.len.min(5)]
            .iter()
            .position(|&i| i == index)
        {
            Some(0) => {
                if self.len == 1 {
                    1.
                } else {
                    ease_out(k)
                }
            }
            Some(n) => (5. - n as f32 - k) / 4.,
            None => 0.,
        }
    }
}

#[derive(Default)]
pub(super) struct Walkers {
    count: usize,
    twin: bool,
    step: usize,
    first: Walker,
    second: Walker,
}

impl Walkers {
    fn seek(&mut self, count: usize, twin: bool, target: usize) {
        let target = target % WALK_PERIOD;
        if target < self.step || self.count != count || self.twin != twin {
            *self = Self {
                count,
                twin,
                step: 0,
                first: Walker::start(count / 3),
                second: Walker::start(count * 2 / 3),
            };
        }
        while self.step < target {
            self.step += 1;
            self.first.hop(
                count,
                self.step,
                twin.then(|| sphere(self.second.trail[0], count)),
            );
            if twin {
                self.second
                    .hop(count, self.step, Some(sphere(self.first.trail[0], count)));
            }
        }
    }

    fn light(&self, i: usize, k: f32) -> f32 {
        let first = self.first.light(i, k);
        if self.twin {
            first.max(self.second.light(i, k))
        } else {
            first
        }
    }
}

fn yaw(state: State, variant: Variant, t: f32) -> f32 {
    match (state, variant) {
        (State::Using, Variant::Scroll) => 0.,
        (State::Using, Variant::Snap) => TAU / 13. * (2.1 * (t / 2.6).floor() + (t % 2.6).min(2.1)),
        (State::Retrying, Variant::Surge) => TAU * ease_out((t / 3.25).fract()),
        (State::Retrying, _) => {
            let cycle = (t / 1.6).floor();
            let phase = t % 1.6;
            let theta = match phase {
                p if p < 1. => p,
                p if p < 1.1 => 1. + (p - 1.) - 5. * (p - 1.).powi(2),
                p if p < 1.5 => {
                    let x = (p - 1.1) / 0.4;
                    let release = if x < 0.7 {
                        1.22 * smooth(x / 0.7)
                    } else {
                        1.22 - 0.22 * smooth((x - 0.7) / 0.3)
                    };
                    1.05 - 0.63 * release
                }
                p => 0.42 + 5. * (p - 1.5).powi(2),
            };
            TAU * (cycle * 0.47 + theta) / 4.5
        }
        (State::Idle, Variant::Blink) => TAU * t / 13.,
        (State::Idle | State::Reasoning, _) => TAU * t / 6.5,
        (State::Working, _) => TAU * t / 3.,
        (State::Compacting, _) => TAU * t / 10.,
        _ => TAU * t / 13.,
    }
}

struct Ink {
    p: Point,
    radius: f32,
    alpha: f32,
}

impl Ink {
    fn light(&mut self, light: f32, rest: f32, size: f32) {
        self.radius *= 1. + size * light;
        self.alpha *= mix(rest, 1., light);
    }

    fn blink(&mut self, t: f32) {
        let phase = t % 2.6;
        let lid = 1. - smooth(phase / 0.12) + smooth((phase - 0.18) / 0.25);
        let edge = lid - self.p.1.abs();
        if edge < 0. {
            self.alpha = 0.;
        } else if lid < 1. {
            let light = bell(edge / 0.12);
            self.alpha = self.alpha.max(light);
            self.radius *= 1. + 0.4 * light;
        }
    }

    fn work(&mut self, t: f32, gyro: bool) {
        let angle = TAU * t / 5.;
        let roll = (10. + if gyro { 12. * angle.cos() } else { 0. }).to_radians();
        let pitch = (30. + if gyro { 10. * angle.sin() } else { 0. }).to_radians();
        let axis = Point(
            roll.sin() * pitch.cos(),
            roll.cos() * pitch.cos(),
            pitch.sin(),
        );
        let phase = t % 1.7;
        let passed = self.p.dot(axis) - (1. - 2. * phase / 1.2);
        let light = bell(passed / 0.2);
        let pull = smooth(passed / 0.2) * (1. - smooth((phase - 1.2) / 0.5));
        self.p = self.p.scale(1. - 0.08 * pull);
        self.radius *= 1. + 0.6 * light - 0.15 * pull;
        self.alpha = self.alpha.max(light);
    }

    fn compact(&mut self, t: f32, fuse: bool) {
        let phase = (t / 2.8).fract();
        let passed = 2. * phase / 0.7 - 1. - self.p.0;
        let release = ((phase - 0.7) / 0.3).max(0.);
        let bounce = if fuse {
            0.
        } else {
            0.25 * (PI * release).sin()
        };
        let pull = smooth(passed / 0.1) * (1. - smooth(release * 2.) - bounce);
        if fuse {
            let glow = bell(passed / 0.16) * smooth(self.p.2 * 5.);
            self.p = self.p.scale(1. - 0.2 * pull);
            self.radius *= 1. + 0.8 * glow - 0.3 * pull;
            self.alpha = (self.alpha * (1. - 0.5 * pull)).max(glow);
        } else {
            self.p = self.p.scale(1. - 0.3 * pull);
            self.radius *= 1. - 0.45 * pull;
        }
    }

    fn lens(&mut self, t: f32, small: bool) {
        let spot = |i| {
            let a = TAU * hash(i, 1);
            let tilt = mix(15., 45., hash(i, 2)).to_radians();
            Point(tilt.sin() * a.cos(), tilt.sin() * a.sin(), tilt.cos())
        };
        let phase = t / 1.8;
        let next = phase.floor() as usize;
        let center = spot(next)
            .mix(spot(next + 1), smooth(phase.fract() / 0.4))
            .unit();
        let angle = self.p.dot(center).clamp(-1., 1.).acos();
        let light = 1. - smooth(angle / 0.6);
        self.p = self.p.mix(center, -0.35 * light).scale(1. + 0.12 * light);
        self.radius *= 1. + if small { 1.4 } else { 0.9 } * light;
        self.alpha = mix(self.alpha * 0.45, 1., light);
    }

    fn sweep(&mut self, t: f32, comet: bool) {
        let period = if comet { 2. } else { 2.5 };
        let phase = t % 6. / 6.;
        let p = if comet {
            self.p
        } else {
            let (s, c) = (PI / 6.).sin_cos();
            Point(
                self.p.0 * c - self.p.1 * s,
                self.p.1 * c + self.p.0 * s,
                self.p.2,
            )
        };
        let back = (TAU * t / period - p.0.atan2(p.2)).rem_euclid(TAU);
        let mut light = (1. - back / (PI * 0.5)).max(0.);
        if comet {
            let lat = mix(70., -70., phase).to_radians();
            light *= bell((p.1.clamp(-1., 1.).asin() - lat) / 0.25)
                * smooth(phase.min(1. - phase) * 12.);
        } else if p.2 < 0. {
            light *= 0.25;
        }
        self.light(light, 0.5, if comet { 1.1 } else { 0.6 });
        self.alpha = self.alpha.max(light);
    }

    fn using(&mut self, variant: Variant, t: f32) {
        match variant {
            Variant::Scroll => self.light(1. - ((t % 1.5) / 1.125).min(1.), 0.55, 0.),
            Variant::Type => keyboard(self, t),
            Variant::Tap => click(self, t, true),
            Variant::Snap => {
                let phase = t % 2.6;
                let flash = if phase > 2.1 {
                    1. - smooth((phase - 2.1) / 0.22)
                } else {
                    0.
                };
                self.light(flash, 0.55, 0.25);
            }
            Variant::Zoom => {
                let phase = (t / 2.6).fract() * 4.;
                let gain = (smooth(phase) - smooth(phase - 2.)) * self.p.2.max(0.);
                self.p = self.p.scale(1. + 0.45 * gain);
                self.radius *= 1. + 0.8 * gain;
                let r = self.p.0.hypot(self.p.1);
                self.alpha *= 1. - smooth((r - 1.) / 0.2);
            }
            Variant::Record => {
                let pulse = 1. - ((t / 1.2).fract() * 2. - 1.).abs();
                self.light(pulse, 0.3, 0.);
                let scale = 0.92 + 0.08 * pulse;
                self.radius *= scale;
                self.p = self.p.scale(scale);
            }
            _ => click(self, t, false),
        }
    }
}

fn spiral(n: usize, index: usize) -> Point {
    // Start all eight arms on the equator. Distribute the rest evenly
    // through paired north/south slots, including the last polar ring.
    let (lat, arm, arms) = if index < 8 {
        (0., index, 8)
    } else {
        let pairs = (n - 8).div_ceil(2);
        let spacing = 0.6 * (4. * PI / n as f32).sqrt();
        let mut rings = ((PI * 0.5 / spacing).floor() as usize).max(1);
        let arms = |lat: f32| {
            if lat > 1.25 {
                2
            } else if lat > 0.9 {
                4
            } else {
                8
            }
        };
        let mut step = spacing;
        let slots = loop {
            let total: usize = (1..=rings).map(|i| arms(i as f32 * step)).sum();
            if total >= pairs {
                break total;
            }
            rings += 1;
            step = PI * 0.5 / (rings as f32 + 0.5);
        };
        let pair = (index - 8) / 2;
        let mut slot = pair * (slots - 1) / (pairs - 1).max(1);
        let mut lat = step;
        while slot >= arms(lat) {
            slot -= arms(lat);
            lat += step;
        }
        (if index % 2 == 0 { lat } else { -lat }, slot, arms(lat))
    };
    let a = TAU * arm as f32 / arms as f32 + lat;
    Point(lat.cos() * a.sin(), lat.sin(), lat.cos() * a.cos())
}

#[cfg(test)]
#[test]
fn spiral_reaches_both_poles_without_favouring_a_hemisphere() {
    for n in [20, 64] {
        let points = (0..n).map(|i| spiral(n, i)).collect::<Vec<_>>();
        assert!(points.iter().any(|p| p.1 > 0.95));
        assert!(points.iter().any(|p| p.1 < -0.95));
        assert!(points.iter().map(|p| p.1).sum::<f32>().abs() < 0.0001);
    }
}

pub(super) fn draw(buffer: &mut FrameBuffer, state: State, variant: Variant, size: f32, t: f32) {
    let density = match (state, variant) {
        (State::Background, _) => 1.,
        (
            State::Using,
            Variant::Tap | Variant::Zoom | Variant::Scroll | Variant::Snap | Variant::Record,
        ) => 4.,
        (State::Using, _) => 1000. / size,
        _ => 4.,
    };
    let count = ((size * density).round() as usize).max(8);
    buffer.frame.dots.reserve(count);
    let rs = (size / 64.).powf(0.6) * 0.72 * (4. / density).sqrt();
    let yaw = yaw(state, variant, t);
    let hops = t / 0.22;
    if state == State::Reasoning {
        buffer
            .walkers
            .seek(count, variant == Variant::Twins, hops.floor() as usize);
    }
    for ix in 0..count {
        let mut p = if state == State::Background && variant == Variant::Spiral {
            spiral(count, ix)
        } else {
            sphere(ix, count)
        };
        let twist = match (state, variant) {
            (State::Working, Variant::Gyro) => 0.7,
            (State::Compacting, Variant::Squeeze) => 1.4,
            _ => 0.,
        };
        if state == State::Using && variant == Variant::Scroll {
            p = scroll(p, t);
        }
        p = p.turn(yaw + twist * p.1 * (TAU * t / 2.6).sin(), PI / 9.);
        let d = p.depth();
        let mut dot = Ink {
            p,
            radius: (0.5 + 1.4 * d) * rs,
            alpha: ((d - 0.3) / 0.7).max(0.),
        };
        match state {
            State::Idle if variant == Variant::Blink => dot.blink(t),
            State::Working => dot.work(t, variant == Variant::Gyro),
            State::Reasoning => {
                let light = buffer.walkers.light(ix, hops.fract());
                dot.light(light, 0.5, 0.8);
                dot.alpha = dot.alpha.max(light);
            }
            State::Searching if variant == Variant::Lighthouse => dot.sweep(t, false),
            State::Searching => dot.lens(t, size <= 24.),
            State::Compacting if variant != Variant::Squeeze => {
                dot.compact(t, variant == Variant::Fuse)
            }
            State::Using => dot.using(variant, t),
            State::Waiting => dot.sweep(t, true),
            _ => {}
        }
        buffer.frame.dot(
            size,
            0.4,
            dot.p,
            dot.radius.max(0.45),
            (dot.alpha * 100.).round() / 100.,
        );
    }
}

#[cfg(test)]
#[test]
fn walker_never_revisits_the_last_eight() {
    let mut walk = Walkers::default();
    let mut recent = [usize::MAX; 8];
    for step in 0..(WALK_PERIOD * 2) {
        walk.seek(80, true, step);
        assert!(!recent.contains(&walk.first.trail[0]));
        recent.rotate_right(1);
        recent[0] = walk.first.trail[0];
    }
}
