// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Days and times of day.

use libm::floor;
use serde::{Deserialize, Serialize};

/// Seconds in a day.
pub const DAY_S: f64 = 86_400.0;
/// Days from 1 March of the year zero to 1 January 1970.
const EPOCH_DAYS: f64 = 719_468.0;
/// Days in the four hundred years the calendar repeats after.
const ERA_DAYS: f64 = 146_097.0;
/// Years in it.
const ERA_YEARS: f64 = 400.0;
/// No day is farther from 1970 than this: the years behind do not fit into a [`Date`].
const MOST_DAYS: f64 = 8e11;

/// A day of the Gregorian calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Date {
    /// The year.
    pub year: i32,
    /// The month, from one.
    pub month: u8,
    /// The day of the month, from one.
    pub day: u8,
}

impl Date {
    /// The day `unix_s` seconds after the beginning of 1970, which itself is also given for what
    /// is no number.
    #[must_use]
    pub fn of(unix_s: f64) -> Self {
        // Years are counted from March, so that the day of a leap year comes last.
        // All of these are whole numbers, which a float holds exactly and never overflows.
        let unix_s = if unix_s.is_nan() { 0.0 } else { unix_s };
        let days = floor(unix_s / DAY_S).clamp(-MOST_DAYS, MOST_DAYS) + EPOCH_DAYS;
        let era = floor(days / ERA_DAYS);
        let of_era = days - era * ERA_DAYS;
        let leaps = floor(of_era / 1_460.0) - floor(of_era / 36_524.0) + floor(of_era / 146_096.0);
        let year_of_era = floor((of_era - leaps) / 365.0);
        let of_year = of_era - days_before(year_of_era);
        let month = floor((5.0 * of_year + 2.0) / 153.0);
        let day = of_year - floor((153.0 * month + 2.0) / 5.0) + 1.0;
        let january = month >= 10.0;
        Self {
            year: (year_of_era + era * ERA_YEARS + f64::from(u8::from(january))) as i32,
            month: (if january { month - 9.0 } else { month + 3.0 }) as u8,
            day: day as u8,
        }
    }

    /// Its beginning, seconds since 1970; none when there is no such day.
    #[must_use]
    pub fn begins_s(self) -> Option<f64> {
        if !(1..=12).contains(&self.month) || !(1..=31).contains(&self.day) {
            return None;
        }
        let early = self.month <= 2;
        let year = f64::from(self.year) - f64::from(u8::from(early));
        let month = f64::from(self.month) + if early { 9.0 } else { -3.0 };
        let of_year = floor((153.0 * month + 2.0) / 5.0) + f64::from(self.day) - 1.0;
        let era = floor(year / ERA_YEARS);
        let of_era = days_before(year - era * ERA_YEARS) + of_year;
        let begins_s = (era * ERA_DAYS + of_era - EPOCH_DAYS) * DAY_S;
        // The thirtieth of February would come out as a day in March.
        (Self::of(begins_s) == self).then_some(begins_s)
    }
}

/// Days of the four hundred years before its year `year_of_era`.
fn days_before(year_of_era: f64) -> f64 {
    year_of_era * 365.0 + floor(year_of_era / 4.0) - floor(year_of_era / 100.0)
}

/// Hours, minutes and seconds of the day at `unix_s` seconds since 1970.
#[must_use]
pub fn time_of_day(unix_s: f64) -> [u32; 3] {
    let days = floor(unix_s / DAY_S);
    let of_day = floor(unix_s - days * DAY_S) as u32;
    [of_day / 3_600, of_day / 60 % 60, of_day % 60]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_and_its_seconds_belong_together() {
        let date = |year, month, day| Date { year, month, day };
        assert_eq!(Date::of(0.0), date(1970, 1, 1));
        assert_eq!(Date::of(951_782_400.0), date(2000, 2, 29));
        assert_eq!(Date::of(1_795_651_199.0), date(2026, 11, 25));
        assert_eq!(date(2026, 11, 26).begins_s(), Some(1_795_651_200.0));
        for day in 0..60_000 {
            let begins_s = f64::from(day) * DAY_S;
            assert_eq!(Date::of(begins_s).begins_s(), Some(begins_s));
        }
        assert_eq!(date(2026, 2, 29).begins_s(), None);
        assert_eq!(date(2026, 13, 1).begins_s(), None);
        assert_eq!(time_of_day(1_795_651_200.0 + 3_723.9), [1, 2, 3]);
    }

    #[test]
    fn a_time_without_a_day_gives_the_nearest_one_and_does_not_overflow() {
        for (unix_s, year) in [
            (f64::INFINITY, i32::MAX),
            (1e300, i32::MAX),
            (f64::NEG_INFINITY, i32::MIN),
            (f64::NAN, 1970),
        ] {
            assert_eq!(Date::of(unix_s).year, year, "{unix_s}");
        }
        for (year, month, day) in [
            (i32::MAX, 12, 31),
            (i32::MIN, 1, 1),
            (-1, 2, 28),
            (0, 2, 29),
        ] {
            let date = Date { year, month, day };
            let begins_s = date.begins_s().expect("a day");
            assert_eq!(Date::of(begins_s), date);
        }
    }
}
