// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use core::time::Duration;

use super::*;
use crate::time::{STEP, Time};

const AT: Time = Time::from_micros(10_000_000);
const ALL_ROUND: (f64, f64) = (0.0, 360.0);

fn range<Q: Quantity>((least, greatest): (f64, f64)) -> Range<Q> {
    Range::new(least, greatest).expect("a range")
}

fn knots(value: f64) -> Reading<Knots> {
    Reading::measured(value, range((0.0, 450.0)))
}

fn after(age: Duration) -> Time {
    Time::from_micros(AT.micros() + u64::try_from(age.as_micros()).expect("a short time"))
}

const FROM: Source = Source::Unit(attitude_unit(1));

const fn attitude_unit(number: u8) -> Unit {
    Unit {
        kind: UnitKind::Attitude,
        number,
    }
}

fn message<T>(body: T) -> Message<T> {
    Message::measured(AT, UnitKind::Attitude, 1, body)
}

#[test]
fn a_value_that_cannot_have_been_measured_has_failed_and_is_not_cut() {
    for good in [0.0, 251.5, 450.0] {
        assert_eq!(knots(good).valid(), Some(Knots(good)));
        assert_eq!(knots(good).state(), State::Valid);
    }
    for (bad, why) in [
        (-0.1, Failure::OutOfRange),
        (450.1, Failure::OutOfRange),
        (f64::NAN, Failure::NotFinite),
        (f64::INFINITY, Failure::NotFinite),
        (f64::NEG_INFINITY, Failure::NotFinite),
    ] {
        let test = Reading::test(bad, range::<Knots>((0.0, 450.0)));
        assert_eq!(knots(bad), Reading::failed(why), "{bad}");
        assert_eq!(test, Reading::failed(why), "{bad}");
        assert_eq!(knots(bad).state(), State::Failed(why), "{bad}");
    }
}

#[test]
fn north_is_nought_and_never_360() {
    let bearing = |value| Reading::<Bearing>::measured(value, range(ALL_ROUND));
    assert_eq!(bearing(0.0).valid(), Some(Bearing(0.0)));
    assert_eq!(bearing(359.999).valid(), Some(Bearing(359.999)));
    let beyond = State::Failed(Failure::OutOfRange);
    assert_eq!(bearing(360.0).state(), beyond);
}

#[test]
fn a_range_has_two_ends_in_order() {
    let none = [(1.0, 0.0), (f64::NAN, 1.0), (0.0, f64::INFINITY)];
    for (least, greatest) in none {
        assert_eq!(Range::<Feet>::new(least, greatest), None);
    }
}

#[test]
fn a_test_gives_no_value_but_to_the_page_that_shows_it() {
    let test = Reading::test(120.0, range::<Knots>((0.0, 450.0)));
    assert_eq!((test.state(), test.valid()), (State::Test, None));
    assert_eq!(test.figure_of_test(), Some(Knots(120.0)));
    assert_eq!(knots(120.0).figure_of_test(), None);
}

#[test]
fn what_is_worked_out_keeps_the_state_and_is_measured_again() {
    let to = range::<Mach>((0.0, 1.0));
    let mach = |reading: Reading<Knots>| reading.map(to, |knots| knots.value() / 400.0);
    assert_eq!(mach(knots(200.0)).valid(), Some(Mach(0.5)));
    assert_eq!(mach(Reading::no_data()), Reading::no_data());
    let failed = Reading::failed(Failure::Told);
    assert_eq!(mach(failed), Reading::failed(Failure::Told));
    let test = Reading::test(200.0, range((0.0, 450.0)));
    assert_eq!(mach(test).figure_of_test(), Some(Mach(0.5)));
    let beyond = Reading::failed(Failure::OutOfRange);
    assert_eq!(mach(knots(440.0)), beyond);
    let divided = knots(0.0).map(to, |zero| 1.0 / zero.value());
    assert_eq!(divided, Reading::failed(Failure::NotFinite));
}

#[test]
fn each_kind_is_given_anew_before_it_is_old_and_is_old_before_it_has_failed() {
    for kind in Kind::ALL {
        let limits = kind.limits();
        assert!(limits.new_after < limits.no_data_after, "{kind:?}");
        assert!(limits.no_data_after < limits.failed_after, "{kind:?}");
    }
}

/// Every reading of `body`, by `states`, is valid up to the first limit, without data up to
/// the second, and failed after it.
fn grows_old<T: Told, const N: usize>(body: T, states: impl Fn(T) -> [State; N]) {
    let Limits {
        no_data_after,
        failed_after,
        ..
    } = T::KIND.limits();
    let moment = Duration::from_micros(1);
    for (age, state) in [
        (Duration::ZERO, State::Valid),
        (no_data_after, State::Valid),
        (no_data_after + moment, State::NoData),
        (failed_after, State::NoData),
        (failed_after + moment, State::Failed(Failure::Silent)),
    ] {
        let message = message(body);
        assert_eq!((message.at(), message.from()), (AT, FROM));
        assert_eq!(
            states(message.read_at(after(age))),
            [state; N],
            "{:?}, {age:?}",
            T::KIND
        );
    }
}

