// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The code that a deck shows.

use std::fmt;

use crate::NoRandom;

/// How many codes there are.
const CODES: u64 = 1_000_000;

/// Six figures, which the crew reads on the deck's computer and gives to a device.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Code(u64);

impl Code {
    /// A new one.
    ///
    /// # Errors
    ///
    /// When the system has no random bytes. Then no device can be paired.
    pub fn new() -> Result<Self, NoRandom> {
        let mut random = [0_u8; 8];
        getrandom::fill(&mut random)?;
        Ok(Self::of(u64::from_le_bytes(random)))
    }

    /// The code that belongs to `random`.
    pub(crate) const fn of(random: u64) -> Self {
        Self(random % CODES)
    }

    /// The code as it is shown, always with six figures.
    #[must_use]
    pub fn figures(self) -> String {
        format!("{:06}", self.0)
    }

    /// Whether this is what somebody has typed. Spaces around it mean nothing.
    pub(crate) fn is(self, typed: &str) -> bool {
        self.figures() == typed.trim()
    }
}

/// It is not told, so that no log has it.
impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Code(..)")
    }
}
