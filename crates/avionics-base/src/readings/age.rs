// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How old a message may be.

use core::time::Duration;

use super::{Failure, State};
use crate::time::{STEP, Time};

/// What a message is about, as far as its age goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Pitch, bank and what the same unit says.
    Attitude,
    /// The magnetic heading.
    Heading,
    /// Speeds, altitude and temperature from the air.
    AirData,
    /// What a satellite receiver says.
    Position,
    /// The servos of the autopilot, the buttons on the yoke, the wheels and the flaps.
    Controls,
    /// What is known of a display.
    Display,
    /// What the receivers hear of the stations on the ground.
    Signal,
    /// What a radio is tuned to, how a transponder is set, what a bus gives, and the
    /// engines, tanks and batteries.
    Equipment,
}

/// From which age on a message is not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    /// The time in which its unit gives a new one.
    pub new_after: Duration,
    /// A message older than this has no data.
    pub no_data_after: Duration,
    /// The unit of a message older than this has failed.
    pub failed_after: Duration,
}

impl Kind {
    /// Every kind.
    pub const ALL: [Self; 8] = [
        Self::Attitude,
        Self::Heading,
        Self::AirData,
        Self::Position,
        Self::Controls,
        Self::Display,
        Self::Signal,
        Self::Equipment,
    ];

    /// How old a message of this kind may be. Basis: assumed; no unit is known to print it.
    #[must_use]
    pub const fn limits(self) -> Limits {
        let [new_after, no_data_after, failed_after] = match self {
            Self::Attitude | Self::Heading => [20, 250, 500],
            Self::AirData | Self::Controls | Self::Display | Self::Signal => [20, 500, 1_000],
            Self::Position | Self::Equipment => [1_000, 2_000, 4_000],
        };
        Limits {
            new_after: Duration::from_millis(new_after),
            no_data_after: Duration::from_millis(no_data_after),
            failed_after: Duration::from_millis(failed_after),
        }
    }
}

impl Limits {
    /// What the age makes at `now` of a message of `at`: valid, no data or failed. Up to a
    /// step ahead of `now` it is new; further ahead the clock of its unit has failed.
    #[must_use]
    pub fn state(self, at: Time, now: Time) -> State {
        let Some(age) = now.since(at) else {
            let near = at.since(now).is_some_and(|ahead| ahead <= STEP);
            return if near {
                State::Valid
            } else {
                State::Failed(Failure::Ahead)
            };
        };
        if age > self.failed_after {
            State::Failed(Failure::Silent)
        } else if age > self.no_data_after {
            State::NoData
        } else {
            State::Valid
        }
    }
}
