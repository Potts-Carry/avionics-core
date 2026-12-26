// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Where in the cockpit.

/// Where something is built in. A number that is not known here is a place all the same: the deck
/// says in its greeting which ones it has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place(pub u8);

impl Place {
    /// The display on the left.
    pub const LEFT: Self = Self(0);
    /// The display on the right.
    pub const RIGHT: Self = Self(1);
    /// A third display.
    pub const THIRD: Self = Self(2);
    /// The audio panel, which has lamps and no picture.
    pub const AUDIO: Self = Self(16);
    /// The yoke. It has no picture, and its link tells of its [buttons](crate::Yoke).
    pub const YOKE: Self = Self(17);
    /// The controller of the autopilot's modes, where it is a unit of its own, or where the
    /// simulator does not tell on which one a key was pressed.
    pub const MODES: Self = Self(18);
}
