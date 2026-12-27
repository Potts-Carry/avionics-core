// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Another plan in the place of the one that is flown.

use super::Navigation;
use crate::plan::Plan;
use crate::refusal::PlanRefusal;

impl<const LEGS: usize> Navigation<LEGS> {
    /// Takes over `plan`, with the numbers of its legs, in the place of the one there is. They
    /// have to come from other [`Numbers`](crate::Numbers) than those of this navigation. No leg
    /// is flown then until one is chosen. Its own rules stay, and `plan` has to be made by the
    /// same.
    ///
    /// # Errors
    ///
    /// There is nothing in `plan`, or a point of it was not found: see [`Plan::look_up`].
    pub fn replace(&mut self, plan: &Plan<LEGS>) -> Result<(), PlanRefusal> {
        self.can_replace(plan)?;
        self.plan.copy_from(plan);
        self.leave();
        self.revision = self.revision.next();
        Ok(())
    }

    /// Whether [`Self::replace`] would do it.
    ///
    /// # Errors
    ///
    /// Those of that.
    pub fn can_replace(&self, plan: &Plan<LEGS>) -> Result<(), PlanRefusal> {
        if plan.legs().is_empty() {
            return Err(PlanRefusal::NothingThere);
        }
        if plan.is_locked() {
            return Err(PlanRefusal::Locked);
        }
        Ok(())
    }
}
