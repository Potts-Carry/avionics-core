// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The timer of the crew, and what is counted over a flight.

mod crew;
mod flight;
#[cfg(test)]
mod tests;

pub use crew::{Counts, CrewTimer, Shown, TimerCommand};
pub use flight::{Airborne, FlightTime};
