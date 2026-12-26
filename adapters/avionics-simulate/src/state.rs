// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the state of the simulator's reading makes of it.

use avionics_base::readings::{Failure, Message, State, Told, UnitKind};
use avionics_base::time::Time;
use sim_core::{SourceValidity, StampedReading};

/// What a unit says at a step.
pub(crate) enum Says<'a, T> {
    /// It has measured this.
    Measured(&'a StampedReading<T>),
    /// It has no value, and every reading of it is in this state.
    Only(State),
    /// Nothing new. What it said last stays, with the instant it was measured at, and grows
    /// old.
    NothingNew,
}

/// What a unit says that gives `reading`.
///
/// The value of a unit that is degraded can be used, so it is as valid as any. That it is
/// degraded is not passed on: no message has a place for it.
///
/// A stale value is an old one whatever instant it comes with, so it is never taken for a new
/// measurement.
pub(crate) const fn says<T>(reading: &StampedReading<T>) -> Says<'_, T> {
    match reading.validity {
        SourceValidity::Valid | SourceValidity::Degraded => Says::Measured(reading),
        SourceValidity::Stale => Says::NothingNew,
        SourceValidity::Missing => Says::Only(State::NoData),
        SourceValidity::Failed => Says::Only(State::Failed(Failure::Told)),
    }
}

/// The value of a unit that has measured one.
pub(crate) const fn measured<T>(reading: &StampedReading<T>) -> Option<&StampedReading<T>> {
    match says(reading) {
        Says::Measured(reading) => Some(reading),
        Says::Only(_) | Says::NothingNew => None,
    }
}

/// The message of unit `number` that says at `now` nothing but that it is in `state`.
pub(crate) fn only<T: Told + Default>(
    now: Time,
    kind: UnitKind,
    number: u8,
    state: State,
) -> Message<T> {
    Message::measured(now, kind, number, T::default().outdated(state))
}
