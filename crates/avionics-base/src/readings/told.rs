// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The bodies of messages.

use super::{
    Bearing, Celsius, Degrees, DegreesPerSecond, Feet, FeetPerMinute, Gravities, Kind, Knots, Mach,
    Reading, State, Told,
};

/// How the aircraft lies and turns.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Attitude {
    /// Pitch, nose up.
    pub pitch: Reading<Degrees>,
    /// Bank, right wing down.
    pub bank: Reading<Degrees>,
    /// Side force, to the right.
    pub side_force: Reading<Gravities>,
    /// Load factor: what the accelerometers feel along the upward axis of the aircraft itself,
    /// not along the vertical. It is one in level steady flight, and above zero while the crew is
    /// pushed into the seats. A unit without accelerometers has no data here, never one.
    pub load_factor: Reading<Gravities>,
    /// Rate of turn, to the right.
    pub turn: Reading<DegreesPerSecond>,
}

/// Where the nose points.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Heading {
    /// The magnetic heading.
    pub magnetic: Reading<Bearing>,
    /// How the magnetometer is that it rests on. A heading may be carried on without it.
    pub magnetometer: State,
}

/// Where the aircraft goes over the ground.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Track {
    /// The true track.
    pub true_track: Reading<Bearing>,
    /// The speed along it.
    pub ground_speed: Reading<Knots>,
}

/// What the air says.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AirData {
    /// Airspeed, as it is shown to the crew.
    pub airspeed: Reading<Knots>,
    /// Mach number.
    pub mach: Reading<Mach>,
    /// Altitude in the standard atmosphere.
    pub pressure_altitude: Reading<Feet>,
    /// Vertical speed, up.
    pub vertical_speed: Reading<FeetPerMinute>,
    /// Temperature of the air outside.
    pub outside_temperature: Reading<Celsius>,
}

impl Told for Attitude {
    const KIND: Kind = Kind::Attitude;

    fn outdated(self, state: State) -> Self {
        Self {
            pitch: self.pitch.outdated(state),
            bank: self.bank.outdated(state),
            side_force: self.side_force.outdated(state),
            load_factor: self.load_factor.outdated(state),
            turn: self.turn.outdated(state),
        }
    }
}

impl Told for Heading {
    const KIND: Kind = Kind::Heading;

    fn outdated(self, state: State) -> Self {
        Self {
            magnetic: self.magnetic.outdated(state),
            magnetometer: self.magnetometer.outdated(state),
        }
    }
}

impl Told for Track {
    const KIND: Kind = Kind::Position;

    fn outdated(self, state: State) -> Self {
        Self {
            true_track: self.true_track.outdated(state),
            ground_speed: self.ground_speed.outdated(state),
        }
    }
}

impl Told for AirData {
    const KIND: Kind = Kind::AirData;

    fn outdated(self, state: State) -> Self {
        Self {
            airspeed: self.airspeed.outdated(state),
            mach: self.mach.outdated(state),
            pressure_altitude: self.pressure_altitude.outdated(state),
            vertical_speed: self.vertical_speed.outdated(state),
            outside_temperature: self.outside_temperature.outdated(state),
        }
    }
}
