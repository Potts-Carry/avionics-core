// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why bytes from the simulator cannot be read, and why it is not told what a deck asks.

use crate::simulator::NotSent;

/// Why bytes from the simulator are no message of SimConnect.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WireError {
    /// No message has this length.
    #[error("a message cannot have {length} bytes")]
    Length {
        /// The length it gives itself.
        length: usize,
    },
    /// Something that belongs in it is missing.
    #[error("a message of the kind {kind} is cut off after {length} bytes")]
    CutOff {
        /// Its kind.
        kind: u32,
        /// Its length.
        length: usize,
    },
}

/// Why a radio is not tuned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TuneError {
    /// The simulator tells nothing now, or has no flight. Nothing was sent.
    #[error("the simulator does not fly")]
    NoFlight,
    /// The aircraft has no such radio. Nothing was sent.
    #[error("no such radio is fitted")]
    NoRadio,
    /// The radio cannot be tuned to it. Nothing was sent.
    #[error("the radio has no such frequency")]
    NoFrequency,
    /// The connection broke. Of two frequencies the first may have been sent.
    #[error("the simulator could not be told")]
    NotSent(#[from] NotSent),
}

/// Why the transponder is not told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SquawkError {
    /// The simulator tells nothing now, or has no flight. Nothing was sent.
    #[error("the simulator does not fly")]
    NoFlight,
    /// The aircraft has no such transponder. Nothing was sent.
    #[error("no such transponder is fitted")]
    NoTransponder,
    /// The simulator has no event that sets the mode. Nothing was sent.
    #[error("the simulator takes no mode")]
    NoMode,
    /// The connection broke. The code may have been sent, and the identification not.
    #[error("the simulator could not be told")]
    NotSent(#[from] NotSent),
}
