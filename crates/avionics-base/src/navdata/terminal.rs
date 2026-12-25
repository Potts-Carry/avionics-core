// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The published charts of an airport's terminal procedures.

use alloc::string::String;
use alloc::vec::Vec;

use crate::earth::{LatLon, wrap_180};

/// How far from the middle of a chart its scale is good for, degrees. No plan view reaches
/// as far, and much farther off the terms of the scale bend back onto the page.
const GOOD_FOR_DEG: f64 = 5.0;

/// What a terminal chart is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TerminalChartKind {
    /// The diagram of an airport.
    AirportDiagram,
    /// Takeoff or alternate minimums.
    Minimums,
    /// A departure procedure.
    Departure,
    /// A standard arrival.
    Arrival,
    /// An instrument approach.
    Approach,
}

/// How places on the earth fall on a chart that is drawn to scale.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartScale {
    /// The place the terms count from.
    pub centre: LatLon,
    /// How far across the page a place is, as a part of its width: the factors of 1, the
    /// degrees north and east of the centre, and north squared, north times east and east
    /// squared.
    pub across: [f64; 6],
    /// The same for how far down the page, as a part of its height.
    pub down: [f64; 6],
    /// The left, top, right and bottom edge of the plan view, as parts of the page.
    pub within: [f64; 4],
    /// The edges of the boxes in it that are not to scale.
    pub insets: Vec<[f64; 4]>,
}

impl ChartScale {
    /// Where on the page `at` falls, as parts of its width and height: also outside what
    /// is to scale.
    #[must_use]
    pub fn project(&self, at: LatLon) -> [f64; 2] {
        let north = at.lat_deg - self.centre.lat_deg;
        let east = wrap_180(at.lon_deg - self.centre.lon_deg);
        let terms = [1.0, north, east, north * north, north * east, east * east];
        [self.across, self.down].map(|factors| {
            let products = factors
                .iter()
                .zip(terms)
                .map(|(factor, term)| factor * term);
            products.sum()
        })
    }

    /// Where on the page `at` is drawn, if it is within the plan view and in none of the
    /// boxes there.
    #[must_use]
    pub fn place(&self, at: LatLon) -> Option<[f64; 2]> {
        let north = at.lat_deg - self.centre.lat_deg;
        let east = wrap_180(at.lon_deg - self.centre.lon_deg);
        if north.abs().max(east.abs()) > GOOD_FOR_DEG {
            return None;
        }
        let [x, y] = self.project(at);
        let inside = |[left, top, right, bottom]: &[f64; 4]| {
            (*left..=*right).contains(&x) && (*top..=*bottom).contains(&y)
        };
        (inside(&self.within) && !self.insets.iter().any(inside)).then_some([x, y])
    }
}

/// A page of a terminal chart.
#[derive(Debug, Clone, PartialEq)]
pub struct TerminalChart {
    /// What it is called, `RNAV (GPS) RWY 09`.
    pub name: String,
    /// What it is of.
    pub kind: TerminalChartKind,
    /// The north-west and the south-east corner of the page on the sheet a display draws
    /// all pages from. They say nothing of where the airport is.
    pub corners: [LatLon; 2],
    /// Where places fall on the page, when it is drawn to scale.
    pub scale: Option<ChartScale>,
}
