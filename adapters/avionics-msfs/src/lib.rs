// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the units of an aircraft say that Microsoft Flight Simulator flies, and the way to it.
//!
//! # The readings
//!
//! A [`Simulator`] is the way to it, and its module says all that one has to do. It is asked for the
//! simulator's variables by their names and tells all of them once a frame. [`Record`] takes such a
//! frame, and [`Sensors`] make [`Readings`](avionics_base::readings::Readings) of it, by what the
//! deck says of its [`Installation`].
//!
//! ```
//! # use avionics_base::{readings::Readings, time::Time};
//! # use avionics_msfs::{Installation, Record, Sensors, simulator::Frame};
//! # fn step(_: Time, _: Readings<'_>) {}
//! # fn hear(fitted: Installation, sensors: &mut Sensors, frame: &Frame, at: Time) {
//! let sensed = sensors.sense(&Record::read(frame, &fitted), at);
//! step(at, sensed.readings());
//! # }
//! ```
//!
//! **No display shows how the aircraft really lies.** The simulator has no attitude and no magnetic
//! heading that is known to be what an instrument shows. So this crate is the unit that measures
//! them, with a range, a resolution, power, a fault and a time to align. What the simulator told
//! cannot be taken out of a [`Frame`](simulator::Frame) or a [`Record`], and neither prints it.
//! The unit has no lag, no drift and no error in a turn: that is assumed.
//!
//! With the feature `stand-in` there is a stand-in for the way and the simulator behind it, for the
//! tests of a program.
//!
//! # The connection
//!
//! The simulator runs on the same computer and on no other. It is spoken to in the bytes of
//! SimConnect, its own protocol, without its library: an [`Order`] is what goes to it, a [`Message`]
//! what comes. A [`List`] names the simulation variables that are wanted and finds their [`Values`] in
//! what comes. A [`Connection`] calls the simulator until it is there, and again when it has gone.
//! [`Frames`] tell a simulator that only stands still from one that is silent.
//!
//! The connection knows nothing of what a variable means. [`SimConnect`] is the [`Simulator`] that goes
//! over it. Nothing of the simulator's is in this crate.

mod connection;
mod error;
mod installation;
mod line;
mod list;
mod names;
mod record;
mod sensing;
mod simconnect;
pub mod simulator;
#[cfg(any(test, feature = "stand-in"))]
mod stand_in;
mod standstill;
#[cfg(test)]
mod tests;
mod wire;

pub use connection::{Connection, Heard};
pub use error::WireError;
pub use installation::{AttitudeUnit, EngineSensors, Installation, Powerplant, Ranges, Resolution};
pub use line::{Broken, Line, call_blocking};
pub use list::{List, Values};
pub use record::Record;
pub use sensing::{Sensed, Sensors};
pub use simconnect::SimConnect;
pub use simulator::Simulator;
#[cfg(any(test, feature = "stand-in"))]
pub use stand_in::{StandIn, Way};
pub use standstill::{FLIES_ON, Frames, LATE, STANDS_STILL};
pub use wire::{Data, HIGHEST, Inbox, Kind, Message, Order, Period};
