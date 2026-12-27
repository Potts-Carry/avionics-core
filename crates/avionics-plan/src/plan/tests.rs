// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::format;
use std::vec::Vec;

use avionics_base::earth::LatLon;
use avionics_base::legs::{Fix, Leg, Length, Side};
use avionics_base::memory::{Ident, Name};
use avionics_base::navdata::{
    ApproachGuidance, FixRole, NavPoint, PointKind, ProcedureKind, ProcedureLeg,
};

use crate::{
    ActiveRemoved, DestinationLeg, Inverting, LegId, MissedApproach, PlanRules, ProcedureAirport,
    TurnedAirway, UnitNumber,
};
use crate::{EndRunway, LoadedProcedure, Numbers, Part, Plan, PlanEnd, PlanLeg, PlanRefusal};

mod after;
mod airway;
mod along;
mod altitudes;
mod distances;
mod limits;
mod look_up;
mod order;
mod row;
mod stands_for;
mod stored;
mod turn;

type Small = Plan<12>;

pub(crate) const RULES: PlanRules = PlanRules {
    destination: DestinationLeg::GivesWay,
    active_removed: ActiveRemoved::NextLeg,
    inverting: Inverting::NoProcedure,
    turned_airway: TurnedAirway::StaysTogether,
    procedure_airport: ProcedureAirport::AtTheEnd,
    missed_approach: MissedApproach::GoesWithIt,
};

pub(crate) fn numbers() -> Numbers {
    Numbers::of(UnitNumber::ONLY)
}

pub(crate) fn point(ident: &str, kind: PointKind, lat_deg: f64, lon_deg: f64) -> NavPoint {
    NavPoint::new(
        Ident::new(ident).unwrap(),
        kind,
        LatLon::new(lat_deg, lon_deg),
    )
}

pub(crate) fn fix(ident: &str, lat_deg: f64) -> NavPoint {
    point(ident, PointKind::Fix, lat_deg, 0.0)
}

pub(crate) fn airport(ident: &str, lat_deg: f64) -> PlanEnd {
    PlanEnd::at(point(ident, PointKind::Airport, lat_deg, 0.0))
}

pub(crate) fn runway(ident: &str, lat_deg: f64) -> EndRunway {
    EndRunway {
        ident: Ident::new(ident).unwrap(),
        threshold: LatLon::new(lat_deg, 0.0),
        course_deg: 0.0,
        elevation_ft: 80.0,
    }
}

pub(crate) fn procedure(kind: ProcedureKind, airport: &str, key: &str) -> LoadedProcedure {
    LoadedProcedure {
        airport: Ident::new(airport).unwrap(),
        key: Name::new(key).unwrap(),
        title: Name::new(key).unwrap(),
        kind,
        guidance: ApproachGuidance::Lpv,
        transition: None,
        runway: None,
        is_changed: false,
    }
}

pub(crate) fn leg(ident: &str, lat_deg: f64) -> ProcedureLeg {
    ProcedureLeg::to(fix(ident, lat_deg), FixRole::Enroute)
}

/// Straight in from the south, over the runway, and a hold behind it.
pub(crate) fn approach_legs() -> Vec<ProcedureLeg> {
    let hold_fix = fix("HOLDS", 4.3);
    let mut hold = Leg::hold(
        Fix {
            ident: hold_fix.ident,
            at: hold_fix.at,
        },
        0.0,
        Side::Right,
        Length::Time(60.0),
    );
    hold.role = FixRole::Missed;
    std::vec![
        ProcedureLeg::to(fix("IAFIX", 3.7), FixRole::Initial),
        ProcedureLeg::to(fix("FAFIX", 3.9), FixRole::Final),
        ProcedureLeg::to(fix("RW36", 4.0), FixRole::MissedApproachPoint),
        ProcedureLeg::to(fix("HOLDS", 4.3), FixRole::Missed),
        ProcedureLeg {
            leg: hold,
            point: Some(hold_fix),
        },
    ]
}

/// From AAAA at the equator over two points to BBBB four degrees north of it.
fn small(numbers: &mut Numbers) -> Small {
    small_by(RULES, numbers)
}

fn small_by(rules: PlanRules, numbers: &mut Numbers) -> Small {
    let mut plan = Small::new(rules);
    plan.set_origin(Some(airport("AAAA", 0.0)), numbers)
        .unwrap();
    plan.set_destination(Some(airport("BBBB", 4.0)), numbers)
        .unwrap();
    plan.add(fix("ONE", 1.0), numbers).unwrap();
    plan.add(fix("TWO", 2.0), numbers).unwrap();
    plan
}

pub(crate) fn idents<const LEGS: usize>(plan: &Plan<LEGS>) -> Vec<&str> {
    let ident = |leg: &'_ PlanLeg| leg.point().map(|point| point.ident);
    assert!(plan.legs().iter().all(|leg| ident(leg).is_some()));
    let points = plan.legs().iter().filter_map(PlanLeg::point);
    points.map(|point| &*point.ident).collect()
}

fn ids(legs: &[PlanLeg]) -> Vec<LegId> {
    legs.iter().map(PlanLeg::id).collect()
}

