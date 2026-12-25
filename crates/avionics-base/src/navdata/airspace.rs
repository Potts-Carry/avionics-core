// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Airspaces.

use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::earth::LatLon;

/// The class of an airspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AirspaceClass {
    /// Class B or a terminal manoeuvring area.
    B,
    /// Class C or a terminal control area.
    C,
    /// Class D.
    D,
    /// A restricted area.
    Restricted,
    /// A prohibited area.
    Prohibited,
    /// A warning area, over international waters.
    Warning,
    /// An alert area.
    Alert,
    /// A military operations area.
    Military,
    /// Class A.
    A,
    /// Class E that a chart outlines.
    E,
    /// A terminal radar service area.
    RadarService,
    /// The ring round a class B in which a transponder must tell its altitude.
    ModeCVeil,
    /// A radar area.
    Radar,
    /// A traffic zone of an airport.
    TrafficZone,
    /// A traffic zone of a military airport.
    MilitaryZone,
    /// An air defence identification zone.
    Identification,
    /// Any other.
    Other,
    /// An airway that is controlled airspace, as in Europe.
    EuroAirway,
}

impl AirspaceClass {
    /// What it is called in lists and beside the pointer.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::B => "Class B",
            Self::C => "Class C",
            Self::D => "Class D",
            Self::Restricted => "Restricted",
            Self::Prohibited => "Prohibited",
            Self::Warning => "Warning",
            Self::Alert => "Alert",
            Self::Military => "MOA",
            Self::A => "Class A",
            Self::E => "Class E",
            Self::RadarService => "TRSA",
            Self::ModeCVeil => "Mode C Veil",
            Self::Radar => "Radar Area",
            Self::TrafficZone => "ATZ/TIZ",
            Self::MilitaryZone => "MATZ",
            Self::Identification => "ADIZ",
            Self::Other => "Other",
            Self::EuroAirway => "Airway",
        }
    }
}

/// An airspace near the aircraft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Airspace {
    /// Its name.
    pub name: String,
    /// Its class.
    pub class: AirspaceClass,
    /// Floor above mean sea level, feet.
    pub floor_ft: f64,
    /// Ceiling above mean sea level, feet.
    pub ceiling_ft: f64,
    /// Its outline.
    pub outline: Vec<LatLon>,
    /// Who controls it, where the database says.
    pub agency: Option<String>,
}