fn whole<Q: Quantity>() -> Reading<Q> {
    Reading::measured(1.0, range(ALL_ROUND))
}

#[test]
fn every_reading_of_every_body_grows_old() {
    let attitude = Attitude {
        pitch: whole(),
        bank: whole(),
        side_force: whole(),
        turn: whole(),
    };
    grows_old(attitude, |told| {
        let force = told.side_force.state();
        [
            told.pitch.state(),
            told.bank.state(),
            force,
            told.turn.state(),
        ]
    });
    let heading = Heading {
        magnetic: whole(),
        magnetometer: State::Valid,
    };
    grows_old(heading, |told| [told.magnetic.state(), told.magnetometer]);
    let track = Track {
        true_track: whole(),
        ground_speed: whole(),
    };
    grows_old(track, |told| {
        [told.true_track.state(), told.ground_speed.state()]
    });
    let air = AirData {
        airspeed: whole(),
        mach: whole(),
        pressure_altitude: whole(),
        vertical_speed: whole(),
        outside_temperature: whole(),
    };
    grows_old(air, |told| {
        [
            told.airspeed.state(),
            told.mach.state(),
            told.pressure_altitude.state(),
            told.vertical_speed.state(),
            told.outside_temperature.state(),
        ]
    });
}

#[test]
fn what_is_worked_out_is_as_old_as_the_oldest_in_it() {
    let track = Track {
        true_track: whole(),
        ground_speed: whole(),
    };
    let age = Kind::Position.limits().no_data_after + Duration::from_micros(1);
    let now = after(age);
    for (first, others) in [(AT, [now, now]), (now, [AT, now]), (now, [now, AT])] {
        let message = Message::worked_out(Part::Sources, attitude_unit(1), first, others, track);
        assert_eq!(message.at(), AT);
        assert_eq!(message.read_at(now).ground_speed.valid(), None);
    }
    let alone = Message::worked_out(Part::Sources, attitude_unit(1), now, [], track);
    assert_eq!(alone.read_at(now), track);
}

/// Otherwise the difference of two units would look like a turn within one step.
#[test]
fn another_unit_chosen_is_another_source() {
    let [first, second] = [1, 2].map(|number| {
        let unit = attitude_unit(number);
        Message::worked_out(Part::Sources, unit, AT, [], whole::<Degrees>())
    });
    assert_ne!(first.from(), second.from());
    let unit = attitude_unit(2);
    let part = Part::Sources;
    assert_eq!(second.from(), Source::Part { part, unit });
}

/// Reading it early or copying it does not keep a value alive.
#[test]
fn an_old_message_gives_no_value_whatever_was_done_with_it_before() {
    let track = Track {
        true_track: whole(),
        ground_speed: whole(),
    };
    let message = message(track);
    let copy = message;
    assert_eq!(message.read_at(AT).ground_speed.valid(), Some(Knots(1.0)));
    let limits = Kind::Position.limits();
    for age in [limits.no_data_after, limits.failed_after] {
        let read = copy.read_at(after(age + Duration::from_micros(1)));
        assert_eq!(read.true_track.valid(), None);
        assert_eq!(read.ground_speed.valid(), None);
        assert_eq!(
            read.ground_speed
                .map(range(ALL_ROUND), |knots| knots.value())
                .valid(),
            None::<Knots>
        );
    }
}

#[test]
fn a_failure_keeps_its_cause_and_does_not_turn_into_missing_data_with_age() {
    let heading = Heading {
        magnetic: Reading::failed(Failure::Told),
        magnetometer: State::NoData,
    };
    let read = |age| message(heading).read_at(after(Duration::from_millis(age)));
    assert_eq!(read(0), heading);
    assert_eq!(read(300), heading);
    let silent = State::Failed(Failure::Silent);
    assert_eq!(read(600).magnetometer, silent);
    assert_eq!(read(600).magnetic, heading.magnetic);
}

#[test]
fn a_message_from_the_future_is_new_for_a_step_and_then_its_unit_has_failed() {
    let state = |now| Kind::Position.limits().state(after(STEP), now);
    assert_eq!(state(AT), State::Valid);
    let early = Message::measured(after(STEP), UnitKind::Attitude, 1, Heading::default());
    assert_eq!(early.at(), after(STEP), "rates divide by it");
    let ahead = State::Failed(Failure::Ahead);
    assert_eq!(state(Time::from_micros(AT.micros() - 1)), ahead);
}
