// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The time that a satellite receiver gives.

use libm::floor;

use super::{Fact, Failure, Kind, Range, Reading, SecondsOfDay, State, Told};
use crate::calendar::{DAY_S, Date};

/// A day that there is: never the thirtieth of February.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Day(Date);

impl Day {
    /// The day `date`; none when the calendar has no such day.
    #[must_use]
    pub fn new(date: Date) -> Option<Self> {
        date.begins_s().map(|_| Self(date))
    }

    /// Its date.
    #[must_use]
    pub const fn date(self) -> Date {
        self.0
    }
}

impl Fact for Day {}

/// Coordinated universal time, as a satellite receiver gives it for the instant of the message.
/// How long ago that was is for the reader to add. A receiver that has no time yet has no data
/// for either of the two, and one that knows no year has a time and no date.
///
/// It has no leap second: a day has 86 400 seconds, and a second beyond them is no time.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Utc {
    /// The time of day.
    pub time: Reading<SecondsOfDay>,
    /// The date.
    pub date: Reading<Day>,
}

impl Utc {
    /// The time and the date `unix_s` seconds after the beginning of 1970. Both have failed when
    /// that is no number, or so far off that the calendar has no day for it.
    #[must_use]
    pub fn of(unix_s: f64) -> Self {
        let failed = |why| Self {
            time: Reading::failed(why),
            date: Reading::failed(why),
        };
        if !unix_s.is_finite() {
            return failed(Failure::NotFinite);
        }
        let begins_s = floor(unix_s / DAY_S) * DAY_S;
        // A little before midnight is rounded to it, and that is the next day.
        let (begins_s, time_s) = if unix_s - begins_s >= DAY_S {
            (begins_s + DAY_S, 0.0)
        } else {
            (begins_s, unix_s - begins_s)
        };
        let date = Date::of(begins_s);
        let of_day = Range::new(0.0, DAY_S);
        let Some((day, range)) = Day::new(date).zip(of_day) else {
            return failed(Failure::OutOfRange);
        };
        if date.begins_s() != Some(begins_s) {
            return failed(Failure::OutOfRange);
        }
        Self {
            time: Reading::measured(time_s, range),
            date: Reading::told(day),
        }
    }

    /// Seconds since the beginning of 1970, when both the time and the date are valid.
    #[must_use]
    pub fn unix_s(&self) -> Option<f64> {
        let SecondsOfDay(of_day) = self.time.valid()?;
        Some(self.date.known()?.date().begins_s()? + of_day)
    }
}

impl Told for Utc {
    const KIND: Kind = Kind::Position;

    fn outdated(self, state: State) -> Self {
        Self {
            time: self.time.outdated(state),
            date: self.date.outdated(state),
        }
    }
}
