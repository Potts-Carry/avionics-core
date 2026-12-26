// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The way between the displays of a deck and their screens in the cockpit of a simulator on the
//! same computer.
//!
//! What draws in the cockpit is loaded into the simulator, where a fault would take the simulator
//! down. So nothing of the avionics is there: the deck is a program of its own, whose [`Server`]
//! sends the pictures over a socket, and the plugin in the simulator has a [`Screen`] for each
//! display. What the crew does goes the other way. The bytes are those of [`cockpit_link`].
//!
//! - The simulator's frame never waits: the socket belongs to threads of the [`Screen`], and
//!   [`Screen::look`] only tries a lock.
//! - An old picture never passes for the present. The deck vouches for one only when its unit has
//!   been stepped since, or while the simulator is paused, and one that nobody has vouched for in
//!   [`STALE`] is not shown.
//! - Each display has a link of its own, so one that fails leaves the others as they are.
//! - A deck belongs to one run of one simulator. Another is refused as long as the first speaks.

mod canvas;
mod contained;
mod error;
mod handover;
mod lock;
mod message;
mod mouse;
mod screen;
mod server;
mod stamp;
mod tally;
#[cfg(test)]
mod tests;

pub use contained::contained;
pub use error::CockpitError;
pub use handover::{Glass, Image, STALE};
pub use mouse::Mouse;
pub use screen::{Came, Offered, Ready, Screen};
pub use server::{Cockpit, Heard, Sent, Server, Shows, Turn, YokeHeard, YokeState};
pub use stamp::Stamp;
pub use tally::Tally;

use lock::locked;
