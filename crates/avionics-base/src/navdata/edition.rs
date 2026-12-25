// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Which databases are aboard, what they hold and how long each is good.

use alloc::string::String;

use serde::{Deserialize, Serialize};

/// What a database holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Holds {
    /// Airports, navaids, airspaces, procedures.
    #[default]
    Navigation,
    /// The charts of terminal procedures.
    TerminalCharts,
    /// The taxiways of airports.
    Taxiways,
    /// Obstacles.
    Obstacles,
    /// Heights of the ground.
    Terrain,
    /// The directory of airports.
    Directory,
    /// Sectional and enroute charts.
    Charts,
}

/// Which database is loaded and when it is current.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Edition {
    /// What is in it.
    pub holds: Holds,
    /// What the database covers.
    pub coverage: String,
    /// Its cycle, `2611`.
    // bounded: a field with this name, not the iterator.
    pub cycle: String,
    /// First day it is effective, `29-OCT-2026`.
    pub effective: String,
    /// The moment it becomes so, seconds since 1970.
    pub effective_utc_s: Option<i64>,
    /// Day it expires.
    pub expires: String,
    /// The moment it does, seconds since 1970.
    pub expires_utc_s: Option<i64>,
}

impl Edition {
    /// The same edition, of a database that holds `holds`.
    #[must_use]
    pub fn holding(self, holds: Holds) -> Self {
        Self { holds, ..self }
    }

    /// Whether nobody can tell how long it is good, though it does not stay good for ever as
    /// the heights of the ground do.
    #[must_use]
    pub fn is_undated(&self) -> bool {
        self.expires_utc_s.is_none() && self.holds != Holds::Terrain
    }

    /// Whether it is out of date at `utc_s`.
    #[must_use]
    pub fn expired(&self, utc_s: f64) -> bool {
        self.expires_utc_s
            .is_some_and(|expires| utc_s >= expires as f64)
    }
}

/// One of the databases a display flies with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Database {
    /// Airports, navaids, airspaces and procedures.
    Navigation,
    /// Heights of the ground.
    Terrain,
    /// Obstacles.
    Obstacle,
}

impl Database {
    /// What it is called in a message.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Navigation => "navigation",
            Self::Terrain => "terrain",
            Self::Obstacle => "obstacle",
        }
    }
}
