// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What an air data unit has to reckon, since X-Plane does not tell it as it is needed.

use avionics_base::laws::{self, impact_pressure, static_pressure};
use avionics_base::readings::{Failure, Feet, Knots, Mach, Quantity, Range, Reading};

use super::reading;
use crate::datarefs;
use crate::record::Record;

/// The Mach number out of the airspeed, knots, and the pressure altitude, feet, as an air data unit
/// has it from the same two pressures. X-Plane's own number is not read: it costs a value of the
/// datagram, and it is the check of this one in a flight.
pub(super) fn mach(
    failed: bool,
    speed_and_altitude: Option<(f64, f64)>,
    range: Range<Mach>,
) -> Reading<Mach> {
    let Some((knots, feet)) = speed_and_altitude.filter(|_| !failed) else {
        return reading(failed, None, range);
    };
    if !knots.is_finite() || !feet.is_finite() {
        return Reading::failed(Failure::NotFinite);
    }
    let mach = impact_pressure(Knots(knots))
        .zip(static_pressure(Feet(feet)))
        .and_then(|(impact_pa, static_pa)| laws::mach(impact_pa, static_pa));
    // No law holds beyond the speed of sound, nor so high that hardly any air is left.
    mach.map_or(Reading::failed(Failure::OutOfRange), |mach| {
        Reading::measured(mach.value(), range)
    })
}

/// The standby altimeter shows more than the pressure altitude by as much as its setting is
/// high in the standard atmosphere. That is taken off again by X-Plane's own law, which was
/// measured. None when it has no setting.
pub(super) fn pressure_altitude_ft(record: &Record) -> Option<f64> {
    let share = record.value(datarefs::ALTITUDE_SETTING)? / 29.921_26;
    if share <= 0.0 {
        return None;
    }
    let shift = 145_366.45 * (1.0 - share.powf(0.190_284));
    Some(record.value(datarefs::ALTITUDE)? + shift)
}
