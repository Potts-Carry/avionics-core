// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The way to Microsoft Flight Simulator, on the same computer.
//!
//! The simulator is spoken to in the bytes of SimConnect, its own protocol, without its library: an
//! [`Order`] is what goes to it, a [`Message`] what comes. A [`List`] names the simulation variables
//! that are wanted and finds their [`Values`] in what comes. A [`Connection`] calls the simulator
//! until it is there, and again when it has gone.
//!
//! Nothing here says what a variable means, and nothing of the simulator's is in this crate.

mod connection;
mod error;
mod line;
mod list;
#[cfg(test)]
mod tests;
mod wire;

pub use connection::{Connection, Heard};
pub use error::WireError;
pub use line::{Broken, Line, PATIENCE, call_blocking};
pub use list::{List, Values};
pub use wire::{Data, HIGHEST, Inbox, Kind, Message, Order, Period};
