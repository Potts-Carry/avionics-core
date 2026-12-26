// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why an end closes a link.

/// Why an end closes a link, for the log of the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// The program ends, or the flight does.
    Ends,
    /// The deck is taken by another run of a simulator, which still speaks.
    OtherRun,
    /// The same run has called again for this place, and the new link takes over.
    Replaced,
    /// The deck has nothing for this place.
    NoSuchPlace,
    /// What came could not be used.
    Fault,
    /// A reason that is not known here.
    Other(u8),
}

impl Reason {
    pub(crate) const fn number(self) -> u8 {
        match self {
            Self::Ends => 0,
            Self::OtherRun => 1,
            Self::Replaced => 2,
            Self::NoSuchPlace => 3,
            Self::Fault => 4,
            Self::Other(number) => number,
        }
    }

    pub(crate) const fn of(number: u8) -> Self {
        match number {
            0 => Self::Ends,
            1 => Self::OtherRun,
            2 => Self::Replaced,
            3 => Self::NoSuchPlace,
            4 => Self::Fault,
            other => Self::Other(other),
        }
    }
}
