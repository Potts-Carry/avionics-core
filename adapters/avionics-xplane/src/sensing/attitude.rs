// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the attitude unit says, and what its accelerometers feel.
//!
//! X-Plane tells how fast its aircraft gains speed in its world, without gravity. What the
//! accelerometers of a unit feel is reckoned of that here: gravity is added and all is laid along
//! the axes of the aircraft, by how it truly lies. That is the only use of the true attitude.
//! The unit then takes gravity off again by the attitude that it has measured itself, as a real
//! one does, so an error of that attitude is in the vertical acceleration too.
//!
//! The accelerometers have no error of their own here. That X-Plane counts the acceleration along
//! its axes as it does the speed, and as zero in steady flight, is what its list says; it has not
//! been measured.

use avionics_base::earth::wrap_360;
use avionics_base::laws::{Lie, load_factor};
use avionics_base::readings::{Attitude, Failure, Heading, Quantity, State};

use super::reading;
use crate::datarefs;
use crate::installation::Ranges;
use crate::record::Record;

/// Standard gravity.
const GRAVITY_M_S2: f64 = 9.806_65;

pub(super) fn attitude(record: &Record, ranges: &Ranges) -> Attitude {
    let failed = has_failed(record);
    let value = |path| record.value(path);
    let load = force_m_s2(record).map(|[_, _, down]| load_factor(down));
    let load = load.map(|load| load.map_or(f64::NAN, Quantity::value));
    Attitude {
        pitch: reading(failed, value(datarefs::PITCH), ranges.pitch),
        bank: reading(failed, value(datarefs::ROLL), ranges.bank),
        side_force: reading(failed, value(datarefs::SIDE_G), ranges.side_force),
        load_factor: reading(failed, load, ranges.load_factor),
        turn: reading(failed, turn(record), ranges.turn),
    }
}

pub(super) fn heading(record: &Record, ranges: &Ranges) -> Heading {
    let magnetometer = record.has_failed(datarefs::MAGNETOMETER_FAILS);
    let failed = magnetometer || has_failed(record);
    let degrees = record.value(datarefs::HEADING).map(wrap_360);
    Heading {
        magnetic: reading(failed, degrees, ranges.bearing),
        magnetometer: if magnetometer {
            State::Failed(Failure::Told)
        } else {
            State::Valid
        },
    }
}

/// The acceleration upward with gravity removed, as the unit works it out for the air data unit.
/// None from a unit that has failed.
pub(crate) fn upward_m_s2(record: &Record) -> Option<f64> {
    if has_failed(record) {
        return None;
    }
    lie(record)?.upward_m_s2(force_m_s2(record)?)
}

fn has_failed(record: &Record) -> bool {
    let mut failures = datarefs::ATTITUDE_FAILS.iter();
    failures.any(|path| record.has_failed(path))
}

/// How the unit has measured that the aircraft lies, as if it headed north. None when that is no
/// number.
fn lie(record: &Record) -> Option<Lie> {
    let half = |path| Some((record.number(path)?.to_radians() / 2.0).sin_cos());
    let ((pitch, level), (bank, upright)) = (half(datarefs::PITCH)?, half(datarefs::ROLL)?);
    Lie::of([
        level * upright,
        level * bank,
        pitch * upright,
        -pitch * bank,
    ])
}

/// What the accelerometers feel forward, to the right and down, metres a second squared.
fn force_m_s2(record: &Record) -> Option<[f64; 3]> {
    let value = |path| record.value(path);
    let turned = |path| Some(value(path)?.to_radians().sin_cos());
    let [east, up, south] = datarefs::ACCELERATION.map(value);
    let (east, north, down) = (east?, -south?, -up? - GRAVITY_M_S2);
    let (pitch_sin, pitch_cos) = turned(datarefs::TRUE_PITCH)?;
    let (bank_sin, bank_cos) = turned(datarefs::TRUE_ROLL)?;
    let (heading_sin, heading_cos) = turned(datarefs::TRUE_HEADING)?;
    let ahead = north * heading_cos + east * heading_sin;
    let right = east * heading_cos - north * heading_sin;
    // Down through the floor of an aircraft that has its nose up and its wings level.
    let floor = ahead * pitch_sin + down * pitch_cos;
    Some([
        ahead * pitch_cos - down * pitch_sin,
        right * bank_cos + floor * bank_sin,
        floor * bank_cos - right * bank_sin,
    ])
}

/// The gyroscopes are fixed to the aircraft: in a bank part of the turn is felt as pitching.
fn turn(record: &Record) -> Option<f64> {
    let value = |path| record.value(path).map(f64::to_radians);
    let (pitch, bank) = (value(datarefs::PITCH)?, value(datarefs::ROLL)?);
    let rates = [
        0.0,
        value(datarefs::PITCH_RATE)?,
        value(datarefs::YAW_RATE)?,
    ];
    let mut felt = [pitch, bank].into_iter().chain(rates);
    if !felt.all(f64::is_finite) {
        return Some(f64::NAN);
    }
    lie(record)?.turn(rates).map(Quantity::value)
}
