// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A glass panel on another device than the avionics it shows.
//!
//! The host, which steps the avionics, is a [`Host`]; the device beside it is a
//! [`Station`]. The host publishes the whole state of the avionics many times a second and
//! a station draws it with the same code as the host would, so that both always show the
//! same and nothing about a page crosses the network. A station that is slow gets the
//! newest state and never a queue of old ones, and is sent only what differs from the one it
//! had before. What its crew does comes back as actions,
//! and it can [fetch](Station::fetch) the files its pages look things up in.
//!
//! The state and the actions are any types [`serde`] can write. Which panel they are of,
//! and in what form, is the [`Protocol`] both ends must have in common. [`search`] finds
//! hosts of every panel and says which each has, so one device can show whichever runs.
//!
//! A station is let in only when its crew has given the [code](glass_pairing::Code) that the host
//! shows; after that it is known by a [token](glass_pairing::Token), as long as the host runs. The
//! rules are those of [`glass_pairing`]. What a host is called and which panel it has is told to
//! everybody who [looks](search).
//!
//! There is **no encryption**: whoever listens on the network sees the state, the code and the token.

mod change;
mod error;
mod files;
mod greeting;
mod host;
mod pass;
mod protocol;
mod search;
mod station;
#[cfg(test)]
mod tests;
mod wire;

pub use error::LinkError;
pub use files::{Fetched, FileHead};
pub use host::{DEFAULT_PORT, Heard, Host, Reach};
pub use pass::Pass;
pub use protocol::Protocol;
pub use search::{Found, search};
pub use station::Station;
