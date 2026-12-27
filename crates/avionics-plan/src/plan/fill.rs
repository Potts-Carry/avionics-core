// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Changes of a plan. Each is checked whole before anything of it is done.

use avionics_base::navdata::{NavPoint, ProcedureKind, ProcedureLeg};

use super::{DestinationLeg, Placed, Plan};
use crate::ends::PlanEnd;
use crate::leg::{Part, PlanLeg};
use crate::numbers::{LegId, Numbers};
use crate::procedure::LoadedProcedure;
use crate::refusal::PlanRefusal;

/// What a procedure in the plan keeps as it is at its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bound {
    /// Nothing: there is none.
    Free,
    /// The airport.
    Airport,
    /// The airport and its runway.
    Runway,
}

impl<const LEGS: usize> Plan<LEGS> {
    /// Takes everything out. The rules stay.
    pub fn clear(&mut self) {
        self.legs.clear();
        self.origin = None;
        self.destination = None;
        self.departure = None;
        self.arrival = None;
        self.approach = None;
        self.stood_for = None;
    }

    /// Lets the plan begin at `end`, or nowhere. The same airport with another runway is the
    /// same leg.
    ///
    /// # Errors
    ///
    /// The departure in the plan leaves another airport or another runway, `end` is not on the
    /// Earth, or there is no room or no number for its leg.
    pub fn set_origin(
        &mut self,
        end: Option<PlanEnd>,
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let is_bound = self.departure.is_some() && self.ends_are_bound();
        let bound = if is_bound { Bound::Runway } else { Bound::Free };
        self.set_end(Part::Origin, end, bound, numbers)
    }

