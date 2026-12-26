// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The datarefs that are read. Their names, units and signs are those of X-Plane's
//! `DataRefs.txt`; where that says nothing, or the wrong thing, they were measured on
//! X-Plane 12.4.4 in a light single.

/// How long this flight has lasted, seconds. It stands still in a pause and begins anew with
/// every flight.
pub(crate) const CLOCK: &str = "sim/time/total_flight_time_sec";
pub(crate) const PAUSED: &str = "sim/time/paused";
pub(crate) const REPLAY: &str = "sim/time/is_in_replay";

pub(crate) const PITCH: &str = "sim/cockpit2/gauges/indicators/pitch_AHARS_deg_pilot";
pub(crate) const ROLL: &str = "sim/cockpit2/gauges/indicators/roll_AHARS_deg_pilot";
pub(crate) const HEADING: &str = "sim/cockpit2/gauges/indicators/heading_AHARS_deg_mag_pilot";
/// What the gyros feel, degrees per second: nose up, and nose right.
pub(crate) const PITCH_RATE: &str = "sim/flightmodel/position/Q";
pub(crate) const YAW_RATE: &str = "sim/flightmodel/position/R";
/// Positive while the seat pushes to the right, which displaces the ball to the left.
pub(crate) const SIDE_G: &str = "sim/flightmodel/forces/g_side";

pub(crate) const AIRSPEED: &str = "sim/cockpit2/gauges/indicators/airspeed_kts_pilot";
/// The standby altimeter and its own setting. The pilot's follows a new setting with a lag, so
/// that the pressure altitude reckoned back from it would jump whenever the crew sets it.
pub(crate) const ALTITUDE: &str = "sim/cockpit2/gauges/indicators/altitude_ft_stby";
pub(crate) const ALTITUDE_SETTING: &str =
    "sim/cockpit2/gauges/actuators/barometer_setting_in_hg_stby";

pub(crate) const GROUND_SPEED: &str = "sim/flightmodel/position/groundspeed";
pub(crate) const TRACK: &str = "sim/flightmodel/position/hpath";

pub(crate) const ON_GROUND: &str = "sim/flightmodel/failures/onground_any";
/// Either bus feeds the screen in X-Plane's cockpit. In an aircraft with one, the other has 0.
pub(crate) const BUSES: [&str; 2] = [
    "sim/cockpit2/electrical/bus_volts[0]",
    "sim/cockpit2/electrical/bus_volts[1]",
];
const SINGLE: [&str; 17] = [
    CLOCK,
    PAUSED,
    REPLAY,
    PITCH,
    ROLL,
    HEADING,
    PITCH_RATE,
    YAW_RATE,
    SIDE_G,
    AIRSPEED,
    ALTITUDE,
    ALTITUDE_SETTING,
    GROUND_SPEED,
    TRACK,
    ON_GROUND,
    BUSES[0],
    BUSES[1],
];

/// All that are read, in the order of their numbers.
pub(crate) fn all() -> Vec<String> {
    SINGLE.iter().map(ToString::to_string).collect()
}
