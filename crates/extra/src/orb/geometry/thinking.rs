// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{
    Link, OrbFrame, PI, Point, TAU, ThinkingOrbState as State, bell, ease_out, hash, mix, smooth,
    sphere,
};

struct Pose {
    side: f32,
    small: bool,
    count: f32,
    scale: f32,
    rs: f32,
    t: f32,
}

impl Pose {
    fn new(state: State, side: f32, time: Option<f32>) -> Self {
        let small = side <= 20.;
        let (speed, count, scale) = match (state, small) {
            (State::Working, false) => (1.885, 1., 1.),
            (State::Working, true) => (3.9, 0.238, 2.4),
            (State::Searching, false) => (2.015, 0.42, 1.15),
            (State::Searching, true) => (2.665, 0.105, 1.75),
            (State::Solving, false) => (1.82, 0.35, 1.05),
            (State::Solving, true) => (1.95, 0.088, 1.9),
            (State::Listening, false) => (4.388, 0.341, 1.),
            (State::Listening, true) => (3.998, 0.105, 1.6),
            (State::Connecting, false) => (3.315, 1.35, 0.95),
            (State::Connecting, true) => (6.63, 0.25, 1.52),
            (State::Weaving, false) => (1.625, 0.5, 1.),
            (State::Weaving, true) => (2.75, 0.1125, 1.36),
            (State::Composing, false) => (2.34, 0.25, 0.85),
            (State::Composing, true) => (3.12, 0.051, 1.073),
            (State::Breathing, false) => (3.24, 0.25, 0.956),
            (State::Breathing, true) => (3.78, 0.028, 1.622),
            (State::Shaping, false) => (2.405, 0.702, 0.395),
            (State::Shaping, true) => (2.08, 0.53, 1.011),
        };
        Self {
            side,
            small,
            count,
            scale,
            rs: (side / 300.).powf(0.6),
            t: time.map_or(0.6, |t| t * speed),
        }
    }

    fn single(&self, count: f32) -> usize {
        if count == 0. {
            0
        } else {
            ((count * self.count).round() as usize).max(1)
        }
    }

    fn paired(&self, count: f32) -> usize {
        if count == 0. {
            0
        } else {
            ((count * self.count.sqrt()).round() as usize).max(2)
        }
    }

    fn ink(&self, frame: &mut OrbFrame, scale: f32, p: Point, r: f32, weight: f32, alpha: f32) {
        let opacity = alpha * (1. - weight);
        if opacity >= 0.02 {
            frame.dot(
                self.side,
                scale,
                p,
                (r * self.rs * self.scale).max(0.3),
                opacity,
            );
        }
    }

    fn working(&self, frame: &mut OrbFrame) {
        let orbits = self.paired(12.);
        let guides = self.paired(40.);
        let particles = self.paired(3.);
        for i in 0..orbits {
            let radius = 0.45 + 0.52 * hash(i, 1);
            let orbit = |a: f32| {
                let (s, c) = a.sin_cos();
                Point(c, s, 0.)
                    .scale(radius)
                    .turn(0., PI * hash(i, 2))
                    .turn(TAU * hash(i, 3) + 0.12 * self.t, 0.3)
            };
            for j in 0..guides {
                let p = orbit(TAU * j as f32 / guides as f32);
                self.ink(frame, 0.41, p, 0.9, 0.72, 0.5 * (0.4 + 0.6 * p.depth()));
            }
            for j in 0..particles {
                let sign = if hash(i, j + 4) < 0.5 { -1. } else { 1. };
                let speed = sign * mix(0.25, 0.8, hash(i, j + 8));
                let p = orbit(TAU * hash(i, j + 11) + speed * self.t);
                let d = p.depth();
                self.ink(frame, 0.41, p, 1.2 + 1.6 * d, 0.3 - 0.22 * d, 1.);
            }
        }
    }

