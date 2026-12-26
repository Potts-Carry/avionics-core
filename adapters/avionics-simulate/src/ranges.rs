// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the units can measure.

use avionics_base::readings::{
    Celsius, DegreesPerSecond, Failure, Feet, FeetPerMinute, Gravities, Knots, Mach, Quantity,
    Range, Reading,
};

/// What the units of an aircraft can measure. It is for the deck to say, and no limit of the
/// aircraft. What an angle can be, or a place on the Earth, needs no saying.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ranges {
    /// Side force.
    pub side_force: Range<Gravities>,
    /// Load factor.
    pub load_factor: Range<Gravities>,
    /// Rate of turn.
    pub turn: Range<DegreesPerSecond>,
    /// Indicated airspeed.
    pub airspeed: Range<Knots>,
    /// Mach number.
    pub mach: Range<Mach>,
    /// Altitude in the standard atmosphere.
    pub pressure_altitude: Range<Feet>,
    /// Vertical speed, by the air and by satellite.
    pub vertical_speed: Range<FeetPerMinute>,
    /// Temperature of the air outside.
    pub outside_temperature: Range<Celsius>,
    /// Height above the sea by satellite.
    pub height_above_sea: Range<Feet>,
    /// Speed over the ground.
    pub ground_speed: Range<Knots>,
}

/// What a law made of a measurement. Where it has no result the measurement cannot be true.
pub(crate) fn made<Q: Quantity>(value: Option<Q>, range: Range<Q>) -> Reading<Q> {
    value.map_or(Reading::failed(Failure::OutOfRange), |value| {
        Reading::measured(value.value(), range)
    })
}

/// A `value` whose nature sets its ends, `least` and `greatest`.
pub(crate) fn within<Q: Quantity>(value: f64, least: f64, greatest: f64) -> Reading<Q> {
    made(
        Some(Q::of(value)),
        match Range::new(least, greatest) {
            Some(range) => range,
            None => return Reading::failed(Failure::OutOfRange),
        },
    )
}

/// The direction of what goes `north` and `east`.
pub(crate) fn bearing_deg(north: f64, east: f64) -> f64 {
    let turned = east.atan2(north).to_degrees().rem_euclid(360.0);
    // A little less than nothing is rounded up to the whole circle.
    if turned >= 360.0 { 0.0 } else { turned }
}
