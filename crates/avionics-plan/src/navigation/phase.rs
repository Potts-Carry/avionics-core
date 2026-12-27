// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! In what phase the flight along the plan is, and the turn that comes next.

use avionics_base::earth::{LatLon, wrap_180, wrap_360};
use avionics_base::legs::{Begin, Flown, Moving, Pair, Path, Segment, Side, turn_bank_deg};
use avionics_base::navdata::{FixRole, PointKind};

use super::Navigation;
use super::underway::Sequence;
use crate::figures::Before;
use crate::leg::{Part, PlanLeg};

/// The phase of a flight along a plan. What scale or name belongs to it is the deck's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlightPhase {
    /// Between terminal areas.
    Enroute,
    /// In the terminal area of an airport: see [`PhaseReach`].
    Terminal,
    /// Shortly before the final fix, and from there to the missed approach point. Beyond that
    /// too, until the crew goes on.
    Approach,
    /// On the missed approach.
    MissedApproach,
}

/// Which airports have a terminal area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalAirports {
    /// That of departure and the destination. In a plan without ends these are an airport that it
    /// begins with, and the one the approach leads to or else the last airport behind that. One
    /// that is alone in the plan is both, and one outside it that is flown direct to is the
    /// destination: both are assumed.
    BothEnds,
    /// Every airport of the plan, and one outside it that is flown direct to.
    Every,
}

/// Where the phases begin and end. All of it is for the deck to say.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseReach {
    /// So far from the airport of departure its terminal area reaches, nautical miles.
    pub departure_nm: f64,
    /// So far from the destination its terminal area reaches, and that of an airport between the
    /// two, nautical miles.
    pub destination_nm: f64,
    /// So near the final fix the approach begins, nautical miles. An approach without one begins
    /// so near its missed approach point, which is assumed.
    pub approach_nm: f64,
    /// Which airports have a terminal area.
    pub airports: TerminalAirports,
    /// A departure is terminal up to its last point, however far that is, and so is all that
    /// follows the first point of an arrival. A departure whose point is flown direct to is not,
    /// until the crew activates a leg again. That it lasts so long is assumed.
    pub with_procedures: bool,
    /// All of an approach is terminal, however far it begins from the airport.
    pub with_approach: bool,
    /// The approach begins also near a point behind the final fix that is flown direct to. If not,
    /// it does not begin until the crew activates a leg again. That it lasts so long is assumed.
    pub inside_final_fix: bool,
}

