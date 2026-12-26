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
    /// A procedure in the plan belongs to the airport or the runway that would go. For the
    /// destination it is assumed that this is refused.
    HasProcedure,
    /// There is no departure to stand before.
    NoDeparture,
    /// The procedure has no legs.
    NoLegs,
    /// The plan has no such leg, or not any more.
    NoSuchLeg,
    /// The plan begins with that leg: nothing is flown to it.
    BeginsThere,
    /// A place is not on the Earth, or a leg lacks what it is flown by.
    NotSound,
}
