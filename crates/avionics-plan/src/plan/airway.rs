// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Airways in a plan.

use core::ops::Range;

use avionics_base::memory::Ident;
use avionics_base::navdata::NavPoint;

use super::{Plan, Removal};
use crate::leg::PlanLeg;
use crate::numbers::{LegId, Numbers};
use crate::refusal::PlanRefusal;
use crate::source::{LegSource, OnAirway};

/// An airway in a plan. The leg before it leads to where it is entered, and its last one to where
/// it is left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanAirway {
    /// Its name, `V16`.
    pub route: Ident,
    /// The places of its legs, and of the points along the way between them.
    pub places: Range<usize>,
}

impl<const LEGS: usize> Plan<LEGS> {
    /// The airway that the leg `id` lies in. None: it lies in none, or the plan has no such leg.
    ///
    /// A point that the crew puts between two of its legs makes two of it, which are one again
    /// without that point. One that is taken out only makes it shorter, or leaves a gap in it.
    #[must_use]
    pub fn airway(&self, id: LegId) -> Option<PlanAirway> {
        let place = self.place_of(id)?;
        let (before, behind) = self.legs.items().split_at_checked(place)?;
        let mut to_first = behind.iter().chain(before.iter().rev());
        // A point along the way lies in the airway that goes on behind it.
        let on = to_first.find_map(PlanLeg::on_airway)?;
        let count = |more: usize, legs: &mut dyn Iterator<Item = &PlanLeg>| {
            let ours = legs.take_while(|leg| leg.is_along() || leg.on_airway() == Some(on));
            let last = ours.enumerate().filter(|(_, leg)| !leg.is_along()).last();
            last.map(|(at, _)| at.saturating_add(more))
        };
        let end = count(1, &mut behind.iter())?;
        let first = count(1, &mut before.iter().rev());
        let is_inside = behind.first()?.on_airway().is_some() || first.is_some();
        is_inside.then(|| PlanAirway {
            route: on.route,
            places: place.saturating_sub(first.unwrap_or_default())..place.saturating_add(end),
        })
    }

    /// Lets the plan follow the airway `route` behind the leg `entry`. The first of `points` is
    /// the point that `entry` leads to, and the last the one where the airway is left. If the plan
    /// goes on with that point, it is there twice, and the leg between has no length.
    ///
    /// # Errors
    ///
    /// `points` does not begin where `entry` ends or has no second point, one of them is not on
    /// the Earth, nothing can stand behind `entry` (see [`Self::insert_after`]), or there is no
    /// room or there are no numbers for all of them.
    pub fn load_airway(
        &mut self,
        entry: LegId,
        route: Ident,
        points: &[NavPoint],
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let slot = self.place_after(entry)?;
        self.put_airway(slot.place..slot.place, route, points, numbers)?;
        self.mark_changed(slot.part);
        Ok(())
    }

    /// Loads the airway of the leg `id` again, as the database has it now: from the point where it
    /// is entered to the one where it is left, both of them in `points`. What the crew has changed
    /// in it is gone then, and so are the points along the way between its legs. After a refusal
    /// [`Self::loosen_airway`] keeps its points without the airway.
    ///
    /// # Errors
    ///
    /// The leg lies in no airway, `points` does not begin and end as that does, one of them is not
    /// on the Earth, or there is no room or there are no numbers for all of them.
    pub fn renew_airway(
        &mut self,
        id: LegId,
        points: &[NavPoint],
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let PlanAirway { route, places } = self.airway(id).ok_or(PlanRefusal::NoAirway)?;
        let exit = self.legs.get(places.clone()).and_then(<[PlanLeg]>::last);
        let exit = exit.and_then(PlanLeg::ends_at).map(|exit| exit.ident);
        if points.last().map(|last| last.ident) != exit {
            return Err(PlanRefusal::AirwayNotJoined);
        }
        self.put_airway(places, route, points, numbers)
    }

