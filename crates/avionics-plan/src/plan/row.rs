// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A plan that is a row of points, in which a procedure has an airport of its own.

use avionics_base::memory::Ident;
use avionics_base::navdata::PointKind;

use super::{Plan, ProcedureAirport};
use crate::leg::{Part, PlanLeg};

impl<const LEGS: usize> Plan<LEGS> {
    /// Whether a procedure holds the airport at its end of the plan.
    pub(super) fn ends_are_bound(&self) -> bool {
        self.rules.procedure_airport == ProcedureAirport::AtTheEnd
    }

    /// Lets the points up to the first `airport` stand before the departure, and the others behind
    /// it. When the departure that is there leaves the same airport, they stand so already.
    pub(super) fn part_at(&mut self, airport: Ident) {
        let was = self.departure.as_ref();
        if was.is_some_and(|departure| departure.airport == airport) {
            return;
        }
        self.legs.retain(|leg| leg.part() != Part::Departure);
        let places = self.places(Part::BeforeDeparture).start..self.places(Part::Enroute).end;
        let legs = self.legs.get_mut(places).unwrap_or_default();
        let is_airport = |leg: &PlanLeg| {
            let point = leg.point();
            point.is_some_and(|point| point.kind == PointKind::Airport && point.ident == airport)
        };
        let before = legs.iter().position(is_airport);
        let before = before.map_or(0, |place| place.saturating_add(1));
        let (before, behind) = legs.split_at_mut_checked(before).unwrap_or_default();
        before.iter_mut().for_each(PlanLeg::join_before_departure);
        behind.iter_mut().for_each(PlanLeg::join_enroute);
    }
}