/// The next turn along the line of the active leg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TurnAhead {
    /// The side it is to.
    pub side: Side,
    /// How far round it goes on this leg, degrees. A corner between two legs is cut, and its
    /// second half belongs to the next leg.
    pub by_deg: f64,
    /// The whole change of course, degrees: from the course before the turn to that behind it.
    /// At a corner both halves are in it. Behind a point where no corner is cut it is that to the
    /// course of the next leg, however far the turn swings to come back to its line.
    pub change_deg: f64,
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
        } else if self.is_on_final(here, reach) {
            FlightPhase::Approach
        } else if self.is_terminal(here, reach) {
            FlightPhase::Terminal
        } else {
            FlightPhase::Enroute
        })
    }

    /// The turn that comes next before the end of the active leg, or behind its end where no
    /// corner is cut: where that is flown over, and before a heading. None in the last turn, on a
    /// line that goes straight on, on a hold, before one, on a leg whose end is no place yet, and
    /// before the first [`step`](Self::step).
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
            .position(|piece| matches!(piece, Segment::Arc { .. }));
        let Some(first) = first else {
            return self.turn_behind(flown, moving);
        };
        let ahead = ahead.get(first..)?;
        let behind_it: f64 = ahead.iter().map(Segment::length_nm).sum();
        let to_go_nm = flown.to_go_nm(moving.at) - behind_it;
        let mut turn = turn_of(ahead.first()?, to_go_nm, moving)?;
        if let (1, Some(rest)) = (ahead.len(), &flown.row().next.turning) {
            turn.change_deg += rest.turned_deg().abs();
        }
        Some(turn)
    }

    /// Whether the active leg lies on the final course, or the aircraft is about to come to it.
    fn is_on_final(&self, here: LatLon, reach: &PhaseReach) -> bool {
        if self.joined_inside && !reach.inside_final_fix {
            return false;
        }
        if self.sequence == Sequence::AtMissedPoint {
            return true;
        }
        let (Some(active), Some(place)) = (&self.active, self.active_place()) else {
            return false;
        };
        if active.leg.part() != Part::Approach {
            return false;
        }
        let Some(begin) = self.final_begin() else {
            return false;
        };
        // One that is flown direct to from afar does not lie on the final course.
        let is_behind = place > begin && active.direct.is_none();
        let is_near = place >= begin
            && active
                .leg
                .ends_at()
                .is_some_and(|end| here.distance_nm(end.at) <= reach.approach_nm);
        is_behind || is_near
    }

    /// The place of the leg to the final fix, or to the missed approach point without one.
    fn final_begin(&self) -> Option<usize> {
        let of = |role| {
            let mut legs = self.plan.legs().iter();
            legs.position(|leg| leg.role() == role)
        };
        of(FixRole::Final).or_else(|| of(FixRole::MissedApproachPoint))
    }

    /// The leg at `place` leads to a point behind the final fix, up to the missed approach point.
    pub(super) fn is_inside_final(&self, place: usize) -> bool {
        let is_behind = self.final_begin().is_some_and(|begin| place > begin);
        is_behind && self.is_approach(place)
    }

    /// The active leg is one of an approach before its missed approach.
    pub(super) fn is_on_approach(&self) -> bool {
        self.active_place()
            .is_some_and(|place| self.is_approach(place))
    }

    fn is_approach(&self, place: usize) -> bool {
        let leg = self.plan.legs().get(place);
        leg.is_some_and(|leg| leg.part() == Part::Approach && !leg.is_missed())
    }

    fn is_terminal(&self, here: LatLon, reach: &PhaseReach) -> bool {
        let place = self.active_place();
        let is_in = |part| place.is_some_and(|place| self.plan.places(part).contains(&place));
        let arrival = self.plan.places(Part::Arrival);
        let has_begun = |place: usize| !arrival.is_empty() && place > arrival.start;
        let is_departing = is_in(Part::Departure) && !self.joined_direct;
        let is_on_procedure = is_departing || place.is_some_and(has_begun);
        (reach.with_approach && is_in(Part::Approach))
            || (reach.with_procedures && is_on_procedure)
            || self.is_near_airport(here, reach)
    }

    fn is_near_airport(&self, here: LatLon, reach: &PhaseReach) -> bool {
        let is_within =
            |at: Option<LatLon>, nm: f64| at.is_some_and(|at| here.distance_nm(at) <= nm);
        let legs = self.plan.legs();
        let outside = self.active.as_ref().map(|active| &active.leg);
        let outside = outside.filter(|leg| self.active_place().is_none() && is_airport(leg));
        // An airport that the plan begins with is that of departure, which has its own distance.
        let mut others = legs.iter().skip(1).filter(|leg| is_airport(leg));
        is_within(self.departure_airport(), reach.departure_nm)
            || is_within(
                outside.map_or_else(|| self.destination_airport(), PlanLeg::known_end),
                reach.destination_nm,
            )
            || (reach.airports == TerminalAirports::Every
                && (is_within(self.destination_airport(), reach.destination_nm)
                    || others.any(|leg| is_within(leg.known_end(), reach.destination_nm))))
    }

    fn departure_airport(&self) -> Option<LatLon> {
        let first = self.plan.legs().first().filter(|leg| is_airport(leg));
        let end = self.plan.origin().map(|end| end.airport.at);
        end.or_else(|| first?.known_end())
    }

    fn destination_airport(&self) -> Option<LatLon> {
        if let Some(end) = self.plan.destination() {
            return Some(end.airport.at);
        }
        let legs = self.plan.legs();
        // An airport that others follow is that of departure where the plan begins with it.
        let is_behind = |place: usize| place > 0 || legs.len() == 1;
        let mut landing = legs.iter().enumerate().rev();
        // An approach ends at its missed approach point, beside the airport.
        let last = landing.find(|(place, leg)| {
            let is_landing = leg.part() == Part::Approach && !leg.is_missed();
            is_landing || (is_behind(*place) && is_airport(leg))
        });
        last?.1.known_end()
    }

    /// The turn behind the end of the active leg, before which no corner is cut.
    fn turn_behind(&self, flown: &Flown, moving: &Moving) -> Option<TurnAhead> {
        let next = self.goes_on_to()?;
        if flown.row().open || flown.row().next.turning.is_some() || next.is_hold() {
            return None;
        }
        let pair = Pair {
            leg: next.leg(),
            next: None,
        };
        let begin = &flown.row().next;
        let line = Flown::take_up(pair, begin, &moving.pace).ok()??;
        let first = line.row().segments.first()?;
        let turn = turn_of(first, flown.to_go_nm(moving.at), moving)?;
        Some(TurnAhead {
            change_deg: change_deg(&next, begin, first).unwrap_or(turn.by_deg),
            ..turn
        })
    }
}

/// The leg leads to an airport.
fn is_airport(leg: &PlanLeg) -> bool {
    let point = leg.point();
    point.is_some_and(|point| point.kind == PointKind::Airport)
}

/// How far the course changes from `begin` to that of the line of `next`, whose first piece is the
/// turn `first`. None where that turn is all of the change: onto a leg without a line of its own,
/// and along one that is an arc and begins on the present course.
fn change_deg(next: &PlanLeg, begin: &Begin, first: &Segment) -> Option<f64> {
    let is_arc = match (next.leg().path(), first) {
        (Path::Arc { centre, .. }, Segment::Arc { centre: about, .. }) => centre == about,
        _ => false,
    };
    if is_arc || matches!(next.leg().path(), Path::Direct | Path::Heading { .. }) {
        return None;
    }
    let onto_deg = next.figures(Before::Place(begin.at)).course_deg?;
    let right_deg = wrap_180(onto_deg - begin.course_deg);
    Some(match next.leg().turn {
        // The leg says which way round, even if that is the longer one.
        Some(_) => wrap_360(first.turned_deg().signum() * right_deg),
        None => right_deg.abs(),
    })
}

/// `piece`, if it is a turn, which begins in `to_go_nm`.
fn turn_of(piece: &Segment, to_go_nm: f64, moving: &Moving) -> Option<TurnAhead> {
    let Segment::Arc {
        radius_nm,
        turn,
        sweep_deg,
        ..
    } = *piece
    else {
        return None;
    };
    // As the line is planned: nowhere in the turn is the aircraft faster over the ground.
    let kt = moving.pace.airspeed_kt + moving.pace.wind.kt;
    Some(TurnAhead {
        side: turn,
        by_deg: sweep_deg.abs(),
        change_deg: sweep_deg.abs(),
        bank_deg: turn_bank_deg(kt, radius_nm),
        to_go_nm: to_go_nm.max(0.0),
    })
}
