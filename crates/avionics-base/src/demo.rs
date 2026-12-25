// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One airport with a runway and an instrument approach, for the tests of the navigation data.

use crate::earth::LatLon;
use crate::memory::Ident;
use crate::navdata::{
    Airport, AirportFrequency, FixRole, FrequencyUse, MOST_PROCEDURE_LEGS, NavDb, NavDbError,
    NavPoint, PointKind, ProcedureLeg, Runway, RunwayEnd, RunwayLights, RunwaySurface, Site, Usage,
    give_whole,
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

/// Gives the airport: a runway toward the east, whose localizer serves that direction.
pub fn field(take: &mut dyn FnMut(&Airport<'_>)) {
    let end = |ident, threshold_deg, course_deg| RunwayEnd {
        ident,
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
        service: "ILS 09",
        khz: LOCALIZER_KHZ,
        usable: FrequencyUse::Navigate,
        part_time: false,
        notes: &[],
    };
    take(&Airport {
        point: point("KTST", PointKind::Airport, 0.0, 0.0),
        city: "",
        usage: Usage::Public,
        site: Site::Land,
        fuel: None,
        fuels: &[],
        runways: &[runway],
        frequencies: &[localizer],
        time_zone: None,
    });
}

/// The approach from its first fix to the end of the missed approach.
fn approach(
    transition: Option<&str>,
) -> impl Iterator<Item = Result<ProcedureLeg, NavDbError>> + Clone {
    let first = transition.map(|ident| (ident, 270.0, 30.0, FixRole::Initial));
    let fixes = [
        ("INTER", 270.0, 12.0, FixRole::Enroute),
        ("FINAL", 270.0, 6.5, FixRole::Final),
        ("RW09", 270.0, 0.5, FixRole::MissedApproachPoint),
        ("MISSD", 90.0, 8.0, FixRole::Missed),
    ];
    let legs = first.into_iter().chain(fixes);
    legs.map(|(ident, course_deg, nm, role)| {
        let fix = point(ident, PointKind::Fix, course_deg, nm);
        Ok(ProcedureLeg::to(fix, role))
    })
}

// No test asks for anything else.
impl NavDb for World {
    fn airport(&self, ident: &str, take: &mut dyn FnMut(&Airport<'_>)) -> Result<bool, NavDbError> {
        let is_there = ident == "KTST";
        if is_there {
            field(take);
        }
        Ok(is_there)
    }
    fn procedure(
        &self,
        ident: &str,
        key: &str,
        transition: Option<&str>,
        each: &mut dyn FnMut(&ProcedureLeg),
    ) -> Result<bool, NavDbError> {
        if (ident, key) != ("KTST", "I09") {
            return Ok(false);
        }
        give_whole(approach(transition), MOST_PROCEDURE_LEGS, each)
    }
}
