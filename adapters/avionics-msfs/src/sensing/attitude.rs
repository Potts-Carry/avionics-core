// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The unit that measures how the aircraft lies. The simulator tells how it really lies; this is what
//! stands between that and every display, and the only reader of it.
//!
//! The unit has a range and a resolution, it works only with power, it fails when the simulator says so,
//! and it aligns before it says anything again. While it aligns it has no data. When an aircraft
//! is first heard of with its unit working, that is taken to have aligned long ago: nothing tells
//! since when.
//!
//! **What it does not have is assumed away:** no lag, no drift, no error in a turn or while the
//! aircraft gains speed, no error of the magnetic field near iron, and no alignment that is spoiled
//! by movement.

use avionics_base::earth::wrap_360;
use avionics_base::readings::{Attitude, Failure, Heading, Quantity, Reading, State};
use avionics_base::time::Time;

use super::reading;
use crate::installation::{AttitudeUnit, Ranges};
use crate::names;
use crate::record::{Condition, Record};

/// Feet per second squared in one unit of standard gravity.
const GRAVITY_FT_S2: f64 = 32.174_05;

/// What the unit does.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Stage {
    /// It has not been heard of yet.
    #[default]
    Unknown,
    /// It does not work, or has failed.
    Down,
    /// It aligns, and began then.
    Aligns(Time),
    /// It measures.
    Measures,
}

/// The unit with what it remembers.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Unit(Stage);

impl Unit {
    /// What the unit says at the instant `at`, in which `record` was told. Nothing at all without
    /// power.
    pub(super) fn measure(
        &mut self,
        record: &Record,
        at: Time,
        fitted: &AttitudeUnit,
        ranges: &Ranges,
    ) -> Option<(Attitude, Heading)> {
        let condition = match record.condition(names::ATTITUDE_FAILS) {
            Condition::Works if !has_power(record, fitted) => Condition::Blank,
            condition => condition,
        };
        match condition {
            Condition::Works => {}
            Condition::Failed => {
                self.0 = Stage::Down;
                return Some(failed());
            }
            Condition::Blank => {
                self.0 = Stage::Down;
                return None;
            }
        }
        if self.0 == Stage::Down {
            self.0 = Stage::Aligns(at);
        }
        if let Stage::Aligns(since) = self.0
            && at
                .since(since)
                .is_some_and(|passed| passed < fitted.alignment)
        {
            return Some((Attitude::default(), Heading::default()));
        }
        self.0 = Stage::Measures;
        Some((
            attitude(record, fitted, ranges),
            heading(record, fitted, ranges),
        ))
    }
}

/// A bus of which no voltage is told gives no power that is known of.
fn has_power(record: &Record, fitted: &AttitudeUnit) -> bool {
    let is_alive = |bus: &u32| {
        let volts = record.of(names::BUS_VOLTS, *bus);
        volts.is_some_and(|volts| volts >= fitted.least.value())
    };
    fitted.buses.is_none_or(|buses| buses.iter().any(is_alive))
}

fn failed() -> (Attitude, Heading) {
    const TOLD: Failure = Failure::Told;
    let attitude = Attitude {
        pitch: Reading::failed(TOLD),
        bank: Reading::failed(TOLD),
        side_force: Reading::failed(TOLD),
        load_factor: Reading::failed(TOLD),
        turn: Reading::failed(TOLD),
    };
    let heading = Heading {
        magnetic: Reading::failed(TOLD),
        ..Heading::default()
    };
    (attitude, heading)
}

fn attitude(record: &Record, fitted: &AttitudeUnit, ranges: &Ranges) -> Attitude {
    // The simulator counts nose down and left wing down.
    let turned = |name| record.value(name).map(|degrees| -degrees);
    let (pitch, bank) = (turned(names::PITCH), turned(names::BANK));
    let measured = |degrees: Option<f64>, range| {
        let degrees = degrees.map(|degrees| fitted.resolution.nearest(degrees));
        reading(Condition::Works, degrees, range)
    };
    let side_force = record.value(names::TO_THE_RIGHT).zip(pitch).zip(bank);
    let side_force = side_force.map(|((faster, pitch), bank)| {
        // An accelerometer is held up against gravity besides, of which this is felt along the wings.
        let gravity = bank.to_radians().sin() * pitch.to_radians().cos();
        faster / GRAVITY_FT_S2 - gravity
    });
    let load_factor = record.value(names::TO_THE_ROOF).zip(pitch).zip(bank);
    let load_factor = load_factor.map(|((faster, pitch), bank)| {
        let gravity = bank.to_radians().cos() * pitch.to_radians().cos();
        faster / GRAVITY_FT_S2 + gravity
    });
    let turn = record.value(names::TURN);
    Attitude {
        pitch: measured(pitch, ranges.pitch),
        bank: measured(bank, ranges.bank),
        side_force: reading(Condition::Works, side_force, ranges.side_force),
        load_factor: reading(Condition::Works, load_factor, ranges.load_factor),
        turn: reading(Condition::Works, turn, ranges.turn),
    }
}

fn heading(record: &Record, fitted: &AttitudeUnit, ranges: &Ranges) -> Heading {
    let condition = record.condition(names::HEADING_FAILS);
    let degrees = record.value(names::HEADING);
    // The last step before north may be north.
    let degrees = degrees.map(|degrees| wrap_360(fitted.resolution.nearest(degrees)));
    Heading {
        magnetic: reading(condition, degrees, ranges.bearing),
        magnetometer: match condition {
            Condition::Works => State::Valid,
            Condition::Failed => State::Failed(Failure::Told),
            Condition::Blank => State::NoData,
        },
    }
}
