// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Ink, PI, Point, TAU, bell, ease_out, hash, mix, smooth};

/// Scroll in a repeating set of six directions. The preceding complete
/// cycles are accumulated as rotations, so a fresh frame can seek directly.
pub(super) fn scroll(mut p: Point, t: f32) -> Point {
    let phase = t / 1.5;
    let step = phase.floor() as usize;
    let turn = |p: Point, axis: usize, amount: f32| {
        let roll = [0., PI, PI * 0.25, -PI * 0.5, PI * 0.5, PI * 1.25][axis];
        let (s, c) = roll.sin_cos();
        let around = Point(c * p.0 - s * p.1, s * p.0 + c * p.1, p.2).turn(0., -amount);
        Point(
            around.0 * c + around.1 * s,
            around.1 * c - around.0 * s,
            around.2,
        )
    };
    let cycle = |mut p| {
        for i in 0..6 {
            p = turn(p, i, 1.1);
        }
        p
    };
    let mut cycles = step / 6;
    if cycles > 0 {
        let mut matrix = [
            cycle(Point(1., 0., 0.)),
            cycle(Point(0., 1., 0.)),
            cycle(Point(0., 0., 1.)),
        ];
        while cycles > 0 {
            let apply = |p: Point| {
                matrix[0]
                    .scale(p.0)
                    .add(matrix[1].scale(p.1))
                    .add(matrix[2].scale(p.2))
            };
            if cycles % 2 == 1 {
                p = apply(p).unit();
            }
            matrix = matrix.map(|axis| apply(axis).unit());
            cycles /= 2;
        }
    }
    for i in 0..step % 6 {
        p = turn(p, i, 1.1);
    }
    turn(p, step % 6, 1.1 * ease_out(phase.fract() / 0.75))
}

fn arrow(x: f32, y: f32) -> bool {
    let outline = [
        (0., 0.),
        (0., 0.87),
        (0.2, 0.67),
        (0.37, 1.),
        (0.53, 0.92),
        (0.36, 0.59),
        (0.65, 0.59),
    ];
    let mut hit = false;
    let mut last = outline[outline.len() - 1];
    for next in outline {
        if (last.1 > y) != (next.1 > y)
            && x < last.0 + (next.0 - last.0) * (y - last.1) / (next.1 - last.1)
        {
            hit = !hit;
        }
        last = next;
    }
    hit
}

pub(super) fn click(dot: &mut Ink, t: f32, tap: bool) {
    let phase = t / 1.4;
    let i = phase as usize;
    let moved = smooth(phase.fract() * 2.);
    let spot = |i| {
        let a = TAU * hash(i, 8);
        Point(a.sin() * 0.25, a.cos() * 0.25, 0.)
    };
    let target = spot(i).mix(spot(i + 1), moved);
    let at = phase.fract() * 1.4 - 0.7;
    let press = smooth(at / 0.06) - smooth((at - 0.06) / 0.24);
    let x = dot.p.0 - target.0 + if tap { 0. } else { 0.3 };
    let y = target.1 - dot.p.1 + if tap { 0. } else { 0.5 };
    let scale = 1. - 0.15 * press;
    let distance = x.hypot(y);
    let front = smooth(dot.p.2 * 10.);
    let pointer = if tap {
        1. - smooth(distance / (0.45 * scale))
    } else if arrow(x / scale, y / scale) {
        1.
    } else {
        0.
    };
    let ripple = if (0. ..0.6).contains(&at) {
        bell((distance - at * 2.) / 0.12) * (1. - at / 0.6) * front
    } else {
        0.
    };
    let dent = bell(distance / 0.4) * press * front;
    dot.p = dot.p.scale(1. - 0.14 * dent);
    dot.light(pointer * front, if tap { 0.5 } else { 0.25 }, 0.15);
    dot.radius *= 1. + 0.7 * ripple - 0.35 * dent;
    dot.alpha = dot.alpha.max((front * pointer).max(ripple));
}

/// A typed paragraph with a short hold and a fade before it repeats.
const LINES: [&[u8]; 3] = [b"xxxx xxx xx", b"xxxxx xx xxxx", b"xxx xxxxx"];

fn key_duration(line: usize, index: usize, byte: u8) -> f32 {
    if byte == b' ' {
        0.2
    } else {
        mix(0.07, 0.13, hash(line, index))
    }
}

pub(super) fn keyboard(dot: &mut Ink, t: f32) {
    const LENGTH: usize = 36;
    // Precompute once per process, never allocate for each dot.
    static SCHEDULE: std::sync::OnceLock<([(f32, usize, usize); LENGTH], f32)> =
        std::sync::OnceLock::new();
    let (keys, end) = SCHEDULE.get_or_init(|| {
        let mut keys = [(0., 0, 0); LENGTH];
        let mut k = 0;
        let mut start = 0.;
        for (line, words) in LINES.iter().enumerate() {
            for (column, &byte) in words.iter().enumerate() {
                if byte != b' ' {
                    keys[k] = (start, line, column);
                    k += 1;
                }
                start += key_duration(line, column, byte);
            }
            if line < 2 {
                start += 0.35;
            }
        }
        keys[k..].fill((f32::INFINITY, 3, 0));
        (keys, start)
    });
    let t = t % (end + 1.2);
    let fade = 1. - smooth((t - end - 0.9) / 0.3);
    let next = keys.partition_point(|&(at, _, _)| at <= t);
    let x = (dot.p.0 + 0.5) / 0.09;
    let y = (0.33 - dot.p.1) / 0.3;
    let mut light: f32 = 0.;
    if dot.p.2 > 0. && x >= 0. && (y.round() - y).abs() < 0.3 {
        let cell = (y.round() as i32, x.floor() as usize);
        for &(at, line, col) in &keys[..next] {
            if cell == (line as i32, col) {
                light = 0.75 + 0.25 * (1. - smooth((t - at) / 0.3));
                break;
            }
        }
        let (_, line, col) = keys[next];
        let caret = if line == 3 {
            (2, 9)
        } else {
            (line as i32, col)
        };
        if cell == caret && (t / 0.45).fract() < 0.5 {
            light = 1.;
        }
    }
    dot.light(light * fade, 0.25, 0.);
    dot.alpha = dot.alpha.max(light * fade);
}
