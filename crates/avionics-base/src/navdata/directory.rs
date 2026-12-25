// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a directory of airports says of one.

use serde::{Deserialize, Serialize};

/// A service that a directory marks with a sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AirportService {
    /// A restaurant on the airport.
    Restaurant,
    /// Fuel to be had without anyone there.
    SelfServeFuel,
    /// A car lent to crews.
    CourtesyCar,
}

/// An airport's entry in a directory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DirectoryEntry<'a> {
    /// The airport's name.
    pub name: &'a str,
    /// The services known to be there. One that is not among them may be there too.
    pub services: &'a [AirportService],
    /// What is said of it, each under its heading. A text may have several lines.
    pub facts: &'a [(&'a str, &'a str)],
}