    fn globe(&self, frame: &mut OrbFrame, state: State) {
        let t = self.t;
        let search = state == State::Searching;
        let rings = self.paired(if search { 17. } else { 15. });
        let columns = self.paired(if search { 44. } else { 40. });
        for i in 0..rings {
            let lat = PI * ((i as f32 + 0.5) / rings as f32 - 0.5);
            let (y, radius) = lat.sin_cos();
            let n = if search {
                ((columns as f32 * radius).round() as usize).max(2)
            } else {
                columns
            };
            for j in 0..n {
                let a = TAU * j as f32 / n as f32;
                let pos = Point(a.sin() * radius, y, a.cos() * radius);
                if search {
                    let p = pos.turn(0.5 * t, 0.4 + 0.06 * (0.35 * t).sin());
                    let scan = if self.small { 4.335 } else { 4.08 };
                    let delta = (a - t * (0.5 + 1.2 * scan) + PI).rem_euclid(TAU) - PI;
                    let boost = bell(delta / 0.18_f32.sqrt()) * p.2.max(0.);
                    self.ink(
                        frame,
                        0.41,
                        p,
                        0.6 + 1.7 * p.depth() + boost,
                        0.62 - 0.54 * p.depth(),
                        0.45 + 0.55 * boost.min(1.),
                    );
                } else if state == State::Listening {
                    let wave = 0.62 * (2.1 * t - 0.52 * i as f32).sin()
                        + 0.38 * (1.27 * t + 0.83 * i as f32).sin();
                    let p = pos.scale(0.88 + 0.105 * wave).turn(0.18 * t, 0.38);
                    let crest = wave.max(0.);
                    self.ink(
                        frame,
                        0.437,
                        p,
                        (0.6 + 1.7 * p.depth()) * (1. + 0.4 * crest),
                        0.62 - 0.54 * p.depth() - 0.1 * crest,
                        1.,
                    );
                } else {
                    let (turned, moving) = slice(pos, t);
                    let p = turned.turn(0.55 * t, 0.35 + 0.1 * (0.9 * t).sin());
                    self.ink(
                        frame,
                        0.41,
                        p,
                        0.6 + 1.7 * p.depth() + 0.3 * moving,
                        0.62 - 0.54 * p.depth() - 0.14 * moving,
                        1.,
                    );
                }
            }
        }
    }

    fn connecting(&self, frame: &mut OrbFrame) {
        let t = self.t;
        let n = self.single(30.);
        let mut nodes = [Point::default(); 41];
        let nodes = &mut nodes[..n];
        for i in 0..n {
            let noise = |axis: usize| {
                let tick = t.floor() as usize;
                let v = |j| hash(i * 3 + axis, j);
                0.6 * mix(v(tick), v(tick + 1), smooth(t.fract())) - 0.3
            };
            let p = sphere(i, n)
                .add(Point(noise(0), noise(1), noise(2)))
                .unit()
                .turn(0.12 * t, 0.32);
            for &q in &nodes[..i] {
                let d = p.add(q.scale(-1.)).length();
                if d < 0.72 {
                    frame.links.push(Link {
                        from: p.screen(self.side, 0.4),
                        to: q.screen(self.side, 0.4),
                        width: (0.8 * self.rs).max(0.6),
                        opacity: 0.58 * (1. - d / 0.72) * (0.3 + 0.55 * p.mix(q, 0.5).depth()),
                    });
                }
            }
            nodes[i] = p;
            let pulse = 1. + 0.25 * (t + TAU * hash(i, 101)).sin();
            self.ink(frame, 0.4, p, (1.4 + 1.8 * p.depth()) * pulse, 0.42, 1.);
        }
        for i in 0..self.single(5.) {
            let hop = 0.55 * t;
            let pick = |j| nodes[((hash(i, j) * n as f32) as usize).min(n - 1)];
            let k = hop.floor() as usize;
            self.ink(
                frame,
                0.4,
                pick(k).mix(pick(k + 1), hop.fract()),
                2.4,
                0.05,
                1.,
            );
        }
    }

