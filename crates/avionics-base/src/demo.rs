// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One airport with a runway and an instrument approach, for the tests of the navigation data.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec::Vec;

use crate::earth::LatLon;
use crate::memory::Ident;
use crate::navdata::{
    Airport, AirportFrequency, Airspace, AirwayLeg, AirwayLevel, Edition, EmptyNavDb, FixRole,
    FrequencyUse, NavDb, NavPoint, Obstacle, PointKind, ProcedureHead, ProcedureLeg, Runway,
    RunwayEnd, RunwayLights, RunwaySurface, Site, Usage,
};

/// Where the airport is.
const FIELD: LatLon = LatLon::new(39.0, -75.5);
/// Its localizer, kilohertz.
const LOCALIZER_KHZ: u32 = 110_300;

/// A point, by its true bearing and distance from the airport.
pub fn point(ident: &str, kind: PointKind, course_deg: f64, nm: f64) -> NavPoint {
    let ident = Ident::new(ident).expect("a short identifier");
    NavPoint::new(ident, kind, FIELD.moved(course_deg, nm))
}

/// The database of that airport, which is called `KTST`, and of its approach `I09`.
#[derive(Debug)]
pub struct World;

impl World {
    /// The only one there is.
    pub fn country() -> Self {
        Self
    }
}

/// A runway toward the east, whose localizer serves that direction.
fn field() -> Airport {
    let end = |ident: &str, threshold_deg: f64, course_deg: f64| RunwayEnd {
        ident: ident.to_owned(),
        threshold: FIELD.moved(threshold_deg, 0.5),
        course_deg,
        elevation_ft: 0.0,
        displaced_ft: 0.0,
        traffic: None,
    };
    let runway = Runway {
        length_ft: 6_076.0,
        width_ft: 100.0,
        surface: RunwaySurface::Hard,
        lights: RunwayLights::Unknown,
        ends: [end("09", 270.0, 90.0), end("27", 90.0, 270.0)],
    };
    let localizer = AirportFrequency {
        service: "ILS 09".to_owned(),
        khz: LOCALIZER_KHZ,
        usable: FrequencyUse::Navigate,
        part_time: false,
        notes: Vec::new(),
    };
    Airport {
        point: point("KTST", PointKind::Airport, 0.0, 0.0),
        city: String::new(),
        usage: Usage::Public,
        site: Site::Land,
        fuel: None,
        fuels: Vec::new(),
        runways: [runway].to_vec(),
        frequencies: [localizer].to_vec(),
        time_zone: None,
    }
}

/// The approach from its first fix to the end of the missed approach.
fn approach(transition: Option<&str>) -> Vec<ProcedureLeg> {
    let first = transition.map(|ident| (ident, 270.0, 30.0, FixRole::Initial));
    let fixes = [
        ("INTER", 270.0, 12.0, FixRole::Enroute),
        ("FINAL", 270.0, 6.5, FixRole::Final),
        ("RW09", 270.0, 0.5, FixRole::MissedApproachPoint),
        ("MISSD", 90.0, 8.0, FixRole::Missed),
    ];
    let legs = first.into_iter().chain(fixes);
    legs.map(|(ident, course_deg, nm, role)| {
        ProcedureLeg::to(point(ident, PointKind::Fix, course_deg, nm), role)
    })
    .collect()
}

impl NavDb for World {
    fn airport(&self, ident: &str) -> Option<Airport> {
        (ident == "KTST").then(field)
    }
    fn procedure(&self, ident: &str, key: &str, transition: Option<&str>) -> Vec<ProcedureLeg> {
        if (ident, key) == ("KTST", "I09") {
            approach(transition)
        } else {
            Vec::new()
        }
    }

    // No test asks for anything else.
    fn editions(&self) -> Vec<Edition> {
        EmptyNavDb.editions()
    }
    fn named(&self, ident: &str, near: LatLon) -> Vec<NavPoint> {
        EmptyNavDb.named(ident, near)
    }
    fn starting_with(&self, prefix: &str, near: LatLon, limit: usize) -> Vec<NavPoint> {
        EmptyNavDb.starting_with(prefix, near, limit)
    }
    fn searching(&self, text: &str, city: bool, near: LatLon, limit: usize) -> Vec<NavPoint> {
        EmptyNavDb.searching(text, city, near, limit)
    }
    fn nearest(&self, kind: PointKind, near: LatLon, limit: usize) -> Vec<NavPoint> {
        EmptyNavDb.nearest(kind, near, limit)
    }
    fn within(&self, corners: [LatLon; 2], kinds: &[PointKind], limit: usize) -> Vec<NavPoint> {
        EmptyNavDb.within(corners, kinds, limit)
    }
    fn procedures(&self, ident: &str) -> Vec<ProcedureHead> {
        EmptyNavDb.procedures(ident)
    }
    fn airway_through(&self, route: &str, through: &str) -> Vec<NavPoint> {
        EmptyNavDb.airway_through(route, through)
    }
    fn airway_legs(
        &self,
        near: LatLon,
        nm: f64,
        level: AirwayLevel,
        limit: usize,
    ) -> Vec<AirwayLeg> {
        EmptyNavDb.airway_legs(near, nm, level, limit)
    }
    fn airway(&self, route: &str, from: &str, to: &str) -> Vec<NavPoint> {
        EmptyNavDb.airway(route, from, to)
    }
    fn airspaces(&self, near: LatLon, radius_nm: f64) -> Vec<Airspace> {
        EmptyNavDb.airspaces(near, radius_nm)
    }
    fn airspace_frequencies(&self, space: &Airspace) -> Vec<AirportFrequency> {
        EmptyNavDb.airspace_frequencies(space)
    }
    fn obstacles(&self, near: LatLon, radius_nm: f64) -> Vec<Obstacle> {
        EmptyNavDb.obstacles(near, radius_nm)
    }
    fn terrain_ft(&self, at: LatLon) -> Option<f64> {
        EmptyNavDb.terrain_ft(at)
    }
    fn variation_deg(&self, at: LatLon) -> f64 {
        EmptyNavDb.variation_deg(at)
    }
}
