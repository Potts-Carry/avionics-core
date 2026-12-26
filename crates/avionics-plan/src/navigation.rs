// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A plan that is flown: which of its legs is the active one, and what is still ahead.

#[cfg(test)]
mod tests;

use avionics_base::command::{Decide, Decided};
use avionics_base::earth::LatLon;
use avionics_base::legs::Path;

use super::figures::{Distance, LegFigures};
use super::leg::{Part, PlanLeg};
use super::numbers::{LegId, Numbers, UnitNumber};
use super::plan::{Plan, PlanRules};
use super::refusal::PlanRefusal;

/// The leg that is flown.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveLeg {
    leg: PlanLeg,
    from: Option<LatLon>,
}

impl ActiveLeg {
    /// The leg as it is flown. It has the number of the one in the plan.
    #[must_use]
    pub const fn leg(&self) -> &PlanLeg {
        &self.leg
    }

    /// Where it begins. None where that follows from the leg alone, or was not known when it
    /// became active.
    #[must_use]
    pub const fn from(&self) -> Option<LatLon> {
        self.from
    }
}

/// Where a leg stands to the active one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Progress {
    /// It is behind: flown, or left out.
    Behind,
    /// It is the active one.
    Active,
    /// It is the one that follows the active one.
    Next,
    /// It comes later.
    Ahead,
}

/// What a navigator is told with each command.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Here {
    /// Where the aircraft is, while that is known.
    pub at: Option<LatLon>,
}

/// What the crew can ask of a plan that is flown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlanCommand {
    /// Flies this leg of the plan, whichever is flown now.
    Activate(LegId),
}

/// A change that was decided.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlanChange {
    /// The leg at this place becomes the active one.
    Fly {
        /// The place in the plan.
        place: usize,
        /// Where the aircraft is.
        here: Option<LatLon>,
    },
}

/// A plan and the leg of it that is flown.
///
/// The active leg is known by its number. It stays the active one when others come or go before
/// it. When a change takes it out itself, the leg that comes to its place is flown.
///
/// It gives the numbers of its legs. Each navigation of a unit, and each of another unit that
/// shares the plan, needs a [`UnitNumber`] of its own, so that no two legs have one number.
#[derive(Debug, Clone, PartialEq)]
pub struct Navigation<const LEGS: usize> {
    plan: Plan<LEGS>,
    numbers: Numbers,
    active: Option<ActiveLeg>,
}

impl<const LEGS: usize> Navigation<LEGS> {
    /// Without legs, for a plan that is worked by `rules`. It is as large as its [`Plan`]: make it in a static, or behind a pointer.
    #[must_use]
    pub const fn new(rules: PlanRules, unit: UnitNumber) -> Self {
        Self {
            plan: Plan::new(rules),
            numbers: Numbers::of(unit),
            active: None,
        }
    }

    /// The plan.
    #[must_use]
    pub const fn plan(&self) -> &Plan<LEGS> {
        &self.plan
    }

    /// Lets `change` work on the plan with the numbers for new legs, and finds the active leg
    /// again. When it is gone, the one at its place is flown, from `here` where nothing before it
    /// tells where it begins.
    ///
    /// # Errors
    ///
    /// Those of `change`.
    pub fn change<T>(
        &mut self,
        here: Here,
        change: impl FnOnce(&mut Plan<LEGS>, &mut Numbers) -> Result<T, PlanRefusal>,
    ) -> Result<T, PlanRefusal> {
        let was_at = self.active_place();
        let done = change(&mut self.plan, &mut self.numbers);
        // Also after a refusal: something may have been done before it.
        self.follow(was_at, here);
        done
    }

    /// The leg that is flown.
    #[must_use]
    pub const fn active(&self) -> Option<&ActiveLeg> {
        self.active.as_ref()
    }

    /// The place of the active leg in the plan.
    #[must_use]
    pub fn active_place(&self) -> Option<usize> {
        self.plan.place_of(self.active.as_ref()?.leg.id())
    }

    /// The place of the leg that follows the active one. One that ends where the active one does
    /// leads nowhere and is passed over, unless it is a hold.
    #[must_use]
    pub fn next_place(&self) -> Option<usize> {
        let active = self.active_place()?;
        let end = self.active.as_ref()?.leg.ends_at();
        let is_new = |leg: &PlanLeg| {
            let is_hold = matches!(leg.leg().path(), Path::Hold { .. });
            let ends = end.zip(leg.ends_at());
            is_hold || ends.is_none_or(|(a, b)| a.ident != b.ident || a.at != b.at)
        };
        let mut behind = self.plan.legs().iter().enumerate();
        let next = behind.find(|(place, leg)| *place > active && is_new(leg));
        next.map(|(place, _)| place)
    }

