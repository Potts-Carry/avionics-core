// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A leg of a plan: how it is flown, what is at its fix, and the part it stands in.

use avionics_base::earth::LatLon;
use avionics_base::legs::{End, Fix, Leg, Path};
use avionics_base::memory::Ident;
use avionics_base::navdata::{FixRole, NavPoint, PointKind, ProcedureKind, ProcedureLeg};

use super::numbers::LegId;

/// The parts of a plan, in the order they are flown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Part {
    /// Where it begins: one leg, or none.
    Origin,
    /// The departure.
    Departure,
    /// What the crew has entered between the procedures.
    Enroute,
    /// The arrival.
    Arrival,
    /// The approach with its missed approach.
    Approach,
    /// Where it ends: one leg, or none. An approach leads there in its place, and the part is
    /// empty as long as one is in the plan.
    Destination,
}

impl Part {
    /// All of them, in their order.
    pub const ALL: [Self; 6] = [
        Self::Origin,
        Self::Departure,
        Self::Enroute,
        Self::Arrival,
        Self::Approach,
        Self::Destination,
    ];
}

impl From<ProcedureKind> for Part {
    fn from(kind: ProcedureKind) -> Self {
        match kind {
            ProcedureKind::Departure => Self::Departure,
            ProcedureKind::Arrival => Self::Arrival,
            ProcedureKind::Approach => Self::Approach,
        }
    }
}

/// A leg of a plan.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanLeg {
    id: LegId,
    part: Part,
    leg: Leg,
    /// What is known of the point at its fix. Name and place are those of the fix.
    point: Option<NavPoint>,
}

impl PlanLeg {
    /// Fills the places of a plan that have no leg. Nothing shows it.
    pub(crate) const SPARE: Self = {
        let at = LatLon::new(0.0, 0.0);
        let ident = Ident::EMPTY;
        Self {
            id: LegId::SPARE,
            part: Part::Origin,
            leg: Leg::track(Fix { ident, at }),
            point: None,
        }
    };

    /// Straight to `point`; the first of a plan begins there.
    pub(crate) fn to(id: LegId, part: Part, point: NavPoint) -> Self {
        let fix = Fix {
            ident: point.ident,
            at: point.at,
        };
        let leg = match part {
            Part::Origin => Leg::start(fix),
            _ => Leg::track(fix),
        };
        Self {
            id,
            part,
            leg,
            point: Some(point),
        }
    }

    /// The leg of a procedure.
    pub(crate) fn published(id: LegId, part: Part, published: &ProcedureLeg) -> Self {
        let ProcedureLeg { leg, point } = published;
        let point = leg.fix().map(|fix| {
            let known = point.clone();
            let known = known.unwrap_or_else(|| NavPoint::new(fix.ident, PointKind::Fix, fix.at));
            NavPoint {
                ident: fix.ident,
                at: fix.at,
                ..known
            }
        });
        Self {
            id,
            part,
            leg: leg.clone(),
            point,
        }
    }

    /// Its number, which it keeps wherever it stands.
    #[must_use]
    pub const fn id(&self) -> LegId {
        self.id
    }

    /// The part of the plan it is in.
    #[must_use]
    pub const fn part(&self) -> Part {
        self.part
    }

    /// How it is flown, and what ends it.
    #[must_use]
    pub const fn leg(&self) -> &Leg {
        &self.leg
    }

    /// The point at its fix. The leg ends there, begins there or goes round it.
    #[must_use]
    pub const fn point(&self) -> Option<&NavPoint> {
        self.point.as_ref()
    }

    /// The point it ends at, where it ends at one.
    #[must_use]
    pub fn ends_at(&self) -> Option<&NavPoint> {
        self.leg.ends_at().and(self.point.as_ref())
    }

    /// What its fix is for.
    #[must_use]
    pub const fn role(&self) -> FixRole {
        self.leg.role
    }

    /// The place it ends at as far as that is known before it is flown: that of its fix, or one
    /// at a known course and distance from it.
    #[must_use]
    pub fn known_end(&self) -> Option<LatLon> {
        match (self.leg.path(), self.leg.end(), self.leg.fix()) {
            (Path::Course { deg, .. }, End::Length(nm), Some(fix)) => Some(fix.at.moved(*deg, *nm)),
            _ => self.leg.ends_at().map(|fix| fix.at),
        }
    }
}
