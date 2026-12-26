// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How what the sensors feel becomes what a crew reads: the laws that are the same in every
//! aircraft. Where a law does not hold there is no value, never one that is nearly right.
//!
//! They take what a sensor gives in the units it gives it in, pascals and metres a second
//! squared, and know no age and no failure: that is for the unit that uses them.

mod air;
mod climb;
mod lie;
#[cfg(test)]
mod tests;
mod wind;

pub(crate) use air::HPA_PER_INHG;
pub use air::{
    above_standard, airspeed, altitude, impact_pressure, mach, pressure_altitude, static_pressure,
    true_airspeed,
};
pub use climb::Climb;
pub use lie::{Lie, load_factor, side_force};
pub use wind::{wind, wind_parts};

/// Standard gravity, metres a second squared.
const GRAVITY_M_S2: f64 = 9.806_65;
