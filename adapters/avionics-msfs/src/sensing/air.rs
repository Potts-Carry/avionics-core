// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the air data unit has that the simulator tells of the air and not of an instrument.
//!
//! **The temperature** is that of the still air, for which [`AirData`](avionics_base::readings::AirData)
//! has it. A real unit measures a warmer one at a probe and takes off what the flight adds. The simulator
//! has both: this is its `AMBIENT TEMPERATURE`, with nothing to take off. Its pages do not say in words
//! that this one is of the still air. That follows from the other, which they call the total one, and
//! was not seen yet beside the real simulator. The thermometer has no lag and no error, and no fault, as
//! the simulator has none for it.

use avionics_base::laws::{self, impact_pressure, static_pressure};
use avionics_base::readings::{Celsius, Failure, Feet, Knots, Mach, Quantity, Range, Reading};

use super::{measured, reading};
use crate::names;
use crate::record::{Condition, Record};

/// The Mach number out of the airspeed and the pressure altitude, as an air data unit has it from the
/// same two pressures. So it ends with either of them. The simulator's own number is not read: it is
/// the check of this one in a flight.
pub(super) fn mach(record: &Record, range: Range<Mach>) -> Reading<Mach> {
    let conditions =
        [names::AIRSPEED_FAILS, names::ALTITUDE_FAILS].map(|name| record.condition(name));
    if conditions.contains(&Condition::Failed) {
        return reading(Condition::Failed, None, range);
    }
    let told = record
        .value(names::AIRSPEED)
        .zip(record.value(names::PRESSURE_ALTITUDE));
    let Some((knots, feet)) = told.filter(|_| conditions == [Condition::Works; 2]) else {
        return Reading::no_data();
    };
    if !knots.is_finite() || !feet.is_finite() {
        return Reading::failed(Failure::NotFinite);
    }
    // Wind from behind is no airspeed.
    let mach = impact_pressure(Knots(knots.max(0.0)))
        .zip(static_pressure(Feet(feet)))
        .and_then(|(impact_pa, static_pa)| laws::mach(impact_pa, static_pa));
    // No law holds beyond the speed of sound, nor so high that hardly any air is left.
    mach.map_or(Reading::failed(Failure::OutOfRange), |mach| {
        Reading::measured(mach.value(), range)
    })
}

/// The temperature of the still air, if a thermometer is fitted.
pub(super) fn outside_temperature(
    record: &Record,
    range: Option<Range<Celsius>>,
) -> Reading<Celsius> {
    range.map_or_else(Reading::no_data, |range| {
        measured(record.value(names::OUTSIDE_TEMPERATURE), range)
    })
}
