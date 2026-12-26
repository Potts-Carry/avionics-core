// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the satellite receivers say.

use avionics_base::readings::{Message, Position, Reading, Track, UnitKind, Utc};
use sim_avionics_bay::SatelliteFix;
use sim_geo::egm96_undulation_m;

use crate::ranges::{bearing_deg, within};
use crate::{Ranges, instant};

const M_PER_FOOT: f64 = 0.304_8;
const M_S_PER_KNOT: f64 = 1_852.0 / 3_600.0;
/// Slower than this, metres a second, the errors of the receiver make the track. Basis:
/// assumed.
const TRACK_FROM_M_S: f64 = 1.0;
/// A receiver that is farther off than this many feet has no fix. Basis: assumed.
const FARTHEST_OFF_FT: f64 = 1e6;

/// What receiver `number` says with `fix`. By itself it finds the height over the ellipsoid, and it
/// has a table of where the sea stands over that. The simulator tells the same of its antennas,
/// but by the heights of its scenery, and that is nothing where these are over the ellipsoid.
pub(crate) fn fix(
    number: u8,
    fix: &SatelliteFix,
    ranges: &Ranges,
) -> (Message<Position>, Message<Track>) {
    let at = instant(fix.at);
    let [north, east, down] = fix.velocity_ned_m_s.to_array();
    let geoid_m = egm96_undulation_m(fix.position.lat_rad, fix.position.lon_rad);
    let height_ft = (fix.position.height_m - geoid_m) / M_PER_FOOT;
    let climb_fpm = -down / M_PER_FOOT * 60.0;
    // With the last height held there is no height, nor how it changes.
    let (height_above_sea, vertical_speed) = if fix.height_held {
        (Reading::no_data(), Reading::no_data())
    } else {
        (
            Reading::measured(height_ft, ranges.height_above_sea),
            Reading::measured(climb_fpm, ranges.vertical_speed),
        )
    };
    let position = Position {
        latitude: within(fix.position.lat_rad.to_degrees(), -90.0, 90.0),
        longitude: within(fix.position.lon_rad.to_degrees(), -180.0, 180.0),
        height_above_sea,
        vertical_speed,
        accuracy: within(fix.accuracy.horizontal_m / M_PER_FOOT, 0.0, FARTHEST_OFF_FT),
        is_corrected: Reading::told(fix.corrected),
        is_vouched_for: Reading::told(fix.protection.is_some()),
    };
    let speed_m_s = north.hypot(east);
    let track = Track {
        true_track: if speed_m_s < TRACK_FROM_M_S {
            Reading::no_data()
        } else {
            within(bearing_deg(north, east), 0.0, 360.0)
        },
        ground_speed: Reading::measured(speed_m_s / M_S_PER_KNOT, ranges.ground_speed),
    };
    let kind = UnitKind::SatelliteReceiver;
    (
        Message::measured(at, kind, number, position),
        Message::measured(at, kind, number, track),
    )
}

/// The time that receiver `number` gives with `fix`.
pub(crate) fn utc(number: u8, fix: &SatelliteFix) -> Message<Utc> {
    let utc = Utc::of(fix.utc.unix_seconds());
    Message::measured(instant(fix.at), UnitKind::SatelliteReceiver, number, utc)
}
