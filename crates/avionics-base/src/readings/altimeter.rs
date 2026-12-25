// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The pressure that the crew sets an altimeter to.

use serde::{Deserialize, Serialize};

/// What an altimeter is set to. The crew chooses it, so it is no reading: it has no age and
/// does not fail. It is kept as it was chosen, in the steps in which each unit is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum AltimeterSetting {
    /// The pressure of the standard atmosphere, for flight levels.
    #[default]
    Standard,
    /// Hundredths of an inch of mercury.
    InchesOfMercury {
        /// 2992 is 29.92 inches.
        hundredths: u16,
    },
    /// Hectopascals.
    Hectopascals {
        /// Whole ones.
        whole: u16,
    },
}