    /// Lets the points of the airway of the leg `id` stand for themselves.
    ///
    /// # Errors
    ///
    /// The leg lies in no airway.
    pub fn loosen_airway(&mut self, id: LegId) -> Result<(), PlanRefusal> {
        let airway = self.airway(id).ok_or(PlanRefusal::NoAirway)?;
        let legs = self.legs.get_mut(airway.places).unwrap_or_default();
        let ours = legs.iter_mut().filter(|leg| !leg.is_along());
        ours.for_each(|leg| leg.set_source(LegSource::Own));
        Ok(())
    }

    /// Takes the airway of the leg `id` out, with the points along the way between its legs. The
    /// point where it is entered stays.
    ///
    /// # Errors
    ///
    /// The leg lies in no airway.
    pub fn remove_airway(&mut self, id: LegId) -> Result<(), PlanRefusal> {
        let removal = self.removal_of_airway(id)?;
        self.take_out(removal)
    }

    /// What goes out with it.
    pub(crate) fn removal_of_airway(&self, id: LegId) -> Result<Removal, PlanRefusal> {
        let PlanAirway { places, .. } = self.airway(id).ok_or(PlanRefusal::NoAirway)?;
        let leg = self.legs.get(places.start);
        let part = leg.map(PlanLeg::part).ok_or(PlanRefusal::NoAirway)?;
        if self.places(part) == places {
            return self.removal_of(part);
        }
        Ok(Removal::Legs {
            first: places.start,
            end: places.end,
            part,
        })
    }

    /// Puts the legs to all `points` but the first in the place of those at `places`.
    fn put_airway(
        &mut self,
        places: Range<usize>,
        route: Ident,
        points: &[NavPoint],
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let before = places.start.checked_sub(1);
        let before = before.and_then(|before| self.legs.get(before));
        let before = before.ok_or(PlanRefusal::AirwayNotJoined)?;
        let [entry, points @ ..] = points else {
            return Err(PlanRefusal::AirwayNotJoined);
        };
        let enters = |at: &NavPoint| at.ident == entry.ident && at.at == entry.at;
        if points.is_empty() || !before.ends_at().is_some_and(enters) {
            return Err(PlanRefusal::AirwayNotJoined);
        }
        if !points.iter().all(|point| point.at.is_on_earth()) {
            return Err(PlanRefusal::NotSound);
        }
        let stay = self.legs.len().saturating_sub(places.len());
        if stay.saturating_add(points.len()) > LEGS {
            return Err(PlanRefusal::Full);
        }
        if !numbers.has(points.len()) {
            return Err(PlanRefusal::NoNumber);
        }
        let part = match self.legs.get(places.start) {
            Some(leg) if !places.is_empty() => leg.part(),
            _ => self.place_after(before.id())?.part,
        };
        let at = places.start;
        self.legs
            .splice(places, &[])
            .map_err(|_| PlanRefusal::Full)?;
        let mut loaded = None;
        for point in points {
            let id = numbers.next().ok_or(PlanRefusal::NoNumber)?;
            let loaded = *loaded.get_or_insert(id);
            let source = LegSource::Airway(OnAirway { route, loaded });
            let leg = PlanLeg::to(id, part, point.clone()).from(source);
            self.legs.push(leg).map_err(|_| PlanRefusal::Full)?;
        }
        // They were added at the end and go before what stands behind them.
        let behind = self.legs.get_mut(at..).unwrap_or_default();
        behind.rotate_right(points.len());
        Ok(())
    }

    /// Lets the airways of legs that lie in the other order now lead to the points where they were
    /// entered before. What leads to them is that of the leg before.
    pub(super) fn turn_airways(&mut self) {
        let mut before = LegSource::Own;
        let places = 0..self.legs.len();
        for leg in self.legs.get_mut(places).unwrap_or_default() {
            if !leg.is_along() {
                let own = *leg.source();
                leg.set_source(before);
                before = own;
            }
        }
    }
}
