// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Altitudes that the crew sets at the legs of a plan.

use super::Plan;
use crate::altitude::CrewAltitude;
use crate::leg::Part;
use crate::numbers::LegId;
use crate::refusal::PlanRefusal;

impl<const LEGS: usize> Plan<LEGS> {
    /// Sets an altitude of the crew at the leg `id`, takes away the one that counts there, or lets
    /// the published one count again. Any leg but that of the origin can have one.
    ///
    /// It goes where the leg goes, and away with it: a procedure that is loaded again has the
    /// published ones. When the plan is turned round all of them go, for a climb is a descent then.
    /// That is assumed, and so is that a procedure does not count as changed by an altitude.
    ///
    /// # Errors
    ///
    /// The plan has no such leg or begins with it, or a figure is no number.
    pub fn set_altitude(&mut self, id: LegId, altitude: CrewAltitude) -> Result<(), PlanRefusal> {
        let place = self.check_altitude(id, altitude)?;
        self.put_altitude(place, altitude);
        Ok(())
    }

    /// The place of the leg that can have that altitude.
    pub(crate) fn check_altitude(
        &self,
        id: LegId,
        altitude: CrewAltitude,
    ) -> Result<usize, PlanRefusal> {
        let place = self.place_of(id).ok_or(PlanRefusal::NoSuchLeg)?;
        if self.places(Part::Origin).contains(&place) {
            return Err(PlanRefusal::BeginsThere);
        }
        if !altitude.is_sound() {
            return Err(PlanRefusal::NotSound);
        }
        Ok(place)
    }

    /// Gives it to the leg at `place`.
    pub(crate) fn put_altitude(&mut self, place: usize, altitude: CrewAltitude) {
        let Some(leg) = self.legs.get_mut(place) else {
            return;
        };
        leg.set_altitude(altitude);
        // The leg to the destination is made anew when a procedure comes or goes.
        let id = leg.id();
        if let Some(end) = self.destination.as_mut().filter(|end| end.id == id) {
            end.altitude = altitude;
        }
    }
}
