// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the deck says of the aircraft it is in.

use avionics_base::readings::{
    Amperes, Bearing, Degrees, DegreesPerSecond, Feet, FeetPerMinute, Gravities, Kilohertz, Knots,
    Range, Volts,
};

/// What each unit can measure. These are figures of the units that the deck has, not of X-Plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ranges {
    /// Pitch.
    pub pitch: Range<Degrees>,
    /// Bank.
    pub bank: Range<Degrees>,
    /// Side force.
    pub side_force: Range<Gravities>,
    /// Rate of turn.
    pub turn: Range<DegreesPerSecond>,
    /// The magnetic heading, and the true track.
    pub bearing: Range<Bearing>,
    /// Airspeed.
    pub airspeed: Range<Knots>,
    /// Pressure altitude.
    pub pressure_altitude: Range<Feet>,
    /// Vertical speed.
    pub vertical_speed: Range<FeetPerMinute>,
    /// Speed over the ground.
    pub ground_speed: Range<Knots>,
    /// Magnetic variation.
    pub variation: Range<Degrees>,
    /// What a radio to talk with can be tuned to.
    pub com: Range<Kilohertz>,
    /// What a radio to navigate by can be tuned to.
    pub nav: Range<Kilohertz>,
    /// The voltage of a bus.
    pub volts: Range<Volts>,
    /// The current drawn from a bus.
    pub load: Range<Amperes>,
}

/// What is fitted and what it can measure. X-Plane sends zero for what an aircraft does not
/// have, so the deck has to say it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Installation {
    /// What each unit can measure.
    pub ranges: Ranges,
    /// Radios to talk with, two at most.
    pub coms: usize,
    /// Radios to navigate by, two at most.
    pub navs: usize,
    /// Buses of the electric system, six at most.
    pub buses: usize,
    /// Slower than this over the ground the satellite receiver tells no track.
    pub least_speed_for_track: Knots,
}
