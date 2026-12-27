// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a paired device is known by.

use std::fmt;
use std::fmt::Write as _;

use crate::NoRandom;

/// Random bytes that a device was given when it was paired. Whoever has them is let in, so they belong
/// in no address of a page and in no log.
#[derive(Clone, PartialEq, Eq)]
pub struct Token([u8; 16]);

impl Token {
    pub(crate) fn new() -> Result<Self, NoRandom> {
        let mut random = [0_u8; 16];
        getrandom::fill(&mut random)?;
        Ok(Self(random))
    }

    /// The token that a device was given as `letters`, or none if they are of no token.
    #[must_use]
    pub fn of(letters: &str) -> Option<Self> {
        let mut bytes = [0_u8; 16];
        if letters.len() != 32 || !letters.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        for (index, byte) in bytes.iter_mut().enumerate() {
            let place = index.checked_mul(2)?;
            let two = letters.get(place..place.checked_add(2)?)?;
            *byte = u8::from_str_radix(two, 16).ok()?;
        }
        Some(Self(bytes))
    }

    /// The token for the device: 32 of the letters 0 to 9 and a to f.
    #[must_use]
    pub fn letters(&self) -> String {
        self.0.iter().fold(String::new(), |mut letters, byte| {
            // Writing into memory does not fail.
            write!(letters, "{byte:02x}").ok();
            letters
        })
    }

    /// Whether `given` is this token. It takes as long for one that is nearly right as for any other
    /// of its length.
    pub(crate) fn is(&self, given: &str) -> bool {
        let own = self.letters();
        let differs = own
            .bytes()
            .zip(given.bytes())
            .fold(0, |differs, (a, b)| differs | (a ^ b));
        own.len() == given.len() && differs == 0
    }
}

/// It is not told, so that no log has it.
impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(..)")
    }
}
