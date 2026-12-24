// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

/// One moment of sound for the left and the right.
pub(super) type Stereo = [f32; 2];

/// Turns interleaved samples of any number of channels into stereo.
pub(super) fn to_stereo(samples: &[f32], channels: usize, out: &mut Vec<Stereo>) {
    /// How much of the middle speaker goes to each side.
    const MIDDLE: f32 = std::f32::consts::FRAC_1_SQRT_2;
    out.extend(
        samples
            .chunks_exact(channels.max(1))
            .map(|frame| match *frame {
                [one] => [one, one],
                // Four are two in front and two behind.
                [left, right] | [left, right, _, _] => [left, right],
                [left, right, middle, ..] => {
                    let side = |side: f32| (side + middle * MIDDLE) / (1. + MIDDLE);
                    [side(left), side(right)]
                }
                [] => [0., 0.],
            }),
    );
}

/// Changes the sample rate, carrying on from one piece of sound to the next.
pub(super) struct Resampler {
    /// Input frames for each output frame.
    step: f64,
    /// Where the next output frame lies, in input frames after `history[1]`.
    position: f64,
    /// The last three input frames.
    history: [Stereo; 3],
}

impl Resampler {
    pub(super) fn new(from: u32, to: u32) -> Self {
        Self {
            step: from.max(1) as f64 / to.max(1) as f64,
            position: 2.,
            history: [[0.; 2]; 3],
        }
    }

    pub(super) fn push(&mut self, input: Vec<Stereo>) -> Vec<Stereo> {
        if self.step == 1. {
            return input;
        }
        let mut out = Vec::with_capacity((input.len() as f64 / self.step) as usize + 2);
        for frame in input {
            // A smooth curve through four frames, between the middle two.
            let [a, b, c] = self.history;
            while self.position < 1. {
                let t = self.position as f32;
                out.push(std::array::from_fn(|side| {
                    curve([a[side], b[side], c[side], frame[side]], t)
                }));
                self.position += self.step;
            }
            self.position -= 1.;
            self.history = [b, c, frame];
        }
        out
    }
}

/// The value at `t` between the middle two of four evenly spaced points.
fn curve([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    let first = (c - a) / 2.;
    let second = a - 2.5 * b + 2. * c - d / 2.;
    let third = (d - a) / 2. + 1.5 * (b - c);
    ((third * t + second) * t + first) * t + b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, frames: usize) -> Vec<Stereo> {
        (0..frames)
            .map(|ix| {
                let value = (ix as f32 / rate as f32 * 440. * std::f32::consts::TAU).sin();
                [value, -value]
            })
            .collect()
    }

    #[test]
    fn any_number_of_channels_becomes_two() {
        let stereo = |samples: &[f32], channels| {
            let mut out = Vec::new();
            to_stereo(samples, channels, &mut out);
            out
        };
        assert_eq!(stereo(&[0.5, -0.5], 1), [[0.5, 0.5], [-0.5, -0.5]]);
        assert_eq!(stereo(&[0.5, -0.5], 2), [[0.5, -0.5]]);
        let [left, right] = stereo(&[1., 0., 1., 0., 0., 0.], 6)[0];
        assert!((left - 1.).abs() < 1e-6 && right < left && right > 0.);
        assert!(stereo(&[], 2).is_empty());
    }

    #[test]
    fn a_tone_keeps_its_pitch_and_length_at_another_rate() {
        for (from, to) in [(44_100, 48_000), (48_000, 44_100), (8_000, 48_000)] {
            let mut resampler = Resampler::new(from, to);
            let input = tone(from, from as usize / 2);
            // In uneven pieces, as a decoder hands them over.
            let out: Vec<Stereo> = input
                .chunks(577)
                .flat_map(|piece| resampler.push(piece.to_vec()))
                .collect();
            // The curve needs the two frames after each place.
            let short = to as usize / 2 - out.len();
            assert!(short <= (2 * to).div_ceil(from) as usize, "{short}");
            let expected = tone(to, out.len());
            for ix in 100..out.len() - 100 {
                let error = (out[ix][0] - expected[ix][0]).abs();
                assert!(error < 0.06, "{from} to {to}, frame {ix}: {error}");
            }
        }
    }

    #[test]
    fn the_same_rate_changes_nothing() {
        let input = tone(48_000, 100);
        assert_eq!(Resampler::new(48_000, 48_000).push(input.clone()), input);
    }
}
