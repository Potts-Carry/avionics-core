// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why a plan is not changed.

/// Why a change of a plan is not made. The plan is as it was. The words are the deck's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlanRefusal {
    /// The plan has no room for all of it.
    Full,
    /// There is no number left for a new leg.
    NoNumber,
    /// The place before it is the same point: there would be no way between them. That this is
    /// refused is assumed.
    SamePoint,
    /// The procedure belongs to another airport than the one at that end of the plan.
    OtherAirport,
    /// A procedure in the plan belongs to the airport or the runway that would go, or leads one
    /// way only while the plan is to be turned round. For the destination it is assumed that this
    /// is refused.
    HasProcedure,
    /// There is no departure to stand before.
    NoDeparture,
    /// The procedure has no legs.
    NoLegs,
    /// The plan has no such leg, or not any more.
    NoSuchLeg,
    /// The plan begins with that leg: nothing is flown to it.
    BeginsThere,
    /// The plan ends with that leg: nothing comes behind it.
    EndsThere,
    /// The legs of an approach from its final fix to the missed approach point cannot be taken
    /// out one by one, which is assumed. Nothing can be put between those of an approach but a point
    /// along the way before its final fix.
    PartOfApproach,
    /// That part of the plan is empty already.
    NothingThere,
    /// The points of the airway do not begin where the plan enters it, or not end where the plan
    /// leaves it.
    AirwayNotJoined,
    /// The leg lies in no airway.
    NoAirway,
    /// At that distance there is no point on a straight leg beside the one it is measured from, or
    /// the aircraft has passed it.
    NotOnWay,
    /// The point is not looked up by itself: it belongs to a procedure or an airway, or lies along
    /// the way of the plan.
    NotByItself,
    /// A point of the plan was not found.
    Locked,
    /// The leg ends at no point that can be flown to.
    NoPoint,
    /// It is not known where the aircraft is.
    NoPosition,
    /// Nothing is flown direct to.
    NoDirect,
    /// No leg is flown that could be stopped, or it is stopped already.
    NothingToStop,
    /// No approach is flown that has a missed approach ahead, or it is chosen already.
    NoMissedApproach,
    /// The plan waits for nothing that the crew could end.
    NothingWaits,
    /// A place is not on the Earth, a figure is no number, or a leg lacks what it is flown by.
    NotSound,
}
