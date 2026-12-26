// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The plan itself.

#[cfg(test)]
mod tests;

use core::ops::Range;

use avionics_base::memory::List;
use avionics_base::navdata::{FixRole, NavPoint, ProcedureKind, ProcedureLeg};

use super::ends::PlanEnd;
use super::figures::{Before, Distance, LegFigures};
use super::leg::{Part, PlanLeg};
use super::numbers::{LegId, Numbers};
use super::procedure::LoadedProcedure;
use super::refusal::PlanRefusal;

/// An end of the plan, with the number of its leg. The number stays while an approach stands in
/// the place of that leg.
#[derive(Debug, Clone, PartialEq)]
struct Placed {
    end: PlanEnd,
    id: LegId,
}

/// A flight plan of up to `LEGS` legs, those to its two ends among them.
///
/// Its legs lie in one row, in the order they are flown and so in that of their [`Part`]s. A part
/// without legs is still there to be shown.
///
/// A change is made whole or refused with its reason, and then nothing has changed. A leg that is
/// new gets a new number, and one that stays keeps its own.
///
/// It is large, half a kilobyte for each leg it has room for. Make it in a static, or behind a
/// pointer, and hand it on by reference.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan<const LEGS: usize> {
    legs: List<PlanLeg, LEGS>,
    origin: Option<Placed>,
    destination: Option<Placed>,
    departure: Option<LoadedProcedure>,
    arrival: Option<LoadedProcedure>,
    approach: Option<LoadedProcedure>,
}

impl<const LEGS: usize> Default for Plan<LEGS> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const LEGS: usize> Plan<LEGS> {
    /// A plan with nothing in it, and room for all its legs from the start.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            legs: List::with_places([const { PlanLeg::SPARE }; LEGS]),
            origin: None,
            destination: None,
            departure: None,
            arrival: None,
            approach: None,
        }
    }

    /// Its legs in the order they are flown.
    #[must_use]
    pub fn legs(&self) -> &[PlanLeg] {
        self.legs.items()
    }

    /// The legs of `part`, which may be none.
    #[must_use]
    pub fn part(&self, part: Part) -> &[PlanLeg] {
        self.legs.get(self.places(part)).unwrap_or_default()
    }

    /// The places of the legs of `part`. Those of an empty part lie where a leg of it would come.
    #[must_use]
    pub fn places(&self, part: Part) -> Range<usize> {
        let first = self.legs.partition_point(|leg| leg.part() < part);
        let end = self.legs.partition_point(|leg| leg.part() <= part);
        first..end
    }

    /// The place of the leg `id`. None: it is not in the plan, or not any more.
    #[must_use]
    pub fn place_of(&self, id: LegId) -> Option<usize> {
        self.legs.iter().position(|leg| leg.id() == id)
    }

    /// Where it begins.
    #[must_use]
    pub fn origin(&self) -> Option<&PlanEnd> {
        self.origin.as_ref().map(|placed| &placed.end)
    }

    /// Where it ends, also while an approach leads there.
    #[must_use]
    pub fn destination(&self) -> Option<&PlanEnd> {
        self.destination.as_ref().map(|placed| &placed.end)
    }

    /// The procedure of `kind` in it.
    #[must_use]
    pub const fn procedure(&self, kind: ProcedureKind) -> Option<&LoadedProcedure> {
        match kind {
            ProcedureKind::Departure => self.departure.as_ref(),
            ProcedureKind::Arrival => self.arrival.as_ref(),
            ProcedureKind::Approach => self.approach.as_ref(),
        }
    }

    /// Course and distance of every leg, in their order.
    pub fn figures(&self) -> impl Iterator<Item = LegFigures> {
        let mut before = Before::Nothing;
        self.legs.iter().map(move |leg| {
            let figures = leg.figures(before);
            before = Before::behind(leg);
            figures
        })
    }

    /// The way along the legs at `places`, each from the end of the one before it. Places the
    /// plan does not have add nothing.
    #[must_use]
    pub fn distance(&self, places: Range<usize>) -> Distance {
        let legs = self.figures().take(places.end).skip(places.start);
        Distance::along(legs)
    }

    /// The places of the legs to the landing: all but those of the missed approach.
    #[must_use]
    pub fn to_landing(&self) -> Range<usize> {
        let missed = |leg: &PlanLeg| leg.part() == Part::Approach && leg.role() == FixRole::Missed;
        let first = self.legs.iter().position(missed);
        0..first.unwrap_or(self.legs.len())
    }
}

impl<const LEGS: usize> Plan<LEGS> {
    /// Takes everything out.
    pub fn clear(&mut self) {
        self.legs.clear();
        self.origin = None;
        self.destination = None;
        self.departure = None;
        self.arrival = None;
        self.approach = None;
    }

    /// Lets the plan begin at `end`, or nowhere. The same airport with another runway is the
    /// same leg.
    ///
    /// # Errors
    ///
    /// The departure in the plan leaves another airport, `end` is not on the Earth, or there is
    /// no room or no number for its leg.
    pub fn set_origin(
        &mut self,
        end: Option<PlanEnd>,
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let is_bound = self.departure.is_some();
        let placed = self.placed(self.origin.as_ref(), end, is_bound, numbers)?;
        self.put_end(Part::Origin, placed.as_ref())?;
        self.origin = placed;
        Ok(())
    }