    /// Lets the plan end at `end`, or nowhere. The same airport with another runway is the same
    /// leg.
    /// It is assumed that an airport to which a procedure leads cannot be exchanged, and that the
    /// end takes the place of an airport an approach stands for.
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
        let has_procedure = self.arrival.is_some() || self.approach.is_some();
        let is_bound = has_procedure && self.ends_are_bound();
        let bound = if is_bound {
            Bound::Airport
        } else {
            Bound::Free
        };
        self.set_end(Part::Destination, end, bound, numbers)
    }

    /// Adds `point` at the end of the enroute part.
    /// It is assumed that a point cannot follow itself.
    ///
    /// # Errors
    ///
    /// It is the point beside it again, it is not on the Earth, or there is no room or no number
    /// for its leg.
    pub fn add(&mut self, point: NavPoint, numbers: &mut Numbers) -> Result<(), PlanRefusal> {
        self.insert(point, None, numbers)
    }

    /// Adds `point` before the departure, behind those that stand there already.
    ///
    /// # Errors
    ///
    /// There is no departure, or one of the reasons of [`Self::add`].
    pub fn add_before_departure(
        &mut self,
        point: NavPoint,
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        if self.departure.is_none() {
            return Err(PlanRefusal::NoDeparture);
        }
        let slot = self.slot_behind(Part::BeforeDeparture);
        self.check_slot(slot, &point, numbers)?;
        self.fill(slot, point, numbers)
    }

    /// Puts `procedure` with its `legs` where its kind belongs, in the place of the one of that
    /// kind that is there. What an approach does with the leg to the destination is told by
    /// [`PlanRules`](crate::PlanRules).
    ///
    /// # Errors
    ///
    /// It belongs to another airport than that end of the plan, unless
    /// the rule is one of the others of [`ProcedureAirport`](crate::ProcedureAirport), it has no
    /// legs, one of them cannot be flown, or there is no room or there are no numbers for all of them.
    pub fn load(
        &mut self,
        procedure: LoadedProcedure,
        legs: &[ProcedureLeg],
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        self.put((procedure, legs), None, None, numbers)
    }

    /// The same, and lets the plan begin or end at `end`, where the procedure belongs: both are
    /// done, or neither. For a plan that has no such end yet, or another one.
    ///
    /// # Errors
    ///
    /// Those of [`Self::load`], `end` is not on the Earth, or another procedure in the plan
    /// belongs to the airport that would go.
    pub fn load_at(
        &mut self,
        end: PlanEnd,
        procedure: LoadedProcedure,
        legs: &[ProcedureLeg],
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        self.put((procedure, legs), Some(end), None, numbers)
    }

    /// The same. Those of a missed approach before the place `kept` stay before a new approach.
    pub(crate) fn put(
        &mut self,
        (procedure, legs): (LoadedProcedure, &[ProcedureLeg]),
        end: Option<PlanEnd>,
        kept: Option<usize>,
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let kind = procedure.kind;
        let part = Part::from(kind);
        // The one that is replaced binds nothing any more.
        let (at_end, is_bound) = match kind {
            ProcedureKind::Departure => (Part::Origin, false),
            ProcedureKind::Arrival => (Part::Destination, self.approach.is_some()),
            ProcedureKind::Approach => (Part::Destination, self.arrival.is_some()),
        };
        let bound = if is_bound && self.ends_are_bound() {
            Bound::Airport
        } else {
            Bound::Free
        };
        let old = self.end(at_end).as_ref();
        if end.is_some() {
            check_end(old, end.as_ref(), bound)?;
        }
        let airport = end.as_ref().or(old.map(|old| &old.end));
        let is_there = airport.is_some_and(|end| end.airport.ident == procedure.airport);
        if !is_there && (self.ends_are_bound() || end.is_some()) {
            return Err(PlanRefusal::OtherAirport);
        }
        check_legs(legs)?;
        let arrives = self.arrival.is_some() || kind == ProcedureKind::Arrival;
        let approaches = self.approach.is_some() || kind == ProcedureKind::Approach;
        let has_leg = at_end == Part::Origin || self.leads_to_destination(arrives, approaches);
        let kept = kept.filter(|_| part == Part::Approach).unwrap_or_default();
        let mut stay = self.count_that_stay(part, at_end, kept);
        if kind == ProcedureKind::Approach && end.is_none() {
            stay = stay.saturating_sub(self.will_stand_for());
        }
        let come = legs
            .len()
            .saturating_add(usize::from(has_leg && airport.is_some()));
        if stay.saturating_add(come) > LEGS {
            return Err(PlanRefusal::Full);
        }
        let is_new = end.is_some() && kept_id(old, end.as_ref()).is_none();
        if !numbers.has(legs.len().saturating_add(usize::from(is_new))) {
            return Err(PlanRefusal::NoNumber);
        }
        let placed = end.map(|end| numbered(old, end, numbers)).transpose()?;
        let is_other = kind == ProcedureKind::Arrival && !self.has_behind(procedure.airport);
        if is_other || (placed.is_some() && at_end == Part::Destination) {
            self.put_airport_back();
        }
        if placed.is_some() {
            if at_end == Part::Destination {
                self.stood_for = None;
            }
            *self.end_mut(at_end) = placed;
        }
        if kind == ProcedureKind::Departure && !self.ends_are_bound() {
            self.part_at(procedure.airport);
        }
        *self.loaded(kind) = Some(procedure);
        // Until here no leg behind the destination has moved.
        let mut place = 0_usize;
        self.legs.retain(|leg| {
            let is_kept = place < kept && leg.is_missed();
            place = place.saturating_add(1);
            is_kept || leg.part() != part
        });
        self.put_end(at_end)?;
        if kind == ProcedureKind::Approach {
            self.stand_for_last();
        }
        self.put_legs(part, legs, numbers)?;
        if kind == ProcedureKind::Arrival {
            self.put_airport_behind(procedure.airport);
        }
        Ok(())
    }

    /// How many legs stay when those of `part` and the leg to its end are put anew, with those of a
    /// missed approach before the place `kept`.
    fn count_that_stay(&self, part: Part, at_end: Part, kept: usize) -> usize {
        let keeps_airport = at_end == Part::Destination && self.has_airport_behind();
        let stays = |leg: &&PlanLeg| leg.part() != part && (leg.part() != at_end || keeps_airport);
        let missed = self.legs.iter().take(kept).filter(|leg| leg.is_missed());
        let stay = self.legs.iter().filter(stays).count();
        stay.saturating_add(missed.count())
    }

    /// Puts `legs` behind those that `part` has.
    fn put_legs(
        &mut self,
        part: Part,
        legs: &[ProcedureLeg],
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let at = self.places(part).end;
        for leg in legs {
            let id = numbers.next().ok_or(PlanRefusal::NoNumber)?;
            let leg = PlanLeg::published(id, part, leg);
            self.legs.push(leg).map_err(|_| PlanRefusal::Full)?;
        }
        // They were added at the end and go before what stands behind them.
        let behind = self.legs.get_mut(at..).unwrap_or_default();
        behind.rotate_right(legs.len());
        Ok(())
    }

    fn set_end(
        &mut self,
        part: Part,
        end: Option<PlanEnd>,
        bound: Bound,
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let old = self.end(part).as_ref();
        check_end(old, end.as_ref(), bound)?;
        // An old end has its leg already, or is bound to an approach that stands in its place.
        if old.is_none() && end.is_some() && self.legs.len() >= LEGS {
            return Err(PlanRefusal::Full);
        }
        let placed = end.map(|end| numbered(old, end, numbers)).transpose()?;
        if part == Part::Destination && placed.is_some() {
            self.put_airport_back();
        }
        if let Some(old) = self.end_mut(part).take() {
            self.legs.retain(|leg| leg.id() != old.id);
        }
        if part == Part::Destination && placed.is_some() {
            self.stood_for = None;
        }
        *self.end_mut(part) = placed;
        self.put_end(part)
    }

    /// Whether a leg leads to the destination of a plan that `arrives` and `approaches` by a
    /// procedure.
    fn leads_to_destination(&self, arrives: bool, approaches: bool) -> bool {
        let stays = self.rules.destination == DestinationLeg::StaysBeforeApproach && !arrives;
        !approaches || stays
    }

    /// Brings the one leg of `part` up to its end, or takes it out.
    pub(super) fn put_end(&mut self, part: Part) -> Result<(), PlanRefusal> {
        if part == Part::Destination && self.has_airport_behind() {
            return Ok(());
        }
        let approaches = self.approach.is_some();
        let has_leg =
            part == Part::Origin || self.leads_to_destination(self.arrival.is_some(), approaches);
        let placed = self.end(part).as_ref().filter(|_| has_leg);
        let leg = placed.map(|placed| {
            let mut leg = PlanLeg::to(placed.id, part, placed.end.point());
            leg.set_locked(placed.is_locked);
            leg.set_altitude(placed.altitude);
            if part == Part::Destination && approaches {
                leg.flown_over()
            } else {
                leg
            }
        });
        let there = self.places(part);
        let done = self.legs.splice(there, leg.as_slice());
        done.map_err(|_| PlanRefusal::Full)
    }

    /// The end that the leg of `part` leads to.
    const fn end(&self, part: Part) -> &Option<Placed> {
        match part {
            Part::Origin => &self.origin,
            _ => &self.destination,
        }
    }

    const fn end_mut(&mut self, part: Part) -> &mut Option<Placed> {
        match part {
            Part::Origin => &mut self.origin,
            _ => &mut self.destination,
        }
    }

    pub(super) const fn loaded(&mut self, kind: ProcedureKind) -> &mut Option<LoadedProcedure> {
        match kind {
            ProcedureKind::Departure => &mut self.departure,
            ProcedureKind::Arrival => &mut self.arrival,
            ProcedureKind::Approach => &mut self.approach,
        }
    }
}

