// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the units of an aircraft say that Microsoft Flight Simulator flies, and the way to it.
//!
//! # The readings
//!
//! A [`Simulator`] is the way to it, and its module says all that one has to do. It is asked for the
//! simulator's variables by their names and tells all of them once a frame. [`Msfs`] makes a [`Turn`]
//! of what came: what the simulation does, and a [`Record`] of a moment that was flown. [`Sensors`]
//! make [`Readings`](avionics_base::readings::Readings) of it, by what the deck says of its
//! [`Installation`].
//!
//! **No display shows how the aircraft really lies.** The simulator has no attitude and no magnetic
//! heading that is known to be what an instrument shows. So this crate is the unit that measures
//! them, with a range, a resolution, power, a fault and a time to align. What the simulator told
//! cannot be taken out of a [`Frame`](simulator::Frame) or a [`Record`], and neither prints it.
//! The unit has no lag, no drift and no error in a turn: that is assumed.
//!
//! **The radios and the transponder are all that is written.** [`Msfs::tune`] and [`Msfs::squawk`]
//! send what a deck asks for once. Whether it was taken, the next records tell, and nothing else
//! says so. The simulator takes no mode of the transponder. **No deck shows the code that is read
//! yet**: in which unit the simulator tells it was not seen, and another could be a wrong code.
//!
//! The knobs in the simulator's cockpit send key events. [`Turn::keys`] has those that a deck names.
//!
//! With the feature `stand-in` there is a stand-in for the way and the simulator behind it, for the
//! tests of a program.
//!
//! # The connection
//!
//! [`SimConnect`] is the [`Simulator`] on the same computer and on no other. That is spoken to in the
//! bytes of its own protocol, without its library, and nothing of the simulator's is in this crate.
//! [`Frames`] tell a simulator that only stands still from one that is silent.
//!
//! With the feature `connection` a program has the connection itself: `Order` is what goes to the
//! simulator, `Message` what comes. A `List` names the variables that are wanted and finds their
//! `Values` in what comes. A `Connection` calls the simulator until it is there, and again when it has
//! gone. It knows nothing of what a variable means.
//!
//! **That shows how the aircraft really lies**, and so it is off unless it is asked for. A program
//! with displays leaves it out. When one program holds two decks and one of them wants it, cargo
//! switches it on for both. So the checks of each deck have to build that deck without it: only that
//! shows that its displays do without.

// What must not compile without the feature: every beginning of a way to the raw values.
#![cfg_attr(
    not(feature = "connection"),
    doc = "\n```compile_fail,E0432\nuse avionics_msfs::Connection;\n```"
)]
#![cfg_attr(
    not(feature = "connection"),
    doc = "\n```compile_fail,E0432\nuse avionics_msfs::call_blocking;\n```"
)]
#![cfg_attr(
    not(feature = "connection"),
    doc = "\n```compile_fail,E0432\nuse avionics_msfs::Inbox;\n```"
)]

mod connection;
mod error;
pub mod holder;
mod installation;
mod line;
mod list;
mod moments;
mod msfs;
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
mod transponder;
mod tuning;
mod wire;

#[cfg(any(test, feature = "connection"))]
pub use connection::{Connection, Heard};
pub use error::{SquawkError, TuneError, WireError};
pub use installation::{AttitudeUnit, EngineSensors, Installation, Powerplant, Ranges, Resolution};
pub use line::Broken;
#[cfg(any(test, feature = "connection"))]
pub use line::{Line, call_blocking};
#[cfg(any(test, feature = "connection"))]
pub use list::{List, Values};
pub use msfs::{Msfs, PATIENCE, Simulation, Turn};
pub use record::Record;
pub use sensing::{Sensed, Sensors};
pub use simconnect::SimConnect;
pub use simulator::Simulator;
#[cfg(any(test, feature = "stand-in"))]
pub use stand_in::{StandIn, Way};
pub use standstill::{FLIES_ON, Frames, LATE, STANDS_STILL};
#[cfg(any(test, feature = "connection"))]
pub use wire::{BELOW, Data, HIGHEST, Inbox, Kind, Message, Order, Period};
