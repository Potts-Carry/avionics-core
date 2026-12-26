// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The active leg after a change of the plan.

use avionics_base::memory::List;

use super::{ActiveLeg, Direct, Here, Navigation};
use crate::leg::{Part, PlanLeg};
use crate::numbers::LegId;
use crate::plan::ActiveRemoved;

/// Where the flight stands in a plan that is about to change.
pub(super) struct Stand<const LEGS: usize> {
    /// The leg of the plan that is flown, or the one it goes on with.
    leg: PlanLeg,
    is_active: bool,
    /// Its place.
    place: usize,
    /// The numbers of all legs, in their order.
    ids: List<LegId, LEGS>,
}

impl PlanLeg {
    /// As it is flown: `direct`, or as the plan has it.
    pub(super) fn flown(&self, direct: Option<Direct>) -> Self {
        let Some(direct) = direct else {
            return self.as_flown();
        };
        let mut leg = self.directly(direct.course_deg);
        if let Some(limit) = direct.altitude {
            leg.set_altitude(limit);
        }
        leg
    }
}

impl<const LEGS: usize> Navigation<LEGS> {
    /// None when no leg of the plan is flown or will be.
    pub(super) fn stand(&self) -> Option<Stand<LEGS>> {
        let active = self.active_place();
        let then = || self.plan.place_of(self.active.as_ref()?.then?);
        let place = active.or_else(then)?;
        let leg = self.plan.legs().get(place)?.clone();
        let mut ids = List::new();
        for leg in self.plan.legs() {
            // It has as many places as the plan.
            ids.push(leg.id()).ok()?;
        }
        Some(Stand {
            leg,
            is_active: active.is_some(),
            place,
            ids,
        })
    }

    /// The plan has changed, in which the flight stood as `was`.
    pub(super) fn follow(&mut self, was: Option<Stand<LEGS>>, here: Here) {
        let Some(active) = self.active.take() else {
            return;
        };
        let there = self.plan.place_of(active.leg.id());
        if let Some(leg) = there.and_then(|there| self.plan.legs().get(there)) {
            // It began somewhere already: what stands before it now does not move its line.
            let leg = leg.flown(active.direct);
            self.active = Some(ActiveLeg { leg, ..active });
            return;
        }
        let next = was.as_ref().and_then(|was| self.next_after(was));
        let Some(was) = was.filter(|was| was.is_active) else {
            // A point outside the plan is flown to, whatever becomes of the plan.
            let then = next.and_then(|next| self.plan.legs().get(next));
            let then = then.map(PlanLeg::id);
            self.active = Some(ActiveLeg { then, ..active });
            return;
        };
        if let Some(leg) = self.loaded_again(&was) {
            let leg = leg.flown(active.direct);
            self.active = Some(ActiveLeg { leg, ..active });
            return;
        }
        let is_direct = self.plan.rules().active_removed == ActiveRemoved::DirectToIt;
        let is_flown = is_direct && active.leg.ends_at().is_some();
        if is_flown && !self.plan.legs().is_empty() {
            let then = next.and_then(|next| self.plan.legs().get(next));
            let direct = active.direct.unwrap_or_default();
            self.active = Some(ActiveLeg {
                leg: active.leg.flown(Some(direct)),
                // One that was flown direct to already goes on along its line.
                from: active.direct.map_or(here.at, |_| active.from),
                direct: Some(direct),
                then: then.map(PlanLeg::id),
            });
        } else if let Some(next) = next {
            self.fly(next, here.at);
        }
    }

    /// A new leg to the same point in the same part.
    fn loaded_again(&self, was: &Stand<LEGS>) -> Option<&PlanLeg> {
        let mut legs = self.plan.part(was.leg.part()).iter();
        legs.find(|leg| leg.ends_as(&was.leg) && !was.ids.contains(&leg.id()))
    }

    /// The place at which the plan goes on: that of the leg `was` stood at, if it is still there,
    /// or else the first behind all those that lay behind already.
    fn next_after(&self, was: &Stand<LEGS>) -> Option<usize> {
        if let Some(place) = self.plan.place_of(was.leg.id()) {
            return Some(place);
        }
        let behind = was.ids.get(..was.place)?;
        let mut legs = self.plan.legs().iter();
        let last = legs.rposition(|leg| behind.contains(&leg.id()));
        let from = last.map_or(0, |last| last.saturating_add(1));
        let mut legs = self.plan.legs().iter().enumerate().skip(from);
        let next = legs.find(|(_, leg)| leg.part() != Part::Origin);
        next.map(|(place, _)| place)
    }
}
