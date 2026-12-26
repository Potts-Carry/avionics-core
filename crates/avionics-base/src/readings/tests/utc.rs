// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;
use crate::calendar::Date;

/// 1 January 2027, 00:00.
const NEW_YEAR_S: f64 = 1_798_761_600.0;

fn at(unix_s: f64) -> (f64, Date) {
    let utc = Utc::of(unix_s);
    let time = utc.time.valid().expect("a time").0;
    (time, utc.date.known().expect("a date").date())
}

fn date(year: i32, month: u8, day: u8) -> Date {
    Date { year, month, day }
}

#[test]
fn at_midnight_the_time_begins_again_and_the_date_goes_on() {
    // 28 February of a year that has no 29th.
    let midnight_s = date(2026, 3, 1).begins_s().expect("a day");
    assert_eq!(at(midnight_s - 0.5), (86_399.5, date(2026, 2, 28)));
    assert_eq!(at(midnight_s), (0.0, date(2026, 3, 1)));
    // As near before midnight as a number can be.
    let (time, day) = at(-1e-12);
    assert!((0.0..86_400.0).contains(&time), "{time}");
    assert_eq!((time, day), (0.0, date(1970, 1, 1)));
}

#[test]
fn the_year_changes_with_its_last_second() {
    assert_eq!(at(NEW_YEAR_S - 1.0), (86_399.0, date(2026, 12, 31)));
    assert_eq!(at(NEW_YEAR_S), (0.0, date(2027, 1, 1)));
    for unix_s in [NEW_YEAR_S - 0.25, NEW_YEAR_S, NEW_YEAR_S + 40_000.5] {
        assert_eq!(Utc::of(unix_s).unix_s(), Some(unix_s));
    }
}

#[test]
fn a_time_without_a_year_has_no_date_and_goes_on_being_a_time() {
    let without = Utc {
        date: Reading::no_data(),
        ..Utc::of(NEW_YEAR_S + 60.0)
    };
    assert_eq!(without.time.valid(), Some(SecondsOfDay(60.0)));
    assert_eq!((without.date.known(), without.unix_s()), (None, None));
    let none = Utc::default();
    let states = (none.time.state(), none.date.state());
    assert_eq!(states, (State::NoData, State::NoData));
}

#[test]
fn what_is_no_time_has_failed() {
    let failed = |unix_s| {
        let utc = Utc::of(unix_s);
        assert_eq!(utc.time.state(), utc.date.state(), "{unix_s}");
        utc.time.state()
    };
    assert_eq!(failed(f64::NAN), State::Failed(Failure::NotFinite));
    assert_eq!(failed(f64::INFINITY), State::Failed(Failure::NotFinite));
    assert_eq!(failed(1e300), State::Failed(Failure::OutOfRange));
    assert_eq!(Day::new(date(2026, 2, 30)), None);
    let beyond = Reading::<SecondsOfDay>::measured(86_400.0, range((0.0, 86_400.0)));
    assert_eq!(beyond.state(), State::Failed(Failure::OutOfRange));
}

#[test]
fn a_time_grows_old_like_a_place() {
    grows_old(Utc::of(NEW_YEAR_S), |told| {
        [told.time.state(), told.date.state()]
    });
}
