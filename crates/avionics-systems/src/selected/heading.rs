// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The heading that the crew has selected.

use avionics_base::readings::{Bearing, Quantity};

/// The selected heading in whole degrees, against the north that the compass shows. North is 360 and
/// never 0. Until the crew selects one it is north. Basis: assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SelectedHeading(u16);

impl SelectedHeading {
    /// North.
    pub const NORTH: Self = Self(360);

    /// The whole degree next to `heading`. There is none when that is no direction.
    ///
    /// ```
    /// use avionics_base::readings::Bearing;
    /// use avionics_systems::selected::SelectedHeading;
    ///
    /// let next_to = |heading| SelectedHeading::next_to(Bearing(heading)).map(SelectedHeading::degrees);
    /// assert_eq!([next_to(89.6), next_to(0.2)], [Some(90), Some(360)]);
    /// ```
    #[must_use]
    pub fn next_to(heading: Bearing) -> Option<Self> {
        // The sum is in the range of the whole number, and cutting it off rounds it.
        Bearing::exists(heading.0).then(|| Self::round((heading.0 + 0.5) as i32))
    }

    /// The same turned by so many `clicks` of a degree, to the right above zero, round and round.
    #[must_use]
    pub fn turned(self, clicks: i8) -> Self {
        Self::round(i32::from(self.0).saturating_add(i32::from(clicks)))
    }

    /// Its degrees, from 1 to 360.
    #[must_use]
    pub const fn degrees(self) -> u16 {
        self.0
    }

    /// The same direction from 1 to 360 degrees.
    fn round(degrees: i32) -> Self {
        let beyond_one = degrees.saturating_sub(1).rem_euclid(360);
        Self(
            u16::try_from(beyond_one)
                .unwrap_or_default()
                .saturating_add(1),
        )
    }
}

impl Default for SelectedHeading {
    fn default() -> Self {
        Self::NORTH
    }
}

#[cfg(test)]
mod tests;
