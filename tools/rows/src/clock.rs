// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The RFC 3339 times nextest writes, as `SystemTime`.
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Reads `2026-12-24T13:54:42.457-05:00` or a `Z` time. Times before 1970 are refused.
pub fn rfc3339(text: &str) -> Option<SystemTime> {
    let (date, time) = text.split_once('T')?;
    let (time, offset) = match time.strip_suffix('Z') {
        Some(time) => (time, 0),
        None => {
            let (time, zone) = time.split_at_checked(time.find(['+', '-'])?)?;
            let sign = if zone.starts_with('-') { -1 } else { 1 };
            let (hours, minutes) = zone.get(1..)?.split_once(':')?;
            (
                time,
                sign * (number(hours, 23)? * 60 + number(minutes, 59)?) * 60,
            )
        }
    };
    let mut date = date.split('-');
    let year = number(date.next()?, 9999)?;
    let month = number(date.next()?, 12)?;
    let day = number(date.next()?, 31)?;
    let (time, fraction) = time.split_once('.').unwrap_or((time, "0"));
    let mut time = time.split(':');
    let hour = number(time.next()?, 23)?;
    let minute = number(time.next()?, 59)?;
    let second = number(time.next()?, 60)?;
    let nanos: String = fraction
        .chars()
        .chain("000000000".chars())
        .take(9)
        .collect();
    let seconds = days(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second - offset;
    let whole = Duration::from_secs(u64::try_from(seconds).ok()?);
    let part = Duration::from_nanos(u64::try_from(number(&nanos, 999_999_999)?).ok()?);
    UNIX_EPOCH.checked_add(whole.checked_add(part)?)
}

fn number(text: &str, most: i64) -> Option<i64> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let value = digits.then(|| text.parse::<i64>().ok())??;
    (value <= most).then_some(value)
}

/// Days from 1970-01-01, counting years from March so the leap day ends a year.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

#[cfg(test)]
mod tests;
