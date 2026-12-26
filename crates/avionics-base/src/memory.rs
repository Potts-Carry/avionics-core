// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Lists and names of a fixed greatest size, for avionics that allocate nothing.
//!
//! What does not fit is refused and never cut, so nothing is lost without a word. Every list
//! and every name in an interface has a type of its own that says what it holds, as [`Ident`] does.

mod list;
mod name;

pub use list::List;
pub use name::Name;

/// The identifier of a fix, an airport, a navaid or a waypoint of the pilot. A place without one
/// is called by its degrees and minutes, `3905N07532W`, which is the longest in use.
pub type Ident = Name<16>;

/// It does not fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Full;

impl core::fmt::Display for Full {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("there is no room left")
    }
}

impl core::error::Error for Full {}

/// Why a list was not edited in its middle. It is as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EditRefused {
    /// It has no such place: that lies beyond its end, or the range begins behind its own end.
    NoSuchPlace,
    /// It does not fit.
    Full,
}

impl From<Full> for EditRefused {
    fn from(_: Full) -> Self {
        Self::Full
    }
}

impl core::fmt::Display for EditRefused {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::NoSuchPlace => f.write_str("the list has no such place"),
            Self::Full => core::fmt::Display::fmt(&Full, f),
        }
    }
}

impl core::error::Error for EditRefused {}