    /// Lets the plan end at `end`, or nowhere. The same airport with another runway is the same
    /// leg.
    ///
    /// # Errors
    ///
    /// The arrival or the approach in the plan leads to another airport, `end` is not on the
    /// Earth, or there is no room or no number for its leg.
    pub fn set_destination(
        &mut self,
        end: Option<PlanEnd>,
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let is_bound = self.arrival.is_some() || self.approach.is_some();
        let placed = self.placed(self.destination.as_ref(), end, is_bound, numbers)?;
        if self.approach.is_none() {
            self.put_end(Part::Destination, placed.as_ref())?;
        }
        self.destination = placed;
        Ok(())
    }

    /// Adds `point` at the end of the enroute part.
    ///
    /// # Errors
    ///
    /// It is the point before it again, it is not on the Earth, or there is no room or no number
    /// for its leg.
    pub fn add(&mut self, point: NavPoint, numbers: &mut Numbers) -> Result<(), PlanRefusal> {
        if !point.at.is_on_earth() {
            return Err(PlanRefusal::NotSound);
        }
        let at = self.places(Part::Enroute).end;
        // Procedures stay whole, so the crew may well begin at the point where one ends.
        let before = at.checked_sub(1).and_then(|before| self.legs.get(before));
        let before = before.filter(|leg| matches!(leg.part(), Part::Origin | Part::Enroute));
        let is_same = |there: &NavPoint| there.ident == point.ident && there.at == point.at;
        if before.and_then(PlanLeg::point).is_some_and(is_same) {
            return Err(PlanRefusal::SamePoint);
        }
        if self.legs.len() >= LEGS {
            return Err(PlanRefusal::Full);
        }
        let id = numbers.next().ok_or(PlanRefusal::NoNumber)?;
        let leg = PlanLeg::to(id, Part::Enroute, point);
        self.legs.insert(at, leg).map_err(|_| PlanRefusal::Full)
    }

    /// Puts `procedure` with its `legs` where its kind belongs, in the place of the one of that
    /// kind that is there. An approach also stands in the place of the leg to the destination.
    ///
    /// # Errors
    ///
    /// It belongs to another airport than that end of the plan, it has no legs, one of them
    /// cannot be flown, or there is no room or there are no numbers for all of them.
    pub fn load(
        &mut self,
        procedure: LoadedProcedure,
        legs: &[ProcedureLeg],
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let part = Part::from(procedure.kind);
        let goes = |leg: &PlanLeg| {
            let is_replaced = part == Part::Approach && leg.part() == Part::Destination;
            leg.part() == part || is_replaced
        };
        let end = match procedure.kind {
            ProcedureKind::Departure => self.origin(),
            ProcedureKind::Arrival | ProcedureKind::Approach => self.destination(),
        };
        if end.is_none_or(|end| end.airport.ident != procedure.airport) {
            return Err(PlanRefusal::OtherAirport);
        }
        if legs.is_empty() {
            return Err(PlanRefusal::NoLegs);
        }
        if !legs.iter().all(|leg| leg.leg.is_sound()) {
            return Err(PlanRefusal::NotSound);
        }
        let stay = self.legs.iter().filter(|leg| !goes(leg)).count();
        if stay.saturating_add(legs.len()) > LEGS {
            return Err(PlanRefusal::Full);
        }
        if !numbers.has(legs.len()) {
            return Err(PlanRefusal::NoNumber);
        }
        self.legs.retain(|leg| !goes(leg));
        let at = self.places(part).start;
        for leg in legs {
            let id = numbers.next().ok_or(PlanRefusal::NoNumber)?;
            let leg = PlanLeg::published(id, part, leg);
            self.legs.push(leg).map_err(|_| PlanRefusal::Full)?;
        }
        // They were added at the end and go before what stands behind them.
        let behind = self.legs.get_mut(at..).unwrap_or_default();
        behind.rotate_right(legs.len());
        *self.loaded(procedure.kind) = Some(procedure);
        Ok(())
    }

    const fn loaded(&mut self, kind: ProcedureKind) -> &mut Option<LoadedProcedure> {
        match kind {
            ProcedureKind::Departure => &mut self.departure,
            ProcedureKind::Arrival => &mut self.arrival,
            ProcedureKind::Approach => &mut self.approach,
        }
    }

    /// `end` with the number of its leg, in the place of `old`. A plan with a procedure there
    /// `is_bound` to that airport.
    fn placed(
        &self,
        old: Option<&Placed>,
        end: Option<PlanEnd>,
        is_bound: bool,
        numbers: &mut Numbers,
    ) -> Result<Option<Placed>, PlanRefusal> {
        let is_same = |old: &&Placed| {
            let new = end.as_ref().map(|end| &end.airport);
            new.is_some_and(|new| {
                new.ident == old.end.airport.ident && new.at == old.end.airport.at
            })
        };
        let kept = old.filter(is_same).map(|old| old.id);
        if is_bound && kept.is_none() {
            return Err(PlanRefusal::HasProcedure);
        }
        let Some(end) = end else {
            return Ok(None);
        };
        if !end.is_sound() {
            return Err(PlanRefusal::NotSound);
        }
        // An old end has its leg already, or is bound to an approach that stands in its place.
        if old.is_none() && self.legs.len() >= LEGS {
            return Err(PlanRefusal::Full);
        }
        let id = kept.or_else(|| numbers.next());
        let id = id.ok_or(PlanRefusal::NoNumber)?;
        Ok(Some(Placed { end, id }))
    }

    /// Brings the one leg of `part` up to its end.
    fn put_end(&mut self, part: Part, placed: Option<&Placed>) -> Result<(), PlanRefusal> {
        let leg = placed.map(|Placed { end, id }| PlanLeg::to(*id, part, end.point()));
        let there = self.places(part);
        let done = self.legs.splice(there, leg.as_slice());
        done.map_err(|_| PlanRefusal::Full)
    }
}
