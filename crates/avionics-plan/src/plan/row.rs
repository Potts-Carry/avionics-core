// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A plan that is a row of points, in which a procedure has an airport of its own.

use avionics_base::memory::Ident;
use avionics_base::navdata::PointKind;

use super::edit::is_loose;
use super::{Plan, ProcedureAirport};
use crate::leg::{Part, PlanLeg};

impl<const LEGS: usize> Plan<LEGS> {
    /// Whether a procedure holds the airport at its end of the plan.
    pub(crate) fn ends_are_bound(&self) -> bool {
        self.rules.procedure_airport == ProcedureAirport::AtTheEnd
    }

    /// Whether an approach stands for the airport the row ends with.
    fn approach_stands_for_last(&self) -> bool {
        let rule = self.rules.procedure_airport;
        rule == ProcedureAirport::ApproachStandsForLast && self.destination.is_none()
    }

    /// How many legs of the row go when an approach is loaded: that which it will stand for, or
    /// one that is the same.
    pub(super) fn will_stand_for(&self) -> usize {
        if !self.approach_stands_for_last() {
            return 0;
        }
        let last = self.last_of_row();
        usize::from(match &self.stood_for {
            Some(airport) => last.is_some_and(|last| is_same_point(last, airport)),
            None => last.is_some_and(is_any_airport),
        })
    }

    /// Lets the approach stand for the airport the row ends with. No leg of an approach may be
    /// there yet, but for a missed one that stays.
    pub(super) fn stand_for_last(&mut self) {
        self.give_airport_back();
        if !self.approach_stands_for_last() || !self.last_of_row().is_some_and(is_any_airport) {
            return;
        }
        let place = self.places(Part::Approach).start.saturating_sub(1);
        self.stood_for = self.legs.get(place).cloned();
        self.legs.retain({
            let id = self.stood_for.as_ref().map(PlanLeg::id);
            move |leg| Some(leg.id()) != id
        });
    }

    /// Lets the airport that the approach stood for be the end of the row again. The approach has
    /// left room for it.
    pub(super) fn give_airport_back(&mut self) {
        let Some(leg) = self.airport_to_come() else {
            self.stood_for = None;
            return;
        };
        self.stood_for = None;
        let place = self.places(Part::Approach).start;
        let _full = self.legs.insert(place, leg);
    }

    /// That airport as it comes back. None: there is none, or the row ends with it anyway.
    pub(super) fn airport_to_come(&self) -> Option<PlanLeg> {
        let mut leg = self.to_come()?.clone();
        match self.last_of_row().map(PlanLeg::part) {
            Some(Part::Arrival | Part::Destination) => leg.join_destination(),
            _ => leg.join_enroute(),
        }
        Some(leg)
    }

    /// The same as it is kept.
    fn to_come(&self) -> Option<&PlanLeg> {
        let leg = self.stood_for.as_ref()?;
        let last = self.last_of_row();
        let is_there = last.is_some_and(|last| is_same_point(last, leg));
        (!is_there).then_some(leg)
    }

    /// Whether that airport was not found.
    pub(super) fn comes_back_locked(&self) -> bool {
        self.to_come().is_some_and(PlanLeg::is_locked)
    }

    /// The last leg before the approach.
    fn last_of_row(&self) -> Option<&PlanLeg> {
        let place = self.places(Part::Approach).start.checked_sub(1)?;
        self.legs.get(place)
    }

    /// Whether a leg of it leads from one point to another.
    pub(crate) fn has_way(&self) -> bool {
        let mut pairs = self.legs.iter().zip(self.legs.iter().skip(1));
        pairs.any(|(before, leg)| {
            let ends = before.known_end().zip(leg.known_end());
            !leg.is_hold() && ends.is_some_and(|(from, to)| from != to)
        })
    }

