// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Courses and distances of the legs as they lie in a plan, whoever flies it.

use avionics_base::earth::{LatLon, METRES_PER_NM, wrap_360};
use avionics_base::legs::{End, Path, Side};

use super::leg::PlanLeg;

/// Two places closer to each other than this are one, nautical miles: a metre.
pub(crate) const SAME_NM: f64 = 1.0 / METRES_PER_NM;

/// Course and distance of a leg as it lies in a plan.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LegFigures {
    /// Its true course where it begins, or its true heading, degrees. None where it follows
    /// from a place that is not known, and where there is no way to go.
    pub course_deg: Option<f64>,
    /// Its length, nautical miles. None where it cannot be reckoned: the plan begins with it,
    /// it begins or ends at no known place, or it goes round.
    pub nm: Option<f64>,
    /// There is a way to fly whose length cannot be reckoned. Sums leave it out.
    pub is_gap: bool,
}

/// The way along several legs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Distance {
    /// All of it that can be reckoned, nautical miles. The rounds of holds are not in it.
    pub nm: f64,
    /// There is no gap in it.
    pub is_whole: bool,
}

impl Distance {
    /// No way.
    const NONE: Self = Self {
        nm: 0.0,
        is_whole: true,
    };

    /// Straight from `here` to `to`, as far as both are known.
    pub(crate) fn straight(here: Option<LatLon>, to: Option<LatLon>) -> LegFigures {
        let ends = here.zip(to);
        let nm = ends.map(|(from, to)| from.distance_nm(to));
        let apart = ends.filter(|_| nm.is_some_and(|nm| nm > SAME_NM));
        LegFigures {
            course_deg: apart.map(|(from, to)| from.course_deg(to)),
            nm,
            is_gap: nm.is_none(),
        }
    }

    pub(crate) fn along(legs: impl Iterator<Item = LegFigures>) -> Self {
        legs.fold(Self::NONE, |way, leg| Self {
            nm: way.nm + leg.nm.unwrap_or(0.0),
            is_whole: way.is_whole && !leg.is_gap,
        })
    }
}

/// What lies before a leg.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Before {
    /// Nothing: the plan begins with it.
    Nothing,
    /// A leg that ends here.
    Place(LatLon),
    /// A leg whose end is not known.
    Unknown,
}

impl Before {
    /// What lies before the leg behind `leg`.
    pub(crate) fn behind(leg: &PlanLeg) -> Self {
        leg.known_end().map_or(Self::Unknown, Self::Place)
    }
}

/// The figures of `legs` in a row behind what lies `before` them.
pub(crate) fn along_row(legs: &[PlanLeg], mut before: Before) -> impl Iterator<Item = LegFigures> {
    legs.iter().map(move |leg| {
        let figures = leg.figures(before);
        before = Before::behind(leg);
        figures
    })
}

impl PlanLeg {
    /// Its figures behind what lies `before`.
    pub(crate) fn figures(&self, before: Before) -> LegFigures {
        let from = match before {
            Before::Place(from) => Some(from),
            Before::Nothing | Before::Unknown => None,
        };
        let ends = from.zip(self.known_end());
        let straight_nm = ends.map(|(from, to)| from.distance_nm(to));
        let (course_deg, nm) = match *self.leg().path() {
            Path::Start | Path::Track | Path::Direct => {
                let apart = ends.filter(|_| straight_nm.is_some_and(|nm| nm > SAME_NM));
                (apart.map(|(from, to)| from.course_deg(to)), straight_nm)
            }
            Path::Course { deg, .. } => match *self.leg().end() {
                End::Length(nm) => (Some(deg), Some(nm)),
                _ => (Some(deg), straight_nm),
            },
            Path::Heading { deg } => (Some(deg), None),
            Path::Arc { centre, turn, .. } => {
                let along = ends.map(|(from, to)| along(centre, turn, [from, to]));
                let course = along.filter(|(_, nm)| *nm > SAME_NM);
                (course.map(|(course, _)| course), along.map(|(_, nm)| nm))
            }
            Path::Hold { inbound_deg, .. } => (Some(inbound_deg), None),
            Path::Reversal { .. } => (None, None),
        };
        // Nothing is flown to the first place of a plan, nor to a hold that begins at its fix.
        let is_there = match self.leg().path() {
            Path::Hold { .. } => straight_nm.is_some_and(|nm| nm <= SAME_NM),
            _ => before == Before::Nothing && self.known_end().is_some(),
        };
        LegFigures {
            course_deg,
            nm,
            is_gap: nm.is_none() && !is_there,
        }
    }
}

/// The true course an arc begins on, and its length. One that ends where it begins has none: a
/// rounding error just below zero must not make a whole circle of it.
fn along(centre: LatLon, turn: Side, [from, to]: [LatLon; 2]) -> (f64, f64) {
    let radius_nm = centre.distance_nm(to);
    let round_deg = wrap_360(turn.sign() * (centre.course_deg(to) - centre.course_deg(from)));
    let left_nm = radius_nm * (360.0 - round_deg).to_radians();
    let nm = if left_nm <= SAME_NM {
        0.0
    } else {
        radius_nm * round_deg.to_radians()
    };
    let tangent_deg = wrap_360(from.course_deg(centre) - turn.sign() * 90.0);
    (tangent_deg, nm)
}
