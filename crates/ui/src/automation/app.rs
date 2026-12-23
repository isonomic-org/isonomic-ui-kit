// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The calls about the application rather than the window: `state` reads
//! facts the application declares, `clock` moves its clock and `seed` fixes
//! its random choices.

use std::{
    rc::Rc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use super::request::Request;
use crate::{App, Window, clock, random};

/// Facts an application declares for tests to assert on, such as its
/// route, the dialog that is open, the state of a link to a service or the
/// downloads that are running: what a test needs to know and the
/// accessibility tree does not say.
///
/// The `state` call answers [`AppState::facts`]. Give an implementation to
/// [`super::AutomationOptions::state`] or [`super::Port::with_state`].
///
/// ```ignore
/// struct Facts(Entity<Shell>);
///
/// impl AppState for Facts {
///     fn facts(&self, _: &mut Window, cx: &mut App) -> serde_json::Value {
///         let shell = self.0.read(cx);
///         json!({ "route": shell.route(), "dialog": shell.open_dialog() })
///     }
/// }
/// ```
pub trait AppState: 'static {
    /// The facts as one JSON object. Called on the application's thread,
    /// once per `state` call, after a frame is drawn.
    fn facts(&self, window: &mut Window, cx: &mut App) -> Value;
}

impl<F> AppState for F
where
    F: Fn(&mut Window, &mut App) -> Value + 'static,
{
    fn facts(&self, window: &mut Window, cx: &mut App) -> Value {
        self(window, cx)
    }
}

/// `state`: every fact, or the one at `key` (dots step into objects).
pub(crate) fn state(
    request: &Request,
    facts: Option<&Rc<dyn AppState>>,
    window: &mut Window,
    cx: &mut App,
) -> Result<Value, String> {
    let facts = facts.ok_or(
        "the application declares no state; give the port an AppState to answer this call",
    )?;
    use crate::test::TestWindowExt as _;
    window.render_frame(cx);
    let all = facts.facts(window, cx);
    let Some(key) = request.str("key")? else {
        return Ok(json!({ "facts": all }));
    };
    let mut value = &all;
    for step in key.split('.') {
        value = value.get(step).ok_or_else(|| {
            let known = value
                .as_object()
                .map(|object| object.keys().cloned().collect::<Vec<_>>().join(", "))
                .unwrap_or_default();
            format!("no fact {key:?}: {step:?} is not one of [{known}]")
        })?;
    }
    Ok(json!({ "key": key, "value": value }))
}

/// `clock`: pins the application's clock at `set` (an RFC 3339 time in UTC
/// or milliseconds since 1970), moves it by `advance` milliseconds, or lets
/// it follow the system again with `release`; answers the time it shows.
pub(crate) fn clock(request: &Request, _: &mut Window, cx: &mut App) -> Result<Value, String> {
    let set = request.args.get("set");
    let advance = request.args.get("advance");
    let release = request.bool("release")?.unwrap_or(false);
    if release && (set.is_some() || advance.is_some()) {
        return Err("\"release\" goes alone, without \"set\" or \"advance\"".into());
    }
    if release {
        clock::unpin(cx);
    }
    if let Some(set) = set {
        clock::pin(cx, time(set)?);
    }
    if let Some(advance) = advance {
        let ms = advance
            .as_u64()
            .ok_or("\"advance\" must be a whole number of milliseconds, 0 or more")?;
        if ms > MAX_ADVANCE_MS {
            return Err(format!(
                "\"advance\" moves the clock by at most {MAX_ADVANCE_MS} ms (100 years) a call"
            ));
        }
        clock::advance(cx, Duration::from_millis(ms))
            .ok_or("\"advance\" moves the clock past what this platform can hold")?;
    }
    if release || set.is_some() || advance.is_some() {
        cx.refresh_windows();
    }
    let now = clock::now(cx);
    Ok(json!({
        "pinned": clock::is_pinned(cx),
        "ms": millis(now),
        "utc": utc(now),
    }))
}

/// The most one `advance` moves the clock: 100 years.
const MAX_ADVANCE_MS: u64 = 100 * 366 * 86_400_000;

