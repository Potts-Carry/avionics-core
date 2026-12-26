// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How far magnetic north lies from true north.
//!
//! No unit measures it. It is worked out where a receiver finds the aircraft, by the model of the
//! field and at the date by which the simulator turns the headings of its aircraft. With another
//! model or date the track and the heading would differ in still air.

use avionics_base::readings::{Message, Part, Reading, Unit, UnitKind, Variation};
use sim_avionics_bay::SatelliteFix;
use world_core::DecimalYear;
use world_geomag::wmm2025;

use crate::instant;
use crate::ranges::within;

/// The date for which the simulator asks the model, whatever the date of the flight.
const DATE: DecimalYear = DecimalYear(2026.0);
/// Where the simulator goes by magnetic north: between these latitudes, degrees, and where the
/// field along the ground has at least this strength, nanotesla.
const LATITUDES_DEG: [f64; 2] = [-60.0, 82.0];
const LEAST_NT: f64 = 6_000.0;

/// What the model says where receiver `number` has `fix`.
pub(crate) fn variation(number: u8, fix: &SatelliteFix) -> Message<Variation> {
    let kind = UnitKind::SatelliteReceiver;
    let east = east_deg(fix).map_or(Reading::no_data(), |east| within(east, -180.0, 180.0));
    let body = Variation { east };
    Message::worked_out(
        Part::FieldModel,
        Unit { kind, number },
        instant(fix.at),
        [],
        body,
    )
}

/// How far magnetic north lies to the east of true north at `fix`, degrees. None around the
/// poles, where the simulator tells the heading from true north.
fn east_deg(fix: &SatelliteFix) -> Option<f64> {
    let place = fix.position.to_world_position();
    let [south, north] = LATITUDES_DEG;
    if !(south..=north).contains(&place.latitude_deg) {
        return None;
    }
    let field = wmm2025(place, DATE).ok()?;
    (field.horizontal_nt >= LEAST_NT).then(|| field.declination_rad().to_degrees())
}
