// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A database that a test writes down, of places that do not exist.

use alloc::vec::Vec;
use core::ops::ControlFlow;

use avionics_base::earth::LatLon;
use avionics_base::legs::{Code, Given, Leg};
use avionics_base::memory::Ident;
use avionics_base::navdata::{
    Airport, AirportFrequency, Airspace, AirspaceClass, AirspaceId, AirwayLeg, AirwayLevel,
    ApproachGuidance, Count, Database, Found, FrequencyUse, NavDb, NavDbError, NavPoint, Obstacle,
    PointKind, ProcedureHead, ProcedureKind, ProcedureLeg, Site, Usage,
};

/// Where the tests are, in the middle of an ocean.
pub(super) const HERE: LatLon = LatLon::new(10.0, -30.0);

/// `ident`, so many miles north of [`HERE`].
pub(super) fn point(ident: &str, kind: PointKind, north_nm: f64) -> NavPoint {
    let at = LatLon::new(HERE.lat_deg + north_nm / 60.0, HERE.lon_deg);
    NavPoint::new(Ident::new(ident).unwrap(), kind, at)
}

#[derive(Default)]
pub(super) struct Made {
    /// What it answers to every question, if it fails.
    pub(super) error: Option<NavDbError>,
    /// Its points, the nearest first, and on a map in this order too.
    pub(super) points: Vec<NavPoint>,
    /// The procedures of every airport.
    pub(super) procedures: Vec<(&'static str, ProcedureKind)>,
    /// How many legs its procedures have, and whether they cannot be read to the end after all.
    pub(super) legs: Option<(usize, bool)>,
    pub(super) localizer: Option<LatLon>,
    /// Its airspaces with their floors, of the edition of this number.
    pub(super) airspaces: Vec<(&'static str, f64)>,
    pub(super) edition: u32,
    pub(super) airways: Vec<[&'static str; 3]>,
    pub(super) obstacles: usize,
    /// It has the ground as well.
    pub(super) has_terrain: bool,
}

impl Made {
    fn whole(&self) -> Result<(), NavDbError> {
        self.error.map_or(Ok(()), Err)
    }

    fn give(
        &self,
        most: usize,
        wanted: impl Fn(&NavPoint) -> bool,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        self.whole()?;
        let mut count = Count::of(most);
        for point in self.points.iter().filter(|point| wanted(point)) {
            if count.give(|| each(point)).is_break() {
                break;
            }
        }
        Ok(count.found())
    }
}

impl NavDb for Made {
    fn has(&self, database: Database) -> bool {
        match database {
            Database::Terrain => self.has_terrain,
            _ => true,
        }
    }

    fn airport(&self, ident: &str, take: &mut dyn FnMut(&Airport<'_>)) -> Result<bool, NavDbError> {
        self.whole()?;
        let is_it = |point: &&NavPoint| point.kind == PointKind::Airport && point.ident == ident;
        let Some(point) = self.points.iter().find(is_it) else {
            return Ok(false);
        };
        take(&Airport {
            point: point.clone(),
            city: "",
            usage: Usage::Unknown,
            site: Site::Land,
            fuel: None,
            fuels: &[],
            runways: &[],
            frequencies: &[],
            time_zone: None,
        });
        Ok(true)
    }

    fn starting_with(
        &self,
        prefix: &str,
        _: LatLon,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        self.give(most, |point| point.ident.starts_with(prefix), each)
    }

    fn nearest(
        &self,
        kind: PointKind,
        _: LatLon,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        self.give(most, |point| point.kind == kind, each)
    }

    fn within(
        &self,
        _: [LatLon; 2],
        kinds: &[PointKind],
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        self.give(most, |point| kinds.contains(&point.kind), each)
    }

    fn localizer(&self, _: &str, _: LatLon) -> Result<Option<LatLon>, NavDbError> {
        self.whole()?;
        Ok(self.localizer)
    }

    fn procedures(
        &self,
        _: &str,
        most: usize,
        each: &mut dyn FnMut(&ProcedureHead<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        self.whole()?;
        let mut count = Count::of(most);
        for (key, kind) in &self.procedures {
            let head = ProcedureHead {
                key,
                title: key,
                kind: *kind,
                runway: None,
                guidance: ApproachGuidance::Lnav,
                transitions: &[],
            };
            if count.give(|| each(&head)).is_break() {
                break;
            }
        }
        Ok(count.found())
    }

    fn procedure(
        &self,
        _: &str,
        _: &str,
        _: Option<&str>,
        each: &mut dyn FnMut(&ProcedureLeg),
    ) -> Result<bool, NavDbError> {
        self.whole()?;
        let Some((legs, is_torn)) = self.legs else {
            return Ok(false);
        };
        let given = Given {
            course_deg: Some(90.0),
            ..Given::default()
        };
        for _ in 0..legs {
            each(&ProcedureLeg {
                leg: Leg::coded(Code::Vm, &given).unwrap(),
                point: None,
            });
        }
        if is_torn {
            return Err(NavDbError::Unreadable);
        }
        Ok(true)
    }

    fn airway_legs(
        &self,
        _: LatLon,
        _: f64,
        level: AirwayLevel,
        most: usize,
        each: &mut dyn FnMut(&AirwayLeg<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        self.whole()?;
        let mut count = Count::of(most);
        for [route, from, to] in &self.airways {
            let leg = AirwayLeg {
                route,
                level,
                ends: [from, to].map(|ident| point(ident, PointKind::Fix, 0.0)),
                minimum_ft: None,
            };
            if count.give(|| each(&leg)).is_break() {
                break;
            }
        }
        Ok(count.found())
    }

    fn airspaces(
        &self,
        _: LatLon,
        _: f64,
        most: usize,
        each: &mut dyn FnMut(&Airspace<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        self.whole()?;
        let mut count = Count::of(most);
        for (number, (name, floor_ft)) in (0..).zip(&self.airspaces) {
            let edition = self.edition;
            let space = Airspace {
                id: AirspaceId { edition, number },
                name,
                class: AirspaceClass::D,
                floor_ft: *floor_ft,
                ceiling_ft: 5_000.0,
                outline: &[],
                agency: None,
            };
            if count.give(|| each(&space)).is_break() {
                break;
            }
        }
        Ok(count.found())
    }

    fn airspace_frequencies(
        &self,
        id: AirspaceId,
        most: usize,
        each: &mut dyn FnMut(&AirportFrequency<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        self.whole()?;
        if id.edition != self.edition {
            return Err(NavDbError::OtherEdition);
        }
        let mut count = Count::of(most);
        let _enough = count.give(|| {
            each(&AirportFrequency {
                service: "Approach",
                khz: 120_000 + self.edition,
                usable: FrequencyUse::TalkAndListen,
                part_time: false,
                notes: &[],
            })
        });
        Ok(count.found())
    }

    fn obstacles(
        &self,
        _: LatLon,
        _: f64,
        most: usize,
        each: &mut dyn FnMut(&Obstacle) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        self.whole()?;
        let mut count = Count::of(most);
        for _ in 0..self.obstacles {
            let obstacle = Obstacle {
                at: HERE,
                top_msl_ft: 500.0,
                height_ft: 500.0,
                lighted: false,
            };
            if count.give(|| each(&obstacle)).is_break() {
                break;
            }
        }
        Ok(count.found())
    }
}
