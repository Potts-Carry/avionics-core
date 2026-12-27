// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One database made of several.

mod merge;
#[cfg(test)]
mod tests;

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::ops::ControlFlow;

use avionics_base::earth::LatLon;
use avionics_base::navdata::{
    Airport, AirportFrequency, AirportMark, Airspace, AirspaceId, AirwayLeg, AirwayLevel, Database,
    DirectoryEntry, Edition, Ended, Found, NavDb, NavDbError, NavPoint, NavaidMark, Obstacle,
    PathPoint, PointKind, ProcedureHead, ProcedureKind, ProcedureLeg, StationFacts, Surface,
    SurfacePart, TerminalChart,
};

/// A database that can be asked from both displays at once.
type Shared = Box<dyn NavDb + Send + Sync>;
/// What takes the points of a search, one after another.
type Each<'a> = &'a mut dyn FnMut(&NavPoint) -> ControlFlow<()>;

/// Several databases that answer as one, as the airports of one pack and the waypoints of another.
///
/// The host gives them in the order in which they count: where two know the same, the first is
/// believed.
///
/// - **A search** gives the points of all in the order that the question promises, and no more of
///   them than were asked for. A point that two of them have comes once: one of the same
///   identifier and kind, less than two miles away.
/// - **One thing**, an airport or the facts of a station, comes from the first that has it.
/// - **What belongs together** comes from one of them alone: the procedures or the charts of an
///   airport from the first that has any.
/// - **Obstacles** and the parts of an airport's surface come from all, one database after the
///   other, also where two have the same.
///
/// **One that fails does not silence the others.** A search gives what they have, and says that
/// it did not cover all; one entry more is left out where a database could not be read. That
/// there is no such thing is said only when none has failed. A database that has nothing of the
/// kind, as one of airports when it is asked for beacons, counts neither way. One that is not
/// there at all can be given as the error that it is: see [`Self::with`].
///
/// The points of a search are gathered before the first is given, so a search takes memory for as
/// many as were asked for from each database.
#[derive(Default)]
pub struct Several {
    parts: Vec<Result<Shared, NavDbError>>,
}

impl core::fmt::Debug for Several {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let parts = self.parts.iter().map(|part| part.as_ref().map(|_| ()));
        f.debug_list().entries(parts).finish()
    }
}

impl Several {
    /// None yet. It answers like a database with nothing in it.
    #[must_use]
    pub const fn new() -> Self {
        Self { parts: Vec::new() }
    }

    /// With one more, which counts less than those before it.
    ///
    /// It takes what [`Airports::read`](crate::Airports::read) and its like answer. An error
    /// stands for the database that should be there, and shows in every answer that it could have
    /// changed. Whoever can do without it leaves it out instead.
    #[must_use]
    pub fn with(mut self, part: Result<impl NavDb + Send + Sync + 'static, NavDbError>) -> Self {
        self.parts.push(part.map(|part| Box::new(part) as Shared));
        self
    }

    /// Those that are not there: which one, counted from 0 in the order in which they were given,
    /// and why.
    pub fn failed(&self) -> impl Iterator<Item = (usize, NavDbError)> {
        let parts = self.parts.iter().enumerate();
        parts.filter_map(|(at, part)| Some((at, *part.as_ref().err()?)))
    }

    /// The points that each of them answers to `ask`, the nearest to `near` first.
    fn nearest_first(
        &self,
        near: LatLon,
        most: usize,
        ask: impl Fn(&dyn NavDb, usize, Each<'_>) -> Result<Found, NavDbError>,
        each: Each<'_>,
    ) -> Result<Found, NavDbError> {
        let nearer = merge::nearer(near);
        merge::in_order(&self.parts, most, ask, |point| point, nearer, each)
    }

    /// Whether the airport `ident` has an instrument approach. None where nobody can tell.
    fn has_approach(&self, ident: &str) -> Option<bool> {
        let searched = self.procedures(ident, usize::MAX, &mut |procedure| match procedure.kind {
            ProcedureKind::Approach => ControlFlow::Break(()),
            _ => ControlFlow::Continue(()),
        });
        let found = searched.ok()?;
        if found.ended == Ended::Enough {
            return Some(true);
        }
        (found.left_out == 0).then_some(false)
    }
}

impl NavDb for Several {
    fn has(&self, database: Database) -> bool {
        merge::present(&self.parts).any(|part| part.has(database))
    }