#[test]
fn an_empty_plan_has_all_its_parts() {
    let plan = Small::new(RULES);
    for part in Part::ALL {
        assert!(plan.part(part).is_empty());
        assert_eq!(plan.places(part), 0..0);
    }
    assert!(plan.legs().is_empty() && plan.origin().is_none() && plan.destination().is_none());
    assert_eq!(plan.figures().count(), 0);
    assert_eq!(plan.distance(plan.to_landing()).nm, 0.0);
}

#[test]
fn an_empty_part_lies_where_its_legs_would_come() {
    let plan = small(&mut numbers());
    assert_eq!(plan.places(Part::Origin), 0..1);
    assert_eq!(plan.places(Part::Departure), 1..1);
    assert_eq!(plan.places(Part::Enroute), 1..3);
    assert_eq!(plan.places(Part::Arrival), 3..3);
    assert_eq!(plan.places(Part::Approach), 4..4);
    assert_eq!(plan.places(Part::Destination), 3..4);
}

#[test]
fn the_parts_stand_in_the_order_they_are_flown_whatever_comes_first() {
    let numbers = &mut numbers();
    let mut plan = Small::new(RULES);
    plan.add(fix("ONE", 1.0), numbers).unwrap();
    plan.set_destination(Some(airport("BBBB", 4.0)), numbers)
        .unwrap();
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    plan.load(approach, &approach_legs(), numbers).unwrap();
    let arrival = procedure(ProcedureKind::Arrival, "BBBB", "IN1");
    plan.load(arrival, &[leg("INA", 3.0), leg("INB", 3.5)], numbers)
        .unwrap();
    plan.set_origin(Some(airport("AAAA", 0.0)), numbers)
        .unwrap();
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    plan.load(departure, &[leg("OUTA", 0.2), leg("OUTB", 0.5)], numbers)
        .unwrap();
    plan.add(fix("TWO", 2.0), numbers).unwrap();
    let all = [
        "AAAA", "OUTA", "OUTB", "ONE", "TWO", "INA", "INB", "IAFIX", "FAFIX", "RW36", "HOLDS",
        "HOLDS",
    ];
    assert_eq!(idents(&plan), all);
    assert_eq!(plan.part(Part::Departure).len(), 2);
    assert_eq!(plan.part(Part::Enroute).len(), 2);
    assert_eq!(plan.procedure(ProcedureKind::Arrival), Some(&arrival));
    let given = ids(plan.legs());
    for (at, id) in given.iter().enumerate() {
        assert_eq!(plan.place_of(*id), Some(at), "a number is given twice");
    }
}

#[test]
fn an_approach_stands_in_the_place_of_the_leg_to_the_destination() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    plan.load(approach, &approach_legs(), numbers).unwrap();
    assert!(plan.part(Part::Destination).is_empty());
    assert_eq!(plan.destination(), Some(&airport("BBBB", 4.0)));
    // Another runway changes what is told of the end, and brings no leg back.
    let end = PlanEnd {
        runway: Some(runway("36", 3.99)),
        ..airport("BBBB", 4.0)
    };
    plan.set_destination(Some(end.clone()), numbers).unwrap();
    assert_eq!(plan.destination(), Some(&end));
    assert!(plan.part(Part::Destination).is_empty());
}

#[test]
fn a_procedure_takes_the_place_of_the_one_of_its_kind() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let first = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    plan.load(first, &[leg("OUTA", 0.2), leg("OUTB", 0.5)], numbers)
        .unwrap();
    let gone = ids(plan.part(Part::Departure));
    let stay = ids(plan.part(Part::Enroute));
    let second = procedure(ProcedureKind::Departure, "AAAA", "OUT2");
    plan.load(second, &[leg("OUTA", 0.2)], numbers).unwrap();
    assert_eq!(idents(&plan), ["AAAA", "OUTA", "ONE", "TWO", "BBBB"]);
    assert_eq!(plan.procedure(ProcedureKind::Departure), Some(&second));
    assert_eq!(ids(plan.part(Part::Enroute)), stay);
    for id in gone {
        assert_eq!(
            plan.place_of(id),
            None,
            "a leg that was loaded again is a new one"
        );
    }
}

#[test]
fn another_runway_is_the_same_leg_and_another_airport_a_new_one() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let id = plan.legs()[0].id();
    let end = PlanEnd {
        runway: Some(runway("36", 0.01)),
        ..airport("AAAA", 0.0)
    };
    plan.set_origin(Some(end), numbers).unwrap();
    assert_eq!(plan.legs()[0].id(), id);
    let point = plan.legs()[0].point().unwrap();
    assert_eq!((&*point.ident, point.kind), ("36", PointKind::Runway));
    assert_eq!(point.at, LatLon::new(0.01, 0.0));
    plan.set_origin(Some(airport("CCCC", 0.0)), numbers)
        .unwrap();
    assert_ne!(plan.legs()[0].id(), id);
    plan.set_origin(None, numbers).unwrap();
    assert!(plan.origin().is_none());
    assert_eq!(idents(&plan), ["ONE", "TWO", "BBBB"]);
}

#[test]
fn a_cleared_plan_is_a_new_one() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    plan.load(approach, &approach_legs(), numbers).unwrap();
    plan.clear();
    assert_eq!(plan, Small::new(RULES));
}
