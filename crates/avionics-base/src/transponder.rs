// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The code and the mode of a transponder, and what a deck asks of it.

use crate::readings::{Fact, Unit};

/// Bits of a digit from 0 to 7.
const BITS: u32 = 3;
/// The greatest digit.
const LAST_DIGIT: u8 = 7;

/// What a transponder answers with: four digits, each from 0 to 7.
///
/// ```
/// use avionics_base::transponder::Code;
///
/// let code = Code::from_digits([4, 5, 2, 1]);
/// assert_eq!(code, Code::new(0o4521));
/// assert_eq!(code.map(Code::get), Some(0o4521));
/// assert_eq!(Code::from_digits([4, 5, 8, 1]), None, "there is no digit 8");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Code(u16);

impl Code {
    /// The code for flight under visual rules in the United States, 1200. Other countries have
    /// others; a deck decides whether this one is meant.
    pub const VISUAL: Self = Self(0o1200);
    /// The number of the last code.
    const LAST: u16 = 0o7777;

    /// The code `number`, of which each digit is three bits, the first one highest. None when it
    /// has more than four digits.
    #[must_use]
    pub const fn new(number: u16) -> Option<Self> {
        if number <= Self::LAST {
            Some(Self(number))
        } else {
            None
        }
    }

    /// The code of these digits, the first one first. None when one is above 7.
    #[must_use]
    pub fn from_digits(digits: [u8; 4]) -> Option<Self> {
        let is_code = digits.iter().all(|digit| *digit <= LAST_DIGIT);
        let next = |number: u16, digit| (number << BITS) | u16::from(digit);
        is_code.then(|| Self(digits.into_iter().fold(0, next)))
    }

    /// The number of which each digit is three bits.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// Its digits, the first one first.
    #[must_use]
    pub fn digits(self) -> [u8; 4] {
        // Three bits, which fit.
        [9, 6, 3, 0].map(|below| ((self.0 >> below) & u16::from(LAST_DIGIT)) as u8)
    }
}

impl Fact for Code {}

/// The mode that the crew has chosen. What the transponder does in it is [`Working`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Powered and silent.
    Standby,
    /// It answers without the altitude.
    On,
    /// It answers with the altitude.
    Altitude,
}

impl Fact for Mode {}

/// What a transponder does now. It works this out by itself from the mode and from whether the
/// aircraft is on the ground, which is no mode that a crew chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Working {
    /// It is silent.
    Standby,
    /// It answers without the altitude.
    On,
    /// The altitude is chosen and the aircraft on the ground: only the radar there gets answers.
    Ground,
    /// It answers with the altitude.
    Altitude,
}

impl Fact for Working {}

/// What a deck asks of a transponder. The code and the mode say what is to be, so asking twice
/// does what asking once does. The identification is a press, which happens once: whoever hands
/// this on never sends it again by itself.
///
/// ```
/// use avionics_base::readings::{Unit, UnitKind};
/// use avionics_base::transponder::{Mode, Squawk};
///
/// let transponder = Unit { kind: UnitKind::Transponder, number: 1 };
/// // Whatever is added later is not asked for here, and this line stays as it is.
/// let squawk = Squawk { mode: Some(Mode::Standby), ..Squawk::nothing(transponder) };
/// assert!(!squawk.ident);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Squawk {
    /// The transponder, of the kind `Transponder`.
    pub transponder: Unit,
    /// The code that it is to have; none leaves it as it is.
    pub code: Option<Code>,
    /// The mode that it is to work in; none leaves it as it is.
    pub mode: Option<Mode>,
    /// The key for the identification was pressed: it is to mark its answers for a while, so that
    /// the controller sees which aircraft it is.
    pub ident: bool,
}

impl Squawk {
    /// Asks nothing of `transponder`.
    #[must_use]
    pub const fn nothing(transponder: Unit) -> Self {
        Self {
            transponder,
            code: None,
            mode: None,
            ident: false,
        }
    }
}

#[cfg(test)]
mod tests;
