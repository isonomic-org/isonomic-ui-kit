// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Duration;

use gpui::{Rems, rems};
use isonomic_ui_base::{Easing, Spring};

/// Semantic motion policy shared by styled components.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct MotionTokens {
    pub duration_instant: Duration,
    pub duration_fast: Duration,
    pub duration_normal: Duration,
    pub duration_slow: Duration,
    /// Counted changes that should be watched, such as rolling digits.
    pub duration_long: Duration,
    pub easing_enter: Easing,
    pub easing_exit: Easing,
    pub easing_move: Easing,
    pub spring_control: Spring,
    pub spring_move: Spring,
    pub distance_short: Rems,
    pub distance_medium: Rems,
}

impl Default for MotionTokens {
    fn default() -> Self {
        Self {
            duration_instant: Duration::ZERO,
            duration_fast: Duration::from_millis(140),
            duration_normal: Duration::from_millis(200),
            duration_slow: Duration::from_millis(320),
            duration_long: Duration::from_millis(600),
            easing_enter: Easing::cubic_bezier(0.22, 1.0, 0.36, 1.0).unwrap_or(Easing::Linear),
            easing_exit: Easing::cubic_bezier(0.4, 0.0, 1.0, 1.0).unwrap_or(Easing::Linear),
            easing_move: Easing::cubic_bezier(0.2, 0.0, 0.0, 1.0).unwrap_or(Easing::Linear),
            spring_control: Spring::new(Duration::from_millis(180)),
            spring_move: Spring::new(Duration::from_millis(280))
                .with_damping(0.85)
                .with_epsilon(0.1),
            distance_short: rems(0.25),
            distance_medium: rems(0.5),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalized_and_pixel_springs_use_unit_appropriate_tolerances() {
        let motion = MotionTokens::default();

        assert!(motion.spring_control.epsilon() < 0.01);
        assert_eq!(motion.spring_move.epsilon(), 0.1);
    }
}