    /// Where the leg at `place` stands. None when no leg is active, or the plan has no such
    /// place.
    #[must_use]
    pub fn progress(&self, place: usize) -> Option<Progress> {
        let active = self.active_place()?;
        self.plan.legs().get(place)?;
        Some(if place < active {
            Progress::Behind
        } else if place == active {
            Progress::Active
        } else if self.next_place() == Some(place) {
            Progress::Next
        } else {
            Progress::Ahead
        })
    }

    /// Straight from `here` to the end of the active leg. A gap where one of them is not known.
    /// None when no leg is active.
    #[must_use]
    pub fn to_active(&self, here: Here) -> Option<LegFigures> {
        let end = self.active.as_ref()?.leg.known_end();
        Some(Distance::straight(here.at, end))
    }

    /// The way from `here` to the end of the leg at `place`: straight to the end of the active
    /// one, and along the plan from there. None for a leg behind, whose way is flown already.
    #[must_use]
    pub fn distance_to(&self, place: usize, here: Here) -> Option<Distance> {
        let active = self.active_place()?;
        if place < active || place >= self.plan.legs().len() {
            return None;
        }
        let behind = active.saturating_add(1);
        let later = self.plan.figures().skip(behind);
        let later = later.take(place.saturating_sub(active));
        Some(Distance::along(
            self.to_active(here).into_iter().chain(later),
        ))
    }

    /// The way that is left to the landing, or to the end of the plan once the missed approach is
    /// flown. None when no leg is active.
    #[must_use]
    pub fn remaining(&self, here: Here) -> Option<Distance> {
        let active = self.active_place()?;
        let landing = Some(self.plan.to_landing().end).filter(|end| *end > active);
        let end = landing.unwrap_or(self.plan.legs().len());
        self.distance_to(end.checked_sub(1)?, here)
    }

    /// The plan has changed: finds the active leg again, which `was_at` this place, or flies the
    /// one that is there now.
    fn follow(&mut self, was_at: Option<usize>, here: Here) {
        let Some(old) = self.active.take() else {
            return;
        };
        let there = self.plan.place_of(old.leg.id());
        let leg = there.and_then(|there| self.plan.legs().get(there));
        match (leg.map(PlanLeg::as_flown), was_at) {
            // It began somewhere already: what stands before it now does not move its line.
            (Some(leg), _) => self.active = Some(ActiveLeg { leg, ..old }),
            (None, Some(place)) => self.fly(place, here.at),
            (None, None) => {}
        }
    }

    /// Flies the leg at `place`, or none where the plan has none.
    fn fly(&mut self, place: usize, here: Option<LatLon>) {
        let legs = self.plan.legs();
        let Some(leg) = legs.get(place).map(PlanLeg::as_flown) else {
            return;
        };
        let before = place.checked_sub(1).and_then(|before| legs.get(before));
        let from = match leg.leg().path() {
            Path::Track | Path::Arc { .. } => before.and_then(PlanLeg::known_end).or(here),
            Path::Direct => here,
            _ => None,
        };
        self.active = Some(ActiveLeg { leg, from });
    }
}

impl<const LEGS: usize> Decide for Navigation<LEGS> {
    type Command = PlanCommand;
    type Given<'g> = Here;
    type Change<'a> = PlanChange;
    type Outcome = ();
    type Refusal = PlanRefusal;

    fn decide<'a>(
        &self,
        command: &'a PlanCommand,
        given: &'a Here,
    ) -> Result<PlanChange, PlanRefusal> {
        match command {
            PlanCommand::Activate(id) => {
                let place = self.plan.place_of(*id).ok_or(PlanRefusal::NoSuchLeg)?;
                if self.plan.places(Part::Origin).contains(&place) {
                    return Err(PlanRefusal::BeginsThere);
                }
                Ok(PlanChange::Fly {
                    place,
                    here: given.at,
                })
            }
        }
    }

    fn make(&mut self, change: Decided<PlanChange>) {
        match change.into_change() {
            PlanChange::Fly { place, here } => self.fly(place, here),
        }
    }
}