    fn strands(&self, frame: &mut OrbFrame, state: State) {
        let t = self.t;
        let weave = state == State::Weaving;
        let breathe = state == State::Breathing;
        let scale = if weave { 0.38 } else { 0.39 };
        let turn = |p: Point| if weave { p.turn(0.4 * t, 0.3) } else { p };
        if !breathe {
            let count = self.single(150.);
            for i in 0..count {
                let p = turn(sphere(i, count));
                self.ink(frame, scale, p, 0.8, 0.78, 0.1 + 0.22 * p.depth());
            }
        }
        if weave {
            let strands = self.paired(3.);
            let n = self.paired(52.);
            for lane in 0..strands {
                for i in 0..n {
                    let u = (i as f32 / n as f32 + 0.045 * t).fract();
                    let a = TAU * (3. * u + lane as f32 / strands as f32);
                    let (y, r) = (PI * (u - 0.5)).sin_cos();
                    let swell = 1. + 0.075 * (a + t).sin();
                    let p = turn(Point(r * a.cos(), y, r * a.sin()).scale(swell));
                    self.ink(
                        frame,
                        scale,
                        p,
                        1.2 + 1.8 * p.depth(),
                        0.55 - 0.45 * p.depth(),
                        (10. * u.min(1. - u)).min(1.),
                    );
                }
            }
            return;
        }
        let (density, amp) = match (breathe, self.small) {
            (false, false) => (3.9, 1.),
            (false, true) => (4.94, 1.),
            (true, false) => (3.627, 0.368),
            (true, true) => (3.968, 0.565),
        };
        let lanes = self.paired(5. * density);
        let n = self.paired(88.);
        for i in 0..lanes {
            let lane = i as f32 - 0.5 * (lanes - 1) as f32;
            let edge = lane.abs() * 2. / (lanes - 1) as f32;
            for j in 0..n {
                let a = TAU * j as f32 / n as f32;
                let ripple = amp
                    * (0.16 * (3. * a - 1.7 * t + 0.22 * lane).sin()
                        + 0.07 * (5. * a + 1.1 * t).sin());
                let (s, c) = a.sin_cos();
                let p = if breathe {
                    Point(c, s, 0.).scale((1. + ripple + lane * 0.075) / (1. + 0.2 * amp))
                } else {
                    Point(c, lane * 0.075 + ripple, s).unit().turn(0., 0.55)
                };
                self.ink(
                    frame,
                    scale,
                    p,
                    (1.1 + 1.7 * p.depth()) * (1. - edge * 0.25),
                    0.52 - 0.44 * p.depth() + edge * 0.18,
                    0.4 + 0.6 * p.depth(),
                );
            }
        }
    }

    fn shaping(&self, frame: &mut OrbFrame) {
        let count = self.single(34.).max(6);
        let phase = self.t.rem_euclid(6.9) / 2.3;
        let shape = phase.floor() as usize;
        let scale = 0.41 * (1. + 0.02 * self.t.sin());
        let radius = (0.028 * 1.45 * self.scale * self.side).max(0.35);
        for i in 0..count {
            let u = i as f32 / count as f32;
            let vertex = |r: f32| Point((TAU * r).sin(), (TAU * r).cos(), 0.);
            let at = |which: usize| {
                if which % 3 == 0 {
                    return vertex(u);
                }
                let n = if which == 1 { 3. } else { 4. };
                let edge = u * n;
                vertex(edge.floor() / n).mix(vertex((edge.floor() + 1.) / n), edge.fract())
            };
            let pose = at(shape).mix(at(shape + 1), smooth((phase.fract() * 2.3 - 1.4) / 0.9));
            frame.dot(self.side, scale, pose, radius, 0.9);
        }
    }
}

fn slice(mut p: Point, t: f32) -> (Point, f32) {
    let phase = t.rem_euclid(0.42 * 28. + 1.2) / 0.42;
    let step = phase.floor() as usize;
    let mut moving = 0.;
    for n in 0..=step.min(27) {
        let inverse = n >= 14;
        let i = if inverse { 27 - n } else { n };
        let axis = (hash(i, 1) * 3.) as usize;
        let coordinate = [p.0, p.1, p.2][axis];
        let center = (hash(i, 2) * 4.).floor() * 0.5 - 0.75;
        if (coordinate - center).abs() > 0.25 {
            continue;
        }
        let dir = if inverse ^ (hash(i, 3) > 0.5) {
            1.
        } else {
            -1.
        };
        let progress = if step == n {
            ease_out(phase.fract() / 0.7)
        } else {
            1.
        };
        let angle = dir * progress * PI * 0.5;
        p = match axis {
            0 => p.turn(0., angle),
            1 => p.turn(angle, 0.),
            _ => {
                let (s, c) = angle.sin_cos();
                Point(p.0 * c - p.1 * s, p.0 * s + p.1 * c, p.2)
            }
        };
        if n == step && progress < 1. {
            moving = 1.;
        }
    }
    (p, moving)
}

pub(super) fn draw(frame: &mut OrbFrame, state: State, side: f32, time: Option<f32>) {
    let pose = Pose::new(state, side, time);
    match state {
        State::Working => pose.working(frame),
        State::Searching | State::Listening | State::Solving => pose.globe(frame, state),
        State::Connecting => pose.connecting(frame),
        State::Weaving | State::Composing | State::Breathing => pose.strands(frame, state),
        State::Shaping => pose.shaping(frame),
    }
    frame
        .dots
        .sort_unstable_by(|a, b| a.depth.total_cmp(&b.depth));
}
