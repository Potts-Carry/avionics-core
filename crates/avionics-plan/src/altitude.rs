// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The altitude at the end of a leg, as the crew wants it.

use avionics_base::navdata::AltitudeLimit;

/// What the crew says of the altitude at a leg. The published one stays with the leg, so that it
/// can come back.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum CrewAltitude {
    /// Nothing: the published one counts, where there is one.
    #[default]
    Published,
    /// This one counts, whatever is published.
    Own(AltitudeLimit),
    /// None counts, whatever is published.
    Off,
}

impl CrewAltitude {
    /// It has no figure that is none.
    pub(crate) fn is_sound(self) -> bool {
        match self {
            Self::Own(limit) => is_sound(limit),
            Self::Published | Self::Off => true,
        }
    }
}

impl From<Option<AltitudeLimit>> for CrewAltitude {
    /// For a point without a published one.
    fn from(limit: Option<AltitudeLimit>) -> Self {
        limit.map_or(Self::Published, Self::Own)
    }
}

/// Its figures are numbers.
pub(crate) fn is_sound(limit: AltitudeLimit) -> bool {
    match limit {
        AltitudeLimit::At(ft) | AltitudeLimit::AtOrAbove(ft) | AltitudeLimit::AtOrBelow(ft) => {
            ft.is_finite()
        }
        AltitudeLimit::Between(low, high) => low.is_finite() && high.is_finite(),
    }
}

/// The altitude of the crew at a point of a plan that is kept, in little room: to about a hundredth
/// of a foot. Two altitudes that are the same are kept as one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StoredAltitude {
    /// Not lower than this, feet. Minus infinity: as low as wanted.
    low: f32,
    /// Not higher than this, feet. Infinity: as high as wanted.
    high: f32,
}

impl StoredAltitude {
    /// None.
    pub const NONE: Self = Self {
        low: f32::NEG_INFINITY,
        high: f32::INFINITY,
    };

    /// What is kept of `limit`.
    #[must_use]
    pub const fn of(limit: Option<AltitudeLimit>) -> Self {
        let Some(limit) = limit else {
            return Self::NONE;
        };
        match limit {
            AltitudeLimit::At(ft) => Self {
                low: ft as f32,
                high: ft as f32,
            },
            AltitudeLimit::AtOrAbove(ft) => Self {
                low: ft as f32,
                ..Self::NONE
            },
            AltitudeLimit::AtOrBelow(ft) => Self {
                high: ft as f32,
                ..Self::NONE
            },
            AltitudeLimit::Between(low, high) => Self {
                low: low as f32,
                high: high as f32,
            },
        }
    }

    /// The altitude again.
    #[must_use]
    pub fn limit(self) -> Option<AltitudeLimit> {
        let (low, high) = (f64::from(self.low), f64::from(self.high));
        let is_free = (low == f64::NEG_INFINITY, high == f64::INFINITY);
        match is_free {
            (true, true) => None,
            (true, false) => Some(AltitudeLimit::AtOrBelow(high)),
            _ if low.total_cmp(&high).is_eq() => Some(AltitudeLimit::At(low)),
            (false, true) => Some(AltitudeLimit::AtOrAbove(low)),
            (false, false) => Some(AltitudeLimit::Between(low, high)),
        }
    }
}
