// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The time the clocks of an airport show.

use libm::ceil;
use serde::{Deserialize, Serialize};

use crate::calendar::{DAY_S, Date};
use crate::memory::Name;

/// Seconds in a minute.
const MINUTE_S: f64 = 60.0;
/// The minute of the day, by their own time, clocks are put forward and back at.
const CHANGE_MIN: f64 = 120.0;

/// An offset as it is written. The longest that sixteen bits of minutes give is `UTC-546:08`.
pub type WrittenOffset = Name<10>;

/// A time zone of the United States.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeZone {
    /// Minutes standard time is ahead of coordinated universal time, west negative.
    pub standard_min: i16,
    /// Clocks are an hour ahead of it from the second Sunday of March to the first of
    /// November.
    pub daylight: bool,
}

impl TimeZone {
    /// Minutes its clocks are ahead of coordinated universal time at `utc_s`, seconds since
    /// 1970.
    #[must_use]
    pub fn offset_min(self, utc_s: f64) -> i16 {
        if self.daylight && self.is_summer(utc_s) {
            self.standard_min.saturating_add(60)
        } else {
            self.standard_min
        }
    }

    /// That offset as it is written, `UTC-5` or `UTC-3:30`.
    #[must_use]
    pub fn written(self, utc_s: f64) -> WrittenOffset {
        let offset = self.offset_min(utc_s);
        let sign = if offset < 0 { '-' } else { '+' };
        let (hours, minutes) = (offset.unsigned_abs() / 60, offset.unsigned_abs() % 60);
        let written = if minutes == 0 {
            WrittenOffset::written(format_args!("UTC{sign}{hours}"))
        } else {
            WrittenOffset::written(format_args!("UTC{sign}{hours}:{minutes:02}"))
        };
        // There is room for every number of minutes there is.
        written.unwrap_or_default()
    }

    fn is_summer(self, utc_s: f64) -> bool {
        let standard_s = utc_s + f64::from(self.standard_min) * MINUTE_S;
        let year = Date::of(standard_s).year;
        let change = |month, sunday| {
            sunday_s(year, month, sunday).map(|day_s| day_s + CHANGE_MIN * MINUTE_S)
        };
        let (Some(forward_s), Some(back_s)) = (change(3, 2), change(11, 1)) else {
            return false;
        };
        // In November two o'clock is that of the clocks still put forward.
        (forward_s..back_s - 60.0 * MINUTE_S).contains(&standard_s)
    }
}

/// The beginning of the `count`th Sunday of a month, seconds since 1970.
fn sunday_s(year: i32, month: u8, count: u8) -> Option<f64> {
    let first_s = Date {
        year,
        month,
        day: 1,
    }
    .begins_s()?;
    // The first day of 1970 was a Thursday.
    let weekday = first_s / DAY_S + 4.0;
    let to_sunday = ceil(weekday / 7.0) * 7.0 - weekday;
    let weeks = f64::from(count.saturating_sub(1));
    Some(first_s + (to_sunday + 7.0 * weeks) * DAY_S)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EASTERN: TimeZone = TimeZone {
        standard_min: -300,
        daylight: true,
    };

    /// Seconds since 1970 of an hour and a minute of a day of 2026.
    fn at(month: u8, day: u8, hour: u32, minute: u32) -> f64 {
        let date = Date {
            year: 2026,
            month,
            day,
        };
        date.begins_s().unwrap() + f64::from(hour * 3_600 + minute * 60)
    }

    #[test]
    fn clocks_go_forward_in_march_and_back_in_november() {
        // Two o'clock in the morning in the east is seven, and six in summer.
        for (utc_s, offset) in [
            (at(1, 15, 12, 0), -300),
            (at(3, 8, 6, 59), -300),
            (at(3, 8, 7, 0), -240),
            (at(7, 4, 0, 0), -240),
            (at(11, 1, 5, 59), -240),
            (at(11, 1, 6, 0), -300),
            (at(12, 23, 0, 0), -300),
        ] {
            assert_eq!(EASTERN.offset_min(utc_s), offset, "{utc_s}");
        }
        let phoenix = TimeZone {
            standard_min: -420,
            daylight: false,
        };
        assert_eq!(phoenix.offset_min(at(7, 4, 0, 0)), -420);
    }

    #[test]
    fn an_offset_is_written_in_hours() {
        let zone = |standard_min| TimeZone {
            standard_min,
            daylight: false,
        };
        assert_eq!(EASTERN.written(at(7, 4, 0, 0)), "UTC-4");
        assert_eq!(zone(600).written(0.0), "UTC+10");
        assert_eq!(zone(-210).written(0.0), "UTC-3:30");
        assert_eq!(zone(i16::MIN).written(0.0), "UTC-546:08");
        assert_eq!(zone(i16::MAX).written(0.0), "UTC+546:07");
    }
}
