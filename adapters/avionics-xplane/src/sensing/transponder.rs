// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the transponder says.

use avionics_base::readings::{Fact, Failure, Reading, Transponder};
use avionics_base::transponder::{Code, Mode, Working};

use crate::datarefs::transponder::{CODE, FAILS, IDENTIFIES, LIGHT, MODE};
use crate::record::Record;

/// What it says. One that is off, being tested or without power says nothing, and without power
/// nobody hears that it has failed. X-Plane goes on telling its code then.
pub(super) fn transponder(record: &Record, is_fed: bool) -> Transponder {
    if !is_fed {
        return Transponder::default();
    }
    if record.has_failed(FAILS) {
        return failed();
    }
    let Some((mode, working)) = record.number(MODE).and_then(mode) else {
        return Transponder::default();
    };
    Transponder {
        code: told(record.number(CODE).and_then(code)),
        mode: Reading::told(mode),
        working: Reading::told(working),
        replying: told(record.number(LIGHT).map(|light| light != 0.0)),
        identifying: told(record.number(IDENTIFIES).map(|marks| marks != 0.0)),
    }
}

fn failed() -> Transponder {
    Transponder {
        code: Reading::failed(Failure::Told),
        mode: Reading::failed(Failure::Told),
        working: Reading::failed(Failure::Told),
        replying: Reading::failed(Failure::Told),
        identifying: Reading::failed(Failure::Told),
    }
}

fn told<T: Fact>(fact: Option<T>) -> Reading<T> {
    fact.map_or_else(Reading::no_data, Reading::told)
}

/// What the crew has chosen by the `number` of the mode, and what the transponder does in it.
/// X-Plane counts among the modes what others work out: that the aircraft is on the ground, and
/// that a system against collisions is on beside it. The altitude is chosen in all of them. None
/// when it is off or being tested.
fn mode(number: f64) -> Option<(Mode, Working)> {
    let is = |mode: f64| number == mode;
    if is(1.0) {
        Some((Mode::Standby, Working::Standby))
    } else if is(2.0) {
        Some((Mode::On, Working::On))
    } else if is(5.0) {
        Some((Mode::Altitude, Working::Ground))
    } else if is(3.0) || is(6.0) || is(7.0) {
        Some((Mode::Altitude, Working::Altitude))
    } else {
        None
    }
}

/// The code of a `number` with four decimal digits. None when one of them is above seven.
fn code(number: f64) -> Option<Code> {
    let is_whole = number.fract() == 0.0 && (0.0..10_000.0).contains(&number);
    // Below ten thousand, which fits.
    let number = is_whole.then_some(number as u16)?;
    let digits = [1_000, 100, 10, 1].map(|place| ((number / place) % 10) as u8);
    Code::from_digits(digits)
}
