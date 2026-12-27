// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The airports of a pack, and the questions they answer.

mod dates;
#[cfg(test)]
mod tests;
mod told;

use alloc::vec::Vec;
use core::ops::ControlFlow;

use avionics_base::earth::LatLon;
use avionics_base::navdata::{
    Airport, AirportMark, Count, Database, Edition, Found, NavDb, NavDbError, NavPoint, PointKind,
    Surface,
};
use flightbag_core::AirportDatabase;
use flightbag_core::airport::AirportRecord;

use dates::Dates;

/// The airports, runways and radio frequencies of a pack.
#[derive(Debug, Clone)]
pub struct Airports {
    pack: AirportDatabase,
    dates: Option<Dates>,
}

impl Airports {
    /// Those that the program carries within itself, for a host that has nothing newer. **A deck
    /// should prefer a pack that was fetched**, with [`Self::read`].
    ///
    /// They grow old with the program. The American ones of the revision of Flightbag that this
    /// workspace pins are of 26 November 2026, and their edition ended on 24 December 2026. What
    /// [`NavDb::editions`] gives has these dates, so a deck can say that they are out of date.
    ///
    /// # Errors
    ///
    /// [`NavDbError::Unreadable`] if they cannot be read.
    pub fn built_in() -> Result<Self, NavDbError> {
        flightbag_airports::decode_builtin().map_or(Err(NavDbError::Unreadable), Self::of)
    }

    /// Those of a pack that the host has read.
    ///
    /// # Errors
    ///
    /// [`NavDbError::Unreadable`] if it is damaged, of another kind, or empty.
    pub fn read(pack: &[u8]) -> Result<Self, NavDbError> {
        // Flightbag's own reader adds an airport that the pack may not have.
        AirportDatabase::decode_pack(pack).map_or(Err(NavDbError::Unreadable), Self::of)
    }

    fn of(pack: AirportDatabase) -> Result<Self, NavDbError> {
        if pack.is_empty() {
            return Err(NavDbError::Unreadable);
        }
        let dates = Dates::of(pack.records());
        Ok(Self { pack, dates })
    }

    /// The one shown as `ident`. Its other codes are not looked at: another airport may have
    /// the same as its first.
    fn one(&self, ident: &str) -> Result<&AirportRecord, NavDbError> {
        let mut all = self.pack.records().iter();
        let found = all.find(|record| record.ids.primary.as_str() == ident);
        found.ok_or(NavDbError::NotCovered)
    }

    /// Gives those that are `wanted`, the nearest to `near` first.
    fn nearest_of(
        &self,
        near: LatLon,
        most: usize,
        wanted: impl Fn(&AirportRecord) -> bool,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        if !near.is_on_earth() {
            return Err(NavDbError::NotCovered);
        }
        let all = self.pack.records().iter().filter(|record| wanted(record));
        let mut found: Vec<_> = all
            .map(|record| (told::place(record).distance_nm(near), record))
            .collect();
        found.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        Ok(give(
            found.into_iter().map(|(_, record)| record),
            most,
            each,
        ))
    }
}

/// Gives `records` in turn, and says that there may be more than the pack has.
fn give<'a>(
    records: impl Iterator<Item = &'a AirportRecord>,
    most: usize,
    each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
) -> Found {
    let mut count = Count::of(most);
    count.uncovered();
    for record in records {
        let Some(point) = told::point(record) else {
            count.leave_out();
            continue;
        };
        if count.give(|| each(&point)).is_break() {
            break;
        }
    }
    count.found()
}

/// Whether `place` lies between the south-west and north-east corners, which may have the date
/// line between them.
fn between(place: LatLon, [south_west, north_east]: [LatLon; 2]) -> bool {
    let (west, east) = (south_west.lon_deg, north_east.lon_deg);
    let lon = place.lon_deg;
    let across = if west <= east {
        lon >= west && lon <= east
    } else {
        lon >= west || lon <= east
    };
    across && place.lat_deg >= south_west.lat_deg && place.lat_deg <= north_east.lat_deg
}

/// Whether `text` has `part` in it, small or large letters alike.
fn has_in_it(text: &str, part: &str) -> bool {
    text.to_uppercase().contains(&part.to_uppercase())
}

impl NavDb for Airports {
    fn has(&self, database: Database) -> bool {
        database == Database::Navigation
    }

    fn editions(
        &self,
        each: &mut dyn FnMut(&Edition<'_>) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let mut count = Count::of(usize::MAX);
        let edition = match &self.dates {
            Some(dates) => dates.edition(),
            None => dates::undated(),
        };
        // Whoever asked for more than one gets no more either way.
        let _enough = count.give(|| each(&edition));
        Ok(count.found())
    }

    fn airport(&self, ident: &str, take: &mut dyn FnMut(&Airport<'_>)) -> Result<bool, NavDbError> {
        told::airport(self.one(ident)?, take)?;
        Ok(true)
    }

    fn surface(&self, ident: &str) -> Result<Option<Surface>, NavDbError> {
        let mut surface = None;
        self.airport(ident, &mut |airport| {
            surface = Some(AirportMark::of(airport, None).surface);
        })?;
        Ok(surface)
    }

    fn named(
        &self,
        ident: &str,
        near: LatLon,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let wanted = |record: &AirportRecord| record.ids.primary.as_str() == ident;
        self.nearest_of(near, most, wanted, each)
    }

    fn starting_with(
        &self,
        prefix: &str,
        near: LatLon,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let wanted = |record: &AirportRecord| record.ids.primary.as_str().starts_with(prefix);
        self.nearest_of(near, most, wanted, each)
    }

    fn searching(
        &self,
        text: &str,
        city: bool,
        near: LatLon,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        let wanted = |record: &AirportRecord| {
            let named = if city {
                &record.municipality
            } else {
                &record.name
            };
            has_in_it(named, text)
        };
        self.nearest_of(near, most, wanted, each)
    }

    fn nearest(
        &self,
        kind: PointKind,
        near: LatLon,
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        if kind != PointKind::Airport {
            return Err(NavDbError::Missing);
        }
        self.nearest_of(near, most, |_| true, each)
    }

    fn within(
        &self,
        corners: [LatLon; 2],
        kinds: &[PointKind],
        most: usize,
        each: &mut dyn FnMut(&NavPoint) -> ControlFlow<()>,
    ) -> Result<Found, NavDbError> {
        if !kinds.contains(&PointKind::Airport) {
            return Err(NavDbError::Missing);
        }
        let all = self.pack.records().iter();
        let mut found: Vec<_> = all
            .filter(|record| between(told::place(record), corners))
            .collect();
        found.sort_by(|one, other| {
            let tier = (one.tier as u8).cmp(&(other.tier as u8));
            tier.then(other.longest_runway_m.total_cmp(&one.longest_runway_m))
        });
        Ok(give(found.into_iter(), most, each))
    }
}
