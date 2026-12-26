// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How far magnetic north lies from true north.
//!
//! No unit measures it. It is worked out where a receiver finds the aircraft, by the model of the
//! field and at the date by which the simulator turns the headings of its aircraft: see
//! [`avionics_variation`]. With another model or date the track and the heading would differ in
//! still air.

use avionics_base::earth::LatLon;
use avionics_base::readings::{Message, Part, Reading, Unit, UnitKind, Variation};
use sim_avionics_bay::SatelliteFix;
use sim_geo::Geodetic;

use crate::instant;
use crate::ranges::within;

/// What the model says where receiver `number` has `fix`.
pub(crate) fn variation(number: u8, fix: &SatelliteFix) -> Message<Variation> {
    let kind = UnitKind::SatelliteReceiver;
    let east =
        east_deg(&fix.position).map_or(Reading::no_data(), |east| within(east, -180.0, 180.0));
    let body = Variation { east };
    Message::worked_out(
        Part::FieldModel,
        Unit { kind, number },
        instant(fix.at),
        [],
        body,
    )
}

/// How far magnetic north lies to the east of true north at `position`, degrees. None around the
/// poles, where the simulator tells the heading from true north.
pub(crate) fn east_deg(position: &Geodetic) -> Option<f64> {
    let place = position.to_world_position();
    let at = LatLon {
        lat_deg: place.latitude_deg,
        lon_deg: place.longitude_deg,
    };
    avionics_variation::east_deg(at, place.ellipsoidal_height_m)
}
