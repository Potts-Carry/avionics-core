// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why what came cannot be used.

use core::fmt;

use crate::Versions;

/// Why a link ends: what came is none of these messages, or one that this end cannot do without.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The other end does not greet as one of us.
    Foreign,
    /// There is no version that both ends speak.
    NoVersion {
        /// Those of this end.
        own: Versions,
        /// Those of the other.
        other: Versions,
    },
    /// A message is longer than one of its kind can be.
    TooLong {
        /// Its kind.
        kind: u8,
        /// The bytes of its body.
        length: u32,
    },
    /// A message of a kind that is not known here, and that matters.
    Unknown {
        /// Its kind.
        kind: u8,
    },
    /// A message or a greeting has something in it that cannot be.
    Wrong(&'static str),
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Foreign => f.write_str("the other end does not greet as one of us"),
            Self::NoVersion { own, other } => {
                write!(f, "this end speaks versions {own}, the other {other}")
            }
            Self::TooLong { kind, length } => {
                write!(f, "a message of kind {kind} cannot have {length} bytes")
            }
            Self::Unknown { kind } => {
                write!(f, "a message of kind {kind} matters and is not known here")
            }
            Self::Wrong(what) => f.write_str(what),
        }
    }
}

impl core::error::Error for Fault {}
