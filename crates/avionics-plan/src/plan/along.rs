// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Points along the way of a plan, at a distance from one of its points.

use avionics_base::earth::{LatLon, wrap_360};
use avionics_base::legs::Path;
use avionics_base::navdata::{FixRole, NavPoint, PointKind};

use super::{Plan, Slot};
use crate::figures::SAME_NM;
use crate::leg::{Part, PlanLeg};
use crate::numbers::{LegId, Numbers};
use crate::refusal::PlanRefusal;
use crate::source::{AlongWay, LegSource};

/// A new point along the way, and where its leg goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Along {
    /// Its place is that of the leg that the point lies on.
    pub(crate) slot: Slot,
    at: LatLon,
    way: AlongWay,
}

/// The straight way that ends at a point, looked at from there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WayBack {
    /// The true course back along it, degrees.
    pub(crate) deg: f64,
    /// Its length, nautical miles.
    pub(crate) nm: f64,
}

impl WayBack {
    /// From `to` to `from`.
    pub(crate) fn between(from: LatLon, to: LatLon) -> Self {
        Self {
            deg: to.course_deg(from),
            nm: from.distance_nm(to),
        }
    }

    /// A way that is flown to its end on `course_deg`, with `nm` left of it.
    pub(crate) fn on_course(course_deg: f64, nm: f64) -> Self {
        Self {
            deg: wrap_360(course_deg + 180.0),
            nm,
        }
    }
}

impl<const LEGS: usize> Plan<LEGS> {
    /// Puts a point on the way of the plan `nm` nautical miles behind the end of the leg `of`, or
    /// before it where `nm` is below zero. It has the identifier of that point, and
    /// [`LegSource::Along`] tells the distance. Once made it stays where it is.
    ///
    /// It has to lie on the leg that leads to that point or on the one behind it, and that has to
    /// be a straight one between two places. In an approach that is so up to the final fix.
    ///
    /// # Errors
    ///
    /// The plan has no such leg or it ends at no point, the point would not lie on one of the two
    /// legs or on one that is not straight, it would lie behind the final fix of an approach or be
    /// measured from it, or there is no room or no number for its leg.
    pub fn insert_along(
        &mut self,
        of: LegId,
        nm: f64,
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let along = self.along(of, nm, None, numbers)?;
        self.fill_along(along, numbers)
    }

    /// The place of the leg that a point `nm` behind the end of `of` would lie on.
    pub(crate) fn lies_on(&self, of: LegId, nm: f64) -> Result<usize, PlanRefusal> {
        let place = self.place_of(of).ok_or(PlanRefusal::NoSuchLeg)?;
        Ok(place.saturating_add(usize::from(nm > 0.0)))
    }

    /// Where the point would go. `flown` is the way that is left of the leg it lies on, where the
    /// aircraft is on that.
    pub(crate) fn along(
        &self,
        of: LegId,
        nm: f64,
        flown: Option<WayBack>,
        numbers: &Numbers,
    ) -> Result<Along, PlanRefusal> {
        let place = self.lies_on(of, nm)?;
        let measured = self.place_of(of).and_then(|place| self.legs.get(place));
        let point = measured.and_then(PlanLeg::ends_at);
        let point = point.ok_or(PlanRefusal::NoPoint)?;
        let (way, end) = self.way_back(place).ok_or(PlanRefusal::NotOnWay)?;
        let back_nm = if nm > 0.0 { way.nm - nm } else { -nm };
        let left = flown.unwrap_or(way);
        // No figure at all is refused here as well.
        let lies_on_it = back_nm > SAME_NM && back_nm + SAME_NM < left.nm;
        if !lies_on_it {
            return Err(PlanRefusal::NotOnWay);
        }
        let at = end.moved(left.deg, back_nm);
        let along = Along {
            slot: self.slot_along(place)?,
            at,
            way: AlongWay {
                of: point.ident,
                nm,
            },
        };
        self.check_final(of, place)?;
        self.check_slot(along.slot, &along.point(), numbers)?;
        Ok(along)
    }

    pub(crate) fn fill_along(
        &mut self,
        along: Along,
        numbers: &mut Numbers,
    ) -> Result<(), PlanRefusal> {
        let source = LegSource::Along(along.way);
        self.fill_from(along.slot, along.point(), source, numbers)
    }

    /// The way back along the leg at `place`, and its end. None: it is no straight one between two
    /// places.
    fn way_back(&self, place: usize) -> Option<(WayBack, LatLon)> {
        let from = self.legs.get(place.checked_sub(1)?)?.known_end()?;
        let leg = self.legs.get(place)?;
        let is_straight = matches!(leg.leg().path(), Path::Track | Path::Start);
        let to = leg.known_end().filter(|_| is_straight)?;
        Some((WayBack::between(from, to), to))
    }

    fn slot_along(&self, place: usize) -> Result<Slot, PlanRefusal> {
        let leg = self.legs.get(place).ok_or(PlanRefusal::NoSuchLeg)?;
        if leg.part() == Part::Approach && self.places(Part::Approach).start < place {
            return Ok(Slot {
                place,
                part: Part::Approach,
            });
        }
        self.slot_before(leg.id())
    }

    /// Nothing is measured from the final fix of an approach or from what follows it.
    fn check_final(&self, of: LegId, place: usize) -> Result<(), PlanRefusal> {
        let approach = self.places(Part::Approach);
        let legs = self.legs.iter().enumerate().skip(approach.start);
        let is_final =
            |leg: &PlanLeg| matches!(leg.role(), FixRole::Final | FixRole::MissedApproachPoint);
        let first = legs.into_iter().find(|(_, leg)| is_final(leg));
        let first = first.map_or(approach.end, |(first, _)| first);
        let measured = self.place_of(of).ok_or(PlanRefusal::NoSuchLeg)?;
        // One that stayed before another approach lies before its final fix.
        let is_missed = self.legs.get(place).is_some_and(PlanLeg::is_missed);
        if measured >= first || is_missed {
            return Err(PlanRefusal::PartOfApproach);
        }
        Ok(())
    }
}

impl Along {
    fn point(&self) -> NavPoint {
        NavPoint::new(self.way.of, PointKind::Fix, self.at)
    }
}
