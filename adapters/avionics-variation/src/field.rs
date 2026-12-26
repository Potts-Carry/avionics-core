// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The rule itself: which model, which date, and where there is none.
use avionics_base::earth::LatLon;
use world_core::{DecimalYear, GeodeticPosition};
use world_geomag::wmm2025;

/// The date for which the model is asked, whatever the date of the flight: the simulator turns
/// the headings of its aircraft by it. A host beside another simulator has it too, until it is
/// known by which date that one goes. Basis of that: assumed.
const YEAR: f64 = 2026.0;

/// Between these latitudes, degrees, one goes by magnetic north, and where the field along the
/// ground has at least this strength, nanotesla. The simulator has the same three limits. In
/// 2026 the field is too weak everywhere at the northern one, so that this one decides nothing.
const LATITUDES_DEG: [f64; 2] = [-60.0, 82.0];
const LEAST_NT: f64 = 6_000.0;

/// How far magnetic north lies to the east of true north at the place `at`, so many metres above
/// the ellipsoid, degrees. None around the poles, where headings are told from true north, and
/// none for what is no place.
#[must_use]
pub fn east_deg(at: LatLon, height_m: f64) -> Option<f64> {
    let [south, north] = LATITUDES_DEG;
    if !(south..=north).contains(&at.lat_deg) {
        return None;
    }
    let place = GeodeticPosition::wgs84(at.lat_deg, at.lon_deg, height_m);
    let field = wmm2025(place, DecimalYear(YEAR)).ok()?;
    (field.horizontal_nt >= LEAST_NT).then(|| field.declination_rad().to_degrees())
}

#[cfg(test)]
mod tests;
