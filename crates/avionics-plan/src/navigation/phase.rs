// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! In what phase the flight along the plan is, and the turn that comes next.

use avionics_base::earth::LatLon;
use avionics_base::legs::{Moving, Segment, Side, turn_bank_deg};
use avionics_base::navdata::{FixRole, PointKind};

use super::Navigation;
use super::underway::Sequence;
use crate::leg::{Part, PlanLeg};

/// The phase of a flight along a plan. What scale or name belongs to it is the deck's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlightPhase {
    /// Between terminal areas.
    Enroute,
    /// Near an airport of the plan, or on an approach before its final course.
    Terminal,
    /// Shortly before the final fix, and from there to the missed approach point. Beyond that
    /// too, until the crew goes on.
    Approach,
    /// On the missed approach.
    MissedApproach,
}

/// How far the phases reach. They are figures of the deck.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseReach {
    /// So near an airport of the plan its terminal area begins, nautical miles.
    pub terminal_nm: f64,
    /// So near the final fix the approach begins, nautical miles. An approach without one begins
    /// so near its missed approach point, which is assumed.
    pub approach_nm: f64,
}

/// The next turn along the line of the active leg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TurnAhead {
    /// The side it is to.
    pub side: Side,
    /// How far round it goes on this leg, degrees. A corner between two legs is cut, and its
    /// second half belongs to the next leg.
    pub by_deg: f64,
    /// The bank that keeps to it with the wind behind, degrees, at the present speed. Whether
    /// that is steep is for the deck to say.
    pub bank_deg: f64,
    /// The way to where it begins, nautical miles.
    pub to_go_nm: f64,
}

impl<const LEGS: usize> Navigation<LEGS> {
    /// The phase of the flight for an aircraft at `here`. None when no leg is active.
    #[must_use]
    pub fn phase(&self, here: LatLon, reach: &PhaseReach) -> Option<FlightPhase> {
        let active = self.active.as_ref()?;
        let leg = &active.leg;
        Some(if leg.is_missed() {
            FlightPhase::MissedApproach
        } else if self.is_on_final(here, reach.approach_nm) {
            FlightPhase::Approach
        } else if leg.part() == Part::Approach || self.is_near_airport(here, reach.terminal_nm) {
            FlightPhase::Terminal
        } else {
            FlightPhase::Enroute
        })
    }

    /// The turn that comes next before the end of the active leg. None in the last turn, on a
    /// line that goes straight on, on a hold, and before the first [`step`](Self::step).
    #[must_use]
    pub fn turn_ahead(&self, moving: &Moving) -> Option<TurnAhead> {
        let (leg, flown) = (&self.active.as_ref()?.leg, self.flown.as_ref()?);
        if leg.is_hold() {
            return None;
        }
        let pieces = &flown.row().segments;
        let now = flown.piece()?;
        let place = pieces
            .iter()
            .position(|piece| core::ptr::eq(piece, now))?
            .saturating_add(1);
        let ahead = pieces.get(place..)?;
        let first = ahead
            .iter()
            .position(|piece| matches!(piece, Segment::Arc { .. }))?;
        let ahead = ahead.get(first..)?;
        let Segment::Arc {
            radius_nm,
            turn,
            sweep_deg,
            ..
        } = *ahead.first()?
        else {
            return None;
        };
        let behind_it: f64 = ahead.iter().map(Segment::length_nm).sum();
        // As the line is planned: nowhere in the turn is the aircraft faster over the ground.
        let kt = moving.pace.airspeed_kt + moving.pace.wind.kt;
        Some(TurnAhead {
            side: turn,
            by_deg: sweep_deg.abs(),
            bank_deg: turn_bank_deg(kt, radius_nm),
            to_go_nm: (flown.to_go_nm(moving.at) - behind_it).max(0.0),
        })
    }

    /// Whether the active leg lies on the final course, or the aircraft is about to come to it.
    fn is_on_final(&self, here: LatLon, approach_nm: f64) -> bool {
        if self.sequence == Sequence::AtMissedPoint {
            return true;
        }
        let (Some(active), Some(place)) = (&self.active, self.active_place()) else {
            return false;
        };
        if active.leg.part() != Part::Approach {
            return false;
        }
        let of = |role| {
            let mut legs = self.plan.legs().iter();
            legs.position(|leg| leg.role() == role)
        };
        let Some(begin) = of(FixRole::Final).or_else(|| of(FixRole::MissedApproachPoint)) else {
            return false;
        };
        // One that is flown direct to from afar does not lie on the final course.
        let is_behind = place > begin && active.direct.is_none();
        let is_near = place >= begin
            && active
                .leg
                .ends_at()
                .is_some_and(|end| here.distance_nm(end.at) <= approach_nm);
        is_behind || is_near
    }

    /// Whether an airport of the plan is as near as this: an end of it, a point in it, or the one
    /// the approach leads to, which lies at its missed approach point.
    fn is_near_airport(&self, here: LatLon, terminal_nm: f64) -> bool {
        let is_airport = |leg: &&PlanLeg| {
            let is_one = |kind| kind == PointKind::Airport;
            leg.point().is_some_and(|point| is_one(point.kind))
                || leg.role() == FixRole::MissedApproachPoint
        };
        let active = self.active.as_ref().map(|active| &active.leg);
        let legs = self.plan.legs().iter().chain(active).filter(is_airport);
        let ends = [self.plan.origin(), self.plan.destination()];
        let ends = ends.into_iter().flatten().map(|end| end.airport.at);
        legs.filter_map(PlanLeg::known_end)
            .chain(ends)
            .any(|at| here.distance_nm(at) <= terminal_nm)
    }
}
