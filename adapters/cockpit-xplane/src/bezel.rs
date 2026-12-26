// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The displays of X-Plane that a deck can take.

use std::ffi::c_int;
use std::fmt;

use cockpit_link::Place;

use crate::names::{LEFT_KEYS, LEFT_SCREEN, RIGHT_KEYS, RIGHT_SCREEN};

/// A display of X-Plane with the keys and knobs around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bezel {
    /// The one before the pilot.
    Left,
    /// The one in the middle.
    Right,
}

impl Bezel {
    /// Every one.
    pub const ALL: [Self; 2] = [Self::Left, Self::Right];

    /// Its place in the cockpit.
    #[must_use]
    pub const fn place(self) -> Place {
        match self {
            Self::Left => Place::LEFT,
            Self::Right => Place::RIGHT,
        }
    }

    /// Its number among the devices of X-Plane's SDK, `XPLMDeviceID`.
    #[must_use]
    pub const fn device(self) -> c_int {
        match self {
            Self::Left => 6,
            Self::Right => 7,
        }
    }

    /// How large its screen is, texels. X-Plane counts them from the lower left corner.
    #[must_use]
    pub const fn texels(self) -> [u16; 2] {
        match self {
            Self::Left | Self::Right => [1_024, 768],
        }
    }

    /// Its name in the files of an aircraft.
    #[must_use]
    pub const fn screen(self) -> &'static str {
        match self {
            Self::Left => LEFT_SCREEN,
            Self::Right => RIGHT_SCREEN,
        }
    }

    /// What the commands of its keys begin with.
    #[must_use]
    pub const fn keys(self) -> &'static str {
        match self {
            Self::Left => LEFT_KEYS,
            Self::Right => RIGHT_KEYS,
        }
    }
}

impl fmt::Display for Bezel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Left => "left display",
            Self::Right => "right display",
        })
    }
}