    fn editions(
        &self,
        each: &mut dyn FnMut(&Edition<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        merge::in_turn(&self.parts, usize::MAX, |part, count| {
            part.editions(&mut |edition| count.give(|| each(edition)))
        })
    }

    fn airport(&self, ident: &str, each: &mut dyn FnMut(&Airport<'_>)) -> Result<bool, NavDbError> {
        merge::first_whole(&self.parts, |part, given| {
            part.airport(ident, &mut |airport| {
                *given = true;
                each(airport);
            })
        })
    }

    fn surface(&self, ident: &str) -> Result<Option<Surface>, NavDbError> {
        merge::first(&self.parts, |part| part.surface(ident))
    }

    fn named(
        &self,
        ident: &str,
        near: LatLon,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let ask = |part: &dyn NavDb, most, each: &mut dyn FnMut(&NavPoint) -> _| {
            part.named(ident, near, most, each)
        };
        self.nearest_first(near, most, ask, each)
    }

    fn starting_with(
        &self,
        prefix: &str,
        near: LatLon,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let ask = |part: &dyn NavDb, most, each: &mut dyn FnMut(&NavPoint) -> _| {
            part.starting_with(prefix, near, most, each)
        };
        self.nearest_first(near, most, ask, each)
    }

    fn searching(
        &self,
        text: &str,
        city: bool,
        near: LatLon,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let ask = |part: &dyn NavDb, most, each: &mut dyn FnMut(&NavPoint) -> _| {
            part.searching(text, city, near, most, each)
        };
        self.nearest_first(near, most, ask, each)
    }

    fn nearest(
        &self,
        kind: PointKind,
        near: LatLon,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let ask = |part: &dyn NavDb, most, each: &mut dyn FnMut(&NavPoint) -> _| {
            part.nearest(kind, near, most, each)
        };
        self.nearest_first(near, most, ask, each)
    }

    fn airports_within(
        &self,
        near: LatLon,
        radius_nm: f64,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let ask = |part: &dyn NavDb, most, each: &mut dyn FnMut(&NavPoint) -> _| {
            part.airports_within(near, radius_nm, most, each)
        };
        self.nearest_first(near, most, ask, each)
    }

    fn landings_within(
        &self,
        near: LatLon,
        radius_nm: f64,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let ask = |part: &dyn NavDb, most, each: &mut dyn FnMut(&NavPoint) -> _| {
            part.landings_within(near, radius_nm, most, each)
        };
        self.nearest_first(near, most, ask, each)
    }

    fn within(
        &self,
        corners: [LatLon; 2],
        kinds: &[PointKind],
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let ask = |part: &dyn NavDb, most, each: &mut dyn FnMut(&NavPoint) -> _| {
            part.within(corners, kinds, most, each)
        };
        merge::in_order(
            &self.parts,
            most,
            ask,
            |point| point,
            merge::more_important,
            each,
        )
    }

    fn airport_marks(
        &self,
        corners: [LatLon; 2],
        most: usize,
        each: &mut dyn FnMut(&AirportMark) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let ask = |part: &dyn NavDb, most, each: &mut dyn FnMut(&AirportMark) -> _| {
            part.airport_marks(corners, most, each)
        };
        merge::in_order(
            &self.parts,
            most,
            ask,
            |mark| &mark.point,
            merge::more_important,
            &mut |mark| {
                if mark.instrument.is_some() {
                    return each(mark);
                }
                // The procedures may be in another database than the airport.
                let instrument = self.has_approach(&mark.point.ident);
                each(&AirportMark {
                    instrument,
                    ..mark.clone()
                })
            },
        )
    }

    fn navaid_marks(
        &self,
        corners: [LatLon; 2],
        most: usize,
        each: &mut dyn FnMut(&NavaidMark) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let ask = |part: &dyn NavDb, most, each: &mut dyn FnMut(&NavaidMark) -> _| {
            part.navaid_marks(corners, most, each)
        };
        merge::in_order(
            &self.parts,
            most,
            ask,
            |mark| &mark.point,
            merge::more_important,
            each,
        )
    }

    fn station(
        &self,
        point: &NavPoint,
        each: &mut dyn FnMut(&StationFacts<'_>),
    ) -> Result<bool, NavDbError> {
        merge::first_whole(&self.parts, |part, given| {
            part.station(point, &mut |facts| {
                *given = true;
                each(facts);
            })
        })
    }

    fn localizer(&self, ident: &str, near: LatLon) -> Result<Option<LatLon>, NavDbError> {
        let mut nearest: Option<LatLon> = None;
        let none = merge::first(&self.parts, |part| {
            let found = part.localizer(ident, near)?;
            let is_nearer = |at: &LatLon| {
                nearest.is_none_or(|known| at.distance_nm(near) < known.distance_nm(near))
            };
            nearest = found.filter(is_nearer).or(nearest);
            Ok(None)
        });
        if nearest.is_some() { Ok(nearest) } else { none }
    }

    fn has_directory(&self) -> bool {
        merge::present(&self.parts).any(NavDb::has_directory)
    }

    fn directory(
        &self,
        ident: &str,
        each: &mut dyn FnMut(&DirectoryEntry<'_>),
    ) -> Result<bool, NavDbError> {
        merge::first_whole(&self.parts, |part, given| {
            part.directory(ident, &mut |entry| {
                *given = true;
                each(entry);
            })
        })
    }

    fn terminal_charts(
        &self,
        ident: &str,
        most: usize,
        each: &mut dyn FnMut(&TerminalChart<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        merge::first_with_any(&self.parts, |part, given| {
            part.terminal_charts(ident, most, &mut |chart| {
                *given = true;
                each(chart)
            })
        })
    }

    fn airport_surface(
        &self,
        corners: [LatLon; 2],
        most: usize,
        each: &mut dyn FnMut(&SurfacePart<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        merge::in_turn(&self.parts, most, |part, count| {
            part.airport_surface(corners, usize::MAX, &mut |piece| count.give(|| each(piece)))
        })
    }

    fn procedures(
        &self,
        ident: &str,
        most: usize,
        each: &mut dyn FnMut(&ProcedureHead<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        merge::first_with_any(&self.parts, |part, given| {
            part.procedures(ident, most, &mut |head| {
                *given = true;
                each(head)
            })
        })
    }

    fn procedure(
        &self,
        ident: &str,
        key: &str,
        transition: Option<&str>,
        each: &mut dyn FnMut(&ProcedureLeg),
    ) -> Result<bool, NavDbError> {
        merge::first_whole(&self.parts, |part, given| {
            part.procedure(ident, key, transition, &mut |leg| {
                *given = true;
                each(leg);
            })
        })
    }

    fn path_point(&self, ident: &str, key: &str) -> Result<Option<PathPoint>, NavDbError> {
        merge::first(&self.parts, |part| part.path_point(ident, key))
    }

    fn airway_through(
        &self,
        route: &str,
        through: &str,
        each: &mut dyn FnMut(&NavPoint),
    ) -> Result<bool, NavDbError> {
        merge::first_whole(&self.parts, |part, given| {
            part.airway_through(route, through, &mut |point| {
                *given = true;
                each(point);
            })
        })
    }

    fn airway(
        &self,
        route: &str,
        from: &str,
        to: &str,
        each: &mut dyn FnMut(&NavPoint),
    ) -> Result<bool, NavDbError> {
        merge::first_whole(&self.parts, |part, given| {
            part.airway(route, from, to, &mut |point| {
                *given = true;
                each(point);
            })
        })
    }

    fn airway_legs(
        &self,
        near: LatLon,
        radius_nm: f64,
        level: AirwayLevel,
        most: usize,
        each: &mut dyn FnMut(&AirwayLeg<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let key = |leg: &AirwayLeg<'_>| {
            let mut ends = leg.ends.each_ref().map(|end| end.ident);
            ends.sort();
            (String::from(leg.route), ends)
        };
        let mut given = merge::Given::default();
        merge::in_turn(&self.parts, most, |part, count| {
            given.go_on();
            part.airway_legs(near, radius_nm, level, usize::MAX, &mut |leg| {
                if given.is_new(key(leg)) {
                    return count.give(|| each(leg));
                }
                ControlFlow::Continue(())
            })
        })
    }

    fn airspaces(
        &self,
        near: LatLon,
        radius_nm: f64,
        most: usize,
        each: &mut dyn FnMut(&Airspace<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let key = |space: &Airspace<'_>| {
            let limits = [space.floor_ft, space.ceiling_ft].map(f64::to_bits);
            (String::from(space.name), space.class, limits)
        };
        let mut given = merge::Given::default();
        merge::in_turn(&self.parts, most, |part, count| {
            given.go_on();
            part.airspaces(near, radius_nm, usize::MAX, &mut |space| {
                if given.is_new(key(space)) {
                    return count.give(|| each(space));
                }
                ControlFlow::Continue(())
            })
        })
    }

    fn airspace_frequencies(
        &self,
        id: AirspaceId,
        most: usize,
        each: &mut dyn FnMut(&AirportFrequency<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        merge::first_with_any(&self.parts, |part, given| {
            part.airspace_frequencies(id, most, &mut |frequency| {
                *given = true;
                each(frequency)
            })
        })
    }

    fn obstacles(
        &self,
        near: LatLon,
        radius_nm: f64,
        most: usize,
        each: &mut dyn FnMut(&Obstacle) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        merge::in_turn(&self.parts, most, |part, count| {
            part.obstacles(near, radius_nm, usize::MAX, &mut |obstacle| {
                count.give(|| each(obstacle))
            })
        })
    }

    fn terrain_ft(&self, at: LatLon) -> Result<Option<f64>, NavDbError> {
        merge::first(&self.parts, |part| part.terrain_ft(at))
    }

    fn grid_altitude_ft(&self, corner: [i16; 2]) -> Result<Option<f64>, NavDbError> {
        merge::first(&self.parts, |part| part.grid_altitude_ft(corner))
    }
}
