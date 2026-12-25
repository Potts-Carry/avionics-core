// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What lies on the ground of an airport besides its runways.

use alloc::string::String;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

use crate::earth::LatLon;

/// What a part of an airport's ground is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SurfaceKind {
    /// The pavement of taxiways: an area.
    Taxiway,
    /// Pavement to park and load on: an area.
    Ramp,
    /// Where aircraft are freed of ice: an area.
    DeicingPad,
    /// Where aircraft have often strayed onto a runway: an area.
    HotSpot,
    /// Where to stop before a runway: a line.
    HoldLine,
    /// Where to stop so as not to disturb a landing by instruments: a line.
    InstrumentHoldLine,
    /// The letters of a taxiway: a place.
    TaxiwayName,
}

/// A part of an airport's ground.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfacePart {
    /// What it is.
    pub kind: SurfaceKind,
    /// Its name: the letters of a taxiway, `HS1` for a hot spot, or the runway a line
    /// holds short of. Empty when it has none.
    pub name: String,
    /// What pilots are told of it. Empty when there is nothing.
    pub note: String,
    /// The closed outlines of an area, those of its holes among them; or the points along
    /// a line; or one place.
    pub outlines: Vec<Vec<LatLon>>,
}
