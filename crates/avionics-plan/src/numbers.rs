// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The numbers that legs are known by.

/// The number of whoever makes legs of a plan that others may get: a navigation of this display
/// unit or of another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnitNumber(u8);

impl UnitNumber {
    /// For the only one there is.
    pub const ONLY: Self = Self(0);

    /// The unit `number`, up to 15.
    #[must_use]
    pub const fn new(number: u8) -> Option<Self> {
        if number > 15 {
            None
        } else {
            Some(Self(number))
        }
    }
}

/// The number of a leg. Its place in the plan changes, its number does not: whoever keeps it
/// can meet a leg that is gone, and never a wrong one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LegId(u32);

impl LegId {
    /// For a place without a leg.
    pub(crate) const SPARE: Self = Self(0);
}

/// Gives the numbers of a navigation or of a plan that is worked on beside it, each of them once
/// as long as the unit has power.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Numbers {
    unit: UnitNumber,
    given: u32,
}

impl Numbers {
    /// The unit has the upper four bits.
    const UNIT_SHIFT: u32 = 28;
    /// How many one unit has.
    const MOST: u32 = 1 << Self::UNIT_SHIFT;

    /// Those of `unit`, from the start.
    #[must_use]
    pub const fn of(unit: UnitNumber) -> Self {
        Self { unit, given: 0 }
    }

    /// Those of a unit that has `left` of them left.
    #[cfg(test)]
    pub(crate) const fn nearly_given(left: u32) -> Self {
        Self {
            unit: UnitNumber::ONLY,
            given: Self::MOST - left,
        }
    }

    /// Whether there are `count` more.
    pub(crate) fn has(&self, count: usize) -> bool {
        let left = Self::MOST.saturating_sub(self.given);
        u32::try_from(count).is_ok_and(|count| count <= left)
    }

    /// The next one. None after the last: no number is given twice.
    pub(crate) fn next(&mut self) -> Option<LegId> {
        let given = self.given;
        if given >= Self::MOST {
            return None;
        }
        self.given = given.saturating_add(1);
        Some(LegId((u32::from(self.unit.0) << Self::UNIT_SHIFT) | given))
    }
}

#[cfg(test)]
mod tests {
    use super::{Numbers, UnitNumber};

    #[test]
    fn units_give_different_numbers() {
        let mut first = Numbers::of(UnitNumber::ONLY);
        let mut other = Numbers::of(UnitNumber::new(15).unwrap());
        let numbers = [first.next(), first.next(), other.next(), other.next()];
        for (at, number) in numbers.iter().enumerate() {
            assert!(number.is_some());
            assert!(!numbers[..at].contains(number));
        }
        assert_eq!(UnitNumber::new(16), None);
    }

    #[test]
    fn the_last_number_is_given_once() {
        let mut numbers = Numbers::nearly_given(1);
        assert!(numbers.has(1) && !numbers.has(2));
        assert!(numbers.next().is_some());
        assert!(numbers.has(0) && !numbers.has(1));
        assert_eq!(numbers.next(), None);
        assert_eq!(numbers.next(), None);
    }
}
