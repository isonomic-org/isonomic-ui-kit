// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use AgentOrbState::*;
use AgentOrbVariant::*;

fn looks() -> Vec<Look> {
    use ThinkingOrbState as Think;
    let mut list: Vec<_> = [
        Think::Working,
        Think::Searching,
        Think::Solving,
        Think::Listening,
        Think::Connecting,
        Think::Weaving,
        Think::Composing,
        Think::Breathing,
        Think::Shaping,
    ]
    .into_iter()
    .map(Look::Thinking)
    .collect();
    for (state, variants) in [
        (Idle, &[Standard, Blink][..]),
        (Working, &[Standard, Gyro]),
        (Reasoning, &[Standard, Twins]),
        (Searching, &[Standard, Lighthouse]),
        (Background, &[Standard, Spiral]),
        (Retrying, &[Standard, Surge]),
        (Compacting, &[Standard, Squeeze, Fuse]),
        (Waiting, &[Standard]),
        (Using, &[Standard, Tap, Scroll, Type, Zoom, Snap, Record]),
    ] {
        for &variant in variants {
            list.push(Look::Agent(state, variant));
        }
    }
    list
}

#[test]
fn all_poses_fit_and_have_stable_counts() {
    let poses = looks();
    assert_eq!(poses.len(), 32);
    for side in [20., 64.] {
        let mut counts = Vec::new();
        for &look in &poses {
            let mut buffer = FrameBuffer::default();
            let pose = still(look, side);
            assert_eq!(&pose, buffer.sample(look, side, None));
            counts.push(pose.dots.len());
            for step in 0..80 {
                let t = step as f32 * 0.17;
                let frame = buffer.sample(look, side, Some(t));
                for dot in &frame.dots {
                    let floor = if matches!(look, Look::Agent(..)) {
                        0.45
                    } else {
                        0.3
                    };
                    assert!(
                        dot.radius >= floor && dot.opacity > 0. && dot.opacity <= 1.,
                        "{look:?} {dot:?}"
                    );
                    assert!(dot.x >= dot.radius && dot.x <= side - dot.radius);
                    assert!(dot.y >= dot.radius && dot.y <= side - dot.radius);
                }
                for link in &frame.links {
                    assert!(link.width >= 0.6 && link.opacity > 0. && link.opacity <= 1.);
                }
            }
            assert_eq!(&pose, buffer.sample(look, side, None));
        }
        let expected = if side == 20. {
            [
                132, 56, 48, 65, 9, 51, 128, 45, 18, 57, 57, 57, 57, 57, 57, 57, 57, 15, 15, 57,
                57, 57, 57, 57, 57, 687, 57, 57, 687, 57, 57, 57,
            ]
        } else {
            [
                516, 203, 216, 207, 48, 147, 478, 396, 24, 178, 178, 180, 179, 177, 178, 176, 177,
                43, 46, 178, 178, 178, 178, 178, 177, 687, 177, 178, 687, 178, 178, 176,
            ]
        };
        assert_eq!(counts, expected);
    }
}

#[test]
fn reusable_and_standalone_samples_agree() {
    let mut buffer = FrameBuffer::default();
    for look in looks() {
        for step in [0., 1., 5., 3., 7.] {
            assert_eq!(
                &frame(look, 20., step),
                buffer.sample(look, 20., Some(step))
            );
        }
    }
}

#[test]
fn dense_looks_reuse_the_same_dot_buffer() {
    let mut buffer = FrameBuffer::default();
    for variant in [Standard, Type] {
        let look = Look::Agent(Using, variant);
        let initial = buffer.sample(look, 20., Some(0.)).dots.as_ptr();
        for step in 1..64 {
            let frame = buffer.sample(look, 20., Some(step as f32 * 0.1));
            assert_eq!(initial, frame.dots.as_ptr());
            assert!(frame.dots.capacity() >= 1000);
            assert_eq!(frame.links.capacity(), 0);
        }
    }
}

#[test]
fn invalid_sizes_and_late_frames_stay_bounded() {
    assert_eq!(safe_side(f32::NAN), 20.);
    assert_eq!(safe_side(f32::INFINITY), 20.);
    assert_eq!(safe_side(f32::MAX), 1024.);
    let look = Look::Agent(Reasoning, Standard);
    assert_eq!(
        frame(look, f32::INFINITY, f32::MAX),
        frame(look, 20., f32::MAX % 86400.)
    );
}