    /// Lets the points up to the first `airport` stand before the departure, and the others behind
    /// it. When the departure that is there leaves the same airport, they stand so already.
    pub(super) fn part_at(&mut self, airport: Ident) {
        let was = self.departure.as_ref();
        // Those of a plan that was kept stand so before it is loaded.
        let is_kept = was.is_none() && !self.places(Part::BeforeDeparture).is_empty();
        if is_kept || was.is_some_and(|departure| departure.airport == airport) {
            return;
        }
        self.legs.retain(|leg| leg.part() != Part::Departure);
        let places = self.places(Part::BeforeDeparture).start..self.places(Part::Enroute).end;
        let legs = self.legs.get_mut(places).unwrap_or_default();
        let before = legs.iter().position(|leg| is_airport(leg, airport));
        let before = before.map_or(0, |place| place.saturating_add(1));
        let (before, behind) = legs.split_at_mut_checked(before).unwrap_or_default();
        before.iter_mut().for_each(PlanLeg::join_before_departure);
        behind.iter_mut().for_each(PlanLeg::join_enroute);
    }

    /// Whether the airport of the row stands behind the arrival, and is no end of the plan. Points
    /// that the crew put behind it stand there too.
    pub(super) fn has_airport_behind(&self) -> bool {
        self.destination.is_none() && !self.places(Part::Destination).is_empty()
    }

    /// Whether this one stands there.
    pub(super) fn has_behind(&self, airport: Ident) -> bool {
        let first = self.part(Part::Destination).first();
        first.is_some_and(|leg| is_airport(leg, airport))
    }

    /// Lets the airport that the arrival leads to stand behind it, if the row ends with that. Where
    /// approaches stand for the last airport it can be any of the row, with all that follows it.
    pub(super) fn put_airport_behind(&mut self, airport: Ident) -> Option<()> {
        if self.destination.is_some() || self.has_airport_behind() {
            return None;
        }
        let row = self.places(Part::Enroute);
        let place = if self.approach_stands_for_last() {
            if self.approach.is_some() {
                return None;
            }
            let legs = self.legs.get(row.clone())?;
            let place = legs.iter().rposition(|leg| is_airport(leg, airport))?;
            row.start.saturating_add(place)
        } else {
            let place = row.clone().last()?;
            self.legs
                .get(place)
                .filter(|leg| is_airport(leg, airport))?;
            place
        };
        let behind = self.legs.get_mut(place..row.end)?;
        let count = behind.len();
        behind.iter_mut().for_each(PlanLeg::join_destination);
        let end = self
            .legs
            .partition_point(|leg| leg.part() != Part::Approach);
        self.legs.get_mut(place..end)?.rotate_left(count);
        Some(())
    }

    /// Lets it stand at the end of the row again, with all that stands behind it.
    pub(super) fn put_airport_back(&mut self) {
        if !self.has_airport_behind() {
            return;
        }
        let (arrival, behind) = (self.places(Part::Arrival), self.places(Part::Destination));
        let legs = self.legs.get_mut(arrival.start..behind.end);
        let legs = legs.unwrap_or_default();
        legs.rotate_left(arrival.len());
        let back = legs.iter_mut().take(behind.len());
        back.for_each(PlanLeg::join_enroute);
    }
}

fn is_any_airport(leg: &PlanLeg) -> bool {
    let point = leg.point();
    is_loose(leg.part()) && point.is_some_and(|point| point.kind == PointKind::Airport)
}

/// Both stand for themselves and lead to the same point.
fn is_same_point(one: &PlanLeg, other: &PlanLeg) -> bool {
    let of = |leg: &PlanLeg| leg.point().map(|point| (point.ident, point.at));
    is_loose(one.part()) && of(one) == of(other)
}

/// The leg leads to this airport.
fn is_airport(leg: &PlanLeg, airport: Ident) -> bool {
    let point = leg.point();
    point.is_some_and(|point| point.kind == PointKind::Airport && point.ident == airport)
}
