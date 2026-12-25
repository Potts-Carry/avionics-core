// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a database says of a station on the ground beyond its name, its place and its
//! frequency.

use alloc::string::String;
use serde::{Deserialize, Serialize};

/// How far a navaid is meant to be used from, as the authority classes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StationClass {
    /// A range for the airways of the upper airspace.
    High,
    /// A range for the lower airways.
    Low,
    /// A range for one terminal area.
    Terminal,
    /// A beacon of a few watts at the outer marker of an approach.
    Locator,
    /// A beacon of less than 50 watts.
    Medium,
    /// A beacon of 50 watts to 2 kilowatts.
    Homing,
    /// A beacon of 2 kilowatts or more.
    Powerful,
}

impl StationClass {
    /// The word or the letters a pilot knows it by.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Low => "Low",
            Self::Terminal => "Terminal",
            Self::Locator => "LOM",
            Self::Medium => "MH",
            Self::Homing => "H",
            Self::Powerful => "HH",
        }
    }
}

/// A range through which a flight service station answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Voice {
    /// The range's identifier.
    pub ident: String,
    /// Its frequency, kilohertz.
    pub khz: u32,
}

/// What is known of a navaid or of a radio site.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StationFacts {
    /// The city it stands by; empty when the database has none.
    pub city: String,
    /// Its class, where one is published.
    pub class: Option<StationClass>,
    /// The range it answers on, when its own frequency is only listened to.
    pub voice: Option<Voice>,
}