/// `seed`: fixes the application's random choices with `value`, or lets
/// them differ again with `release`; answers the seed in force.
pub(crate) fn seed(request: &Request, _: &mut Window, cx: &mut App) -> Result<Value, String> {
    let value = request.args.get("value");
    let release = request.bool("release")?.unwrap_or(false);
    match (value, release) {
        (Some(_), true) => return Err("\"release\" goes alone, without \"value\"".into()),
        (Some(value), false) => {
            let seed = value
                .as_u64()
                .ok_or("\"value\" must be a whole number from 0 to 2^64 - 1")?;
            random::set_seed(cx, Some(seed));
        }
        (None, true) => random::set_seed(cx, None),
        (None, false) => {}
    }
    Ok(json!({ "seed": random::seed(cx) }))
}

fn time(value: &Value) -> Result<SystemTime, String> {
    if let Some(ms) = value.as_u64() {
        return Ok(UNIX_EPOCH + Duration::from_millis(ms));
    }
    let text = value.as_str().ok_or(
        "\"set\" must be a UTC time such as \"2026-12-23T09:30:00Z\" or milliseconds since 1970",
    )?;
    parse_utc(text).ok_or_else(|| {
        format!("bad time {text:?}: write it as YYYY-MM-DDTHH:MM:SS, optional .fraction, then Z")
    })
}

/// Parses `YYYY-MM-DDTHH:MM:SS[.fraction]Z`, from 1970 to 9999.
fn parse_utc(text: &str) -> Option<SystemTime> {
    let text = text.strip_suffix('Z').or_else(|| text.strip_suffix('z'))?;
    let (date, clock) = text.split_once(['T', 't', ' '])?;
    let mut date = date.splitn(3, '-');
    let year: i64 = date.next()?.parse().ok()?;
    let month: u32 = date.next()?.parse().ok()?;
    let day: u32 = date.next()?.parse().ok()?;
    let (clock, fraction) = match clock.split_once('.') {
        Some((clock, fraction)) => (clock, fraction),
        None => (clock, ""),
    };
    let mut clock = clock.splitn(3, ':');
    let hour: u64 = clock.next()?.parse().ok()?;
    let minute: u64 = clock.next()?.parse().ok()?;
    let second: u64 = clock.next()?.parse().ok()?;
    if !(1970..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || day == 0
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 59
        || !fraction.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let days = u64::try_from(days_from_civil(year, month, day)).ok()?;
    let nanos = format!("{fraction:0<9}").get(..9)?.parse::<u32>().ok()?;
    let secs = days * 86_400 + hour * 3_600 + minute * 60 + second;
    UNIX_EPOCH.checked_add(Duration::new(secs, nanos))
}

fn millis(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

/// `time` as `YYYY-MM-DDTHH:MM:SS.mmmZ`.
fn utc(time: SystemTime) -> String {
    let ms = millis(time);
    let (days, rest) = ((ms / 86_400_000) as i64, ms % 86_400_000);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1_000 % 60,
        rest % 1_000
    )
}

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days since 1970-01-01 of a date in the proleptic Gregorian calendar.
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month = i64::from(month);
    let day_of_year =
        (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_part + 2) / 5 + 1) as u32;
    let month = if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    } as u32;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_utc_times() {
        let at = parse_utc("2026-12-23T09:30:05.25Z").unwrap();
        assert_eq!(millis(at), 1_798_018_205_250);
        assert_eq!(utc(at), "2026-12-23T09:30:05.250Z");
        assert_eq!(utc(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
        let leap = parse_utc("2028-02-29T23:59:59Z").unwrap();
        assert_eq!(utc(leap), "2028-02-29T23:59:59.000Z");
        for bad in [
            "2026-12-23T09:30:05",
            "2026-02-30T00:00:00Z",
            "2027-02-29T00:00:00Z",
            "2026-13-01T00:00:00Z",
            "2026-12-23T24:00:00Z",
            "1969-12-31T23:59:59Z",
            "2026-12-23T09:30:05.x1Z",
            "yesterday",
            "10000-01-01T00:00:00Z",
            "9999999999999999-01-01T00:00:00Z",
        ] {
            assert_eq!(parse_utc(bad), None, "{bad}");
        }
    }
}
