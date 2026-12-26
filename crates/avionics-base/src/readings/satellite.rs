// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The satellites that a receiver listens for.

use super::{Bearing, DecibelHertz, Degrees, Fact, Kind, Reading, State, Told};

/// How far a receiver has got with a satellite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reception {
    /// It looks for the signal.
    Sought,
    /// It hears the satellite and still gathers what that sends of itself.
    Collecting,
    /// It has all it needs, and the place does not rest on the satellite.
    Ready,
    /// The place rests on it.
    Used,
    /// It contradicts the others, and the receiver leaves it out.
    Excluded,
}

impl Fact for Reception {}

/// A satellite that should be over the horizon. A receiver knows from its almanac where it
/// stands, whether it hears it or not. There is a message for each satellite, from the receiver
/// that tells of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Satellite {
    /// Its number, by which a receiver tells its signal from the others.
    pub satellite: u8,
    /// How high it stands over the horizon.
    pub elevation: Reading<Degrees>,
    /// Where it stands, from true north.
    pub azimuth: Reading<Bearing>,
    /// How strong it is: its carrier against the noise in a band of one hertz. There is no data
    /// while the receiver does not hear it.
    pub signal: Reading<DecibelHertz>,
    /// How far the receiver has got with it.
    pub reception: Reading<Reception>,
    /// Corrections for it are in use.
    pub is_corrected: Reading<bool>,
}

impl Satellite {
    /// The satellite of this number, of which nothing is known.
    #[must_use]
    pub const fn of(satellite: u8) -> Self {
        Self {
            satellite,
            elevation: Reading::no_data(),
            azimuth: Reading::no_data(),
            signal: Reading::no_data(),
            reception: Reading::no_data(),
            is_corrected: Reading::no_data(),
        }
    }
}

impl Told for Satellite {
    const KIND: Kind = Kind::Position;

    fn outdated(self, state: State) -> Self {
        Self {
            elevation: self.elevation.outdated(state),
            azimuth: self.azimuth.outdated(state),
            signal: self.signal.outdated(state),
            reception: self.reception.outdated(state),
            is_corrected: self.is_corrected.outdated(state),
            ..self
        }
    }
}
