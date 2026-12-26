// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A plan that is a row of points, in which a procedure has an airport of its own.

use avionics_base::memory::Ident;
use avionics_base::navdata::PointKind;

use super::{Plan, ProcedureAirport};
use crate::leg::{Part, PlanLeg};

impl<const LEGS: usize> Plan<LEGS> {
    /// Whether a procedure holds the airport at its end of the plan.
    pub(crate) fn ends_are_bound(&self) -> bool {
        self.rules.procedure_airport == ProcedureAirport::AtTheEnd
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

    /// Lets the airport that the arrival leads to stand behind it, if the row ends with that.
    pub(super) fn put_airport_behind(&mut self, airport: Ident) -> Option<()> {
        if self.destination.is_some() || self.has_airport_behind() {
            return None;
        }
        let place = self.places(Part::Enroute).last()?;
        let leg = self.legs.get_mut(place)?;
        if !is_airport(leg, airport) {
            return None;
        }
        leg.join_destination();
        let end = self
            .legs
            .partition_point(|leg| leg.part() != Part::Approach);
        self.legs.get_mut(place..end)?.rotate_left(1);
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

/// The leg leads to this airport.
fn is_airport(leg: &PlanLeg, airport: Ident) -> bool {
    let point = leg.point();
    point.is_some_and(|point| point.kind == PointKind::Airport && point.ident == airport)
}