/// The legs of a procedure can be flown.
fn check_legs(legs: &[ProcedureLeg]) -> Result<(), PlanRefusal> {
    if legs.is_empty() {
        return Err(PlanRefusal::NoLegs);
    }
    if !legs.iter().all(|leg| leg.leg.is_sound()) {
        return Err(PlanRefusal::NotSound);
    }
    Ok(())
}

/// The number of the leg to `old`, when `end` is the same airport.
fn kept_id(old: Option<&Placed>, end: Option<&PlanEnd>) -> Option<LegId> {
    let (old, end) = old.zip(end)?;
    let (was, is) = (&old.end.airport, &end.airport);
    (was.ident == is.ident && was.at == is.at).then_some(old.id)
}

/// `end` with the number of its leg, in the place of `old`.
fn numbered(
    old: Option<&Placed>,
    end: PlanEnd,
    numbers: &mut Numbers,
) -> Result<Placed, PlanRefusal> {
    let kept = kept_id(old, Some(&end));
    let altitude = old.filter(|_| kept.is_some()).map(|old| old.altitude);
    let id = kept.or_else(|| numbers.next());
    let id = id.ok_or(PlanRefusal::NoNumber)?;
    Ok(Placed {
        end,
        id,
        altitude: altitude.unwrap_or_default(),
        is_locked: false,
    })
}

/// Whether `end` can take the place of `old`.
fn check_end(old: Option<&Placed>, end: Option<&PlanEnd>, bound: Bound) -> Result<(), PlanRefusal> {
    let same_airport = kept_id(old, end).is_some();
    let runway = |end: &PlanEnd| end.runway.map(|runway| runway.ident);
    let same_runway = old.map(|old| runway(&old.end)) == end.map(runway);
    let may = match bound {
        Bound::Free => true,
        Bound::Airport => same_airport,
        Bound::Runway => same_airport && same_runway,
    };
    if !may {
        return Err(PlanRefusal::HasProcedure);
    }
    if end.is_some_and(|end| !end.is_sound()) {
        return Err(PlanRefusal::NotSound);
    }
    Ok(())
}
