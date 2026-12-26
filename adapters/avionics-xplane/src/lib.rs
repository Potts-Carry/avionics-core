// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What X-Plane 12 tells of the aircraft that it flies.
//!
//! X-Plane is spoken to through the UDP interface it always has, with no plugin and no change
//! of its settings. It is [asked](requests) for its datarefs, and then sends all of them in one
//! datagram a frame: a [`Record`] is one datagram, so everything in it is of the same moment.
//!
//! What X-Plane does not have it sends as zero, without a word. A dataref that an aircraft
//! lacks can therefore not be told from one that reads nothing.

mod datarefs;
mod error;
mod link;
mod record;
#[cfg(test)]
mod stand_in;
mod standstill;
#[cfg(test)]
mod tests;
mod wire;

pub use error::{LinkError, RecordError};
pub use link::{Heard, Link, PATIENCE};
pub use record::{Record, requests, silences};
