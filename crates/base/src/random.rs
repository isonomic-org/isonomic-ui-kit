// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The application's random choices.
//!
//! A view that picks something at random (a placeholder, a colour, a tip of
//! the day, a jitter) draws from [`next_u64`] or a [`Random`] made by
//! [`rng`] instead of its own generator. In an application the numbers
//! differ on every run. A test fixes them with [`set_seed`], so the same
//! steps make the same choices on every run and on every machine.
//!
//! Setting a seed is only available with the `test-support` feature.

use std::hash::{BuildHasher as _, Hasher as _};

use gpui::{App, Global};

#[derive(Default)]
struct RandomState {
    seed: Option<u64>,
    state: Option<u64>,
}

impl Global for RandomState {}

/// The seed a test set, if any.
pub fn seed(cx: &App) -> Option<u64> {
    cx.try_global::<RandomState>().and_then(|state| state.seed)
}

/// The next number of the application's sequence: fixed by the seed when a
/// test set one, different on every run otherwise.
pub fn next_u64(cx: &mut App) -> u64 {
    let random = cx.default_global::<RandomState>();
    let state = random.state.get_or_insert_with(entropy);
    let (value, next) = splitmix64(*state);
    *state = next;
    value
}

/// A generator of its own, seeded from the application's sequence, for a
/// view that needs several numbers at once.
pub fn rng(cx: &mut App) -> Random {
    Random(next_u64(cx))
}

/// Fixes the application's sequence: after `set_seed(cx, Some(n))` the
/// numbers repeat for the same `n`; `None` makes them differ again.
#[cfg(feature = "test-support")]
pub fn set_seed(cx: &mut App, seed: Option<u64>) {
    let random = cx.default_global::<RandomState>();
    random.seed = seed;
    random.state = seed;
}

/// A small, fast generator (SplitMix64). Not for anything secret.
#[derive(Clone, Debug)]
pub struct Random(u64);

impl Random {
    /// A generator that yields the same numbers for the same seed.
    pub fn from_seed(seed: u64) -> Self {
        Self(seed)
    }

    /// The next number.
    pub fn next_u64(&mut self) -> u64 {
        let (value, next) = splitmix64(self.0);
        self.0 = next;
        value
    }

    /// A number below `bound`, or 0 when `bound` is 0.
    pub fn below(&mut self, bound: u64) -> u64 {
        if bound == 0 {
            return 0;
        }
        // Multiply-shift: no division, and close to uniform for any bound.
        ((u128::from(self.next_u64()) * u128::from(bound)) >> 64) as u64
    }

    /// A number in 0..1.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// One of `items`, or `None` when there are none.
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        let ix = self.below(items.len() as u64) as usize;
        items.get(ix)
    }
}

fn splitmix64(state: u64) -> (u64, u64) {
    let next = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = next;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (z ^ (z >> 31), next)
}

fn entropy() -> u64 {
    // The standard library seeds each hasher from the system's random source.
    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u64(0);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_numbers() {
        let mut a = Random::from_seed(7);
        let mut b = Random::from_seed(7);
        let first: Vec<u64> = (0..4).map(|_| a.next_u64()).collect();
        assert_eq!(first, (0..4).map(|_| b.next_u64()).collect::<Vec<_>>());
        assert_ne!(first[0], first[1]);
        assert!((0..100).all(|_| a.below(6) < 6));
        assert_eq!(a.below(0), 0);
        assert!((0..100).all(|_| (0.0..1.0).contains(&a.unit())));
        assert_eq!(a.pick::<u8>(&[]), None);
    }

    #[cfg(feature = "test-support")]
    #[gpui::test]
    fn a_seed_fixes_the_application_sequence(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            set_seed(cx, Some(42));
            assert_eq!(seed(cx), Some(42));
            let first = (next_u64(cx), rng(cx).next_u64());
            set_seed(cx, Some(42));
            assert_eq!((next_u64(cx), rng(cx).next_u64()), first);
            set_seed(cx, None);
            assert_eq!(seed(cx), None);
        });
    }
}
