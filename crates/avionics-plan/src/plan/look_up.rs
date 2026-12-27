// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Points that are looked up again, and those that are not found.

use avionics_base::legs::Fix;
use avionics_base::navdata::NavPoint;

use super::Plan;
use crate::leg::{Part, PlanLeg};
use crate::numbers::LegId;
use crate::refusal::PlanRefusal;
use crate::source::LegSource;

impl<const LEGS: usize> Plan<LEGS> {
    /// Tells how the point of the leg `id` was found: as the database has it now, or not at all.
    /// One that is not found stays where it was and is locked: until it is found, exchanged or
    /// taken out, no leg of the plan can be activated. For an end of the plan it is the airport,
    /// which keeps its runway. The airport that an approach [stands for](Self::stood_for) is looked
    /// up by its number too.
    ///
    /// # Errors
    ///
    /// The plan has no such leg, its point is not looked up by itself, or it is not on the Earth.
    pub fn look_up(&mut self, id: LegId, found: Option<NavPoint>) -> Result<(), PlanRefusal> {
        let place = self.place_of(id);
        let leg = match place.and_then(|place| self.legs.get_mut(place)) {
            Some(leg) => Some(leg),
            None => self.stood_for.as_mut().filter(|leg| leg.id() == id),
        };
        let leg = leg.ok_or(PlanRefusal::NoSuchLeg)?;
        let is_loose = super::edit::is_loose(leg.part());
        if !is_loose || *leg.source() != LegSource::Own {
            return Err(PlanRefusal::NotByItself);
        }
        if found.as_ref().is_some_and(|point| !point.at.is_on_earth()) {
            return Err(PlanRefusal::NotSound);
        }
        let part = leg.part();
        let end = match part {
            Part::Origin => self.origin.as_mut(),
            _ => self.destination.as_mut().filter(|end| end.id == id),
        };
        let Some(end) = end else {
            leg.find(found);
            return Ok(());
        };
        end.is_locked = found.is_none();
        if let Some(airport) = found {
            end.end.airport = airport;
        }
        self.put_end(part)
    }

    /// Whether a point in it was not found, so that no leg of it can be activated. An approach that
    /// stands for an airport does not hide that this was not found: it comes back with the end of
    /// the approach.
    #[must_use]
    pub fn is_locked(&self) -> bool {
        let mut ends = self.origin.iter().chain(&self.destination);
        ends.any(|end| end.is_locked)
            || self.legs.iter().any(PlanLeg::is_locked)
            || self.comes_back_locked()
    }
}

impl PlanLeg {
    /// It leads to its point as that was `found`, or stays as it is and is locked.
    fn find(&mut self, found: Option<NavPoint>) {
        self.set_locked(found.is_none());
        if let Some(point) = found {
            let fix = Fix {
                ident: point.ident,
                at: point.at,
            };
            self.set_point(fix, point);
        }
    }
}
