// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the units of an aircraft tell the avionics: values that say whether they can be
//! trusted, and messages that say when they were measured and by what.

mod age;
mod altimeter;
mod message;
mod quantity;
mod reading;
#[cfg(test)]
mod tests;
mod told;

pub use age::{Kind, Limits};
pub use altimeter::AltimeterSetting;
pub use message::{Message, Part, Source, Told, Unit, UnitKind};
pub use quantity::{
    Bearing, Celsius, Degrees, DegreesPerSecond, Feet, FeetPerMinute, Gravities, Knots, Mach,
    Quantity,
};
pub use reading::{Failure, Range, Reading, State};
pub use told::{AirData, Attitude, Heading, Track};
