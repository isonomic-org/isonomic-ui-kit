// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The application's clock: what time a view shows and compares against.
//!
//! A view that says "overdue", "expires in 4 minutes" or "sent 2 hours
//! ago" reads the time from [`now`] (wall clock) or [`instant`] (monotonic)
//! instead of the system. In an application they are the system clock.
//! A test pins them with [`pin`] and moves them with [`advance`], so rows
//! that depend on time are checked without waiting: after a change, views
//! that read the clock show the new time at their next frame.
//!
//! Pinning stops the clock; it moves only when a test moves it. It does not
//! fire timers: work scheduled on the executor still runs on real time.
//! Pinning is only available with the `test-support` feature.

#[cfg(feature = "test-support")]
use std::time::Duration;
use std::time::{Instant, SystemTime};

use gpui::{App, Global};

/// The clock a test has pinned, if any.
#[derive(Clone, Copy, Debug)]
struct Pinned {
    system: SystemTime,
    instant: Instant,
}

#[derive(Default)]
struct ClockState {
    pinned: Option<Pinned>,
}

impl Global for ClockState {}

fn pinned(cx: &App) -> Option<Pinned> {
    cx.try_global::<ClockState>().and_then(|state| state.pinned)
}

/// The wall-clock time the application shows: the system's, or the time a
/// test pinned.
pub fn now(cx: &App) -> SystemTime {
    pinned(cx).map_or_else(SystemTime::now, |pinned| pinned.system)
}

/// The monotonic time the application measures intervals with: the
/// system's, or the pinned clock's, which moves only with [`advance`].
pub fn instant(cx: &App) -> Instant {
    pinned(cx).map_or_else(Instant::now, |pinned| pinned.instant)
}

/// Whether a test has pinned the clock.
pub fn is_pinned(cx: &App) -> bool {
    pinned(cx).is_some()
}

/// Stops the clock at `at`. Later calls to [`now`] answer `at`, and
/// [`instant`] stays where it was when the clock was first pinned.
#[cfg(feature = "test-support")]
pub fn pin(cx: &mut App, at: SystemTime) {
    let instant = pinned(cx).map_or_else(Instant::now, |pinned| pinned.instant);
    cx.default_global::<ClockState>().pinned = Some(Pinned {
        system: at,
        instant,
    });
}

/// Moves the clock forward by `by`, both wall-clock and monotonic, and
/// answers the new time. An unpinned clock is pinned at the current time
/// first. Answers `None`, and leaves the clock alone, when the new time is
/// past what the platform can hold.
#[cfg(feature = "test-support")]
pub fn advance(cx: &mut App, by: Duration) -> Option<SystemTime> {
    let current = pinned(cx).unwrap_or_else(|| Pinned {
        system: SystemTime::now(),
        instant: Instant::now(),
    });
    let next = Pinned {
        system: current.system.checked_add(by)?,
        instant: current.instant.checked_add(by)?,
    };
    cx.default_global::<ClockState>().pinned = Some(next);
    Some(next.system)
}

/// Lets the clock follow the system again.
#[cfg(feature = "test-support")]
pub fn unpin(cx: &mut App) {
    if let Some(state) = cx.try_global::<ClockState>()
        && state.pinned.is_some()
    {
        cx.global_mut::<ClockState>().pinned = None;
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn a_pinned_clock_moves_only_when_advanced(cx: &mut TestAppContext) {
        cx.update(|cx| {
            assert!(!is_pinned(cx));
            let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000);
            pin(cx, at);
            assert_eq!(now(cx), at);
            let start = instant(cx);
            assert_eq!(instant(cx), start);
            assert_eq!(
                advance(cx, Duration::from_secs(90)),
                Some(at + Duration::from_secs(90))
            );
            assert_eq!(advance(cx, Duration::MAX), None);
            assert_eq!(now(cx), at + Duration::from_secs(90));
            assert_eq!(now(cx), at + Duration::from_secs(90));
            assert_eq!(instant(cx) - start, Duration::from_secs(90));
            unpin(cx);
            assert!(!is_pinned(cx));
        });
    }
}
