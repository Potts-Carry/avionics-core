// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a directory of airports says of one.

use alloc::string::String;
use alloc::vec::Vec;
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
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DirectoryEntry {
    /// The airport's name.
    pub name: String,
    /// The services known to be there. One that is not among them may be there too.
    pub services: Vec<AirportService>,
    /// What is said of it, each under its heading. A text may have several lines.
    pub facts: Vec<(String, String)>,
}
