// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::time::Duration;

use rust_i18n::t;

/// "0:08", "12:30" or "1:02:05".
pub(super) fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    match hours {
        0 => format!("{minutes}:{seconds:02}"),
        _ => format!("{hours}:{minutes:02}:{seconds:02}"),
    }
}

/// The place in the sound as a screen reader says it.
pub(super) fn spoken(position: Duration, duration: Duration) -> String {
    if duration < Duration::from_secs(60) {
        t!(
            "AudioPlayer.seconds",
            position = position.as_secs(),
            duration = duration.as_secs_f32().round() as u64
        )
    } else {
        t!(
            "AudioPlayer.time",
            position = clock(position),
            duration = clock(duration)
        )
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_like_a_clock() {
        let clock = |seconds| clock(Duration::from_secs(seconds));
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(8), "0:08");
        assert_eq!(clock(750), "12:30");
        assert_eq!(clock(3725), "1:02:05");
    }

    #[test]
    fn places_are_said_in_words() {
        let spoken = |position, duration| {
            spoken(Duration::from_secs(position), Duration::from_secs(duration))
        };
        assert_eq!(spoken(2, 8), "2 of 8 seconds");
        assert_eq!(spoken(65, 300), "1:05 of 5:00");
    }
}
