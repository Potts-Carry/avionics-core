// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A plan with a point that was not found, commands about airways, and another plan.

use super::*;
use crate::{Direct, Part, PlanLeg};

#[test]
fn a_plan_with_a_locked_point_is_not_activated() {
    let mut flown = small();
    activate(&mut flown, 1, NOWHERE);
    let direct = Direct::default();
    let two = id(&flown, 2);
    let found = flown.change(NOWHERE, |plan, _| plan.look_up(two, None));
    assert_eq!(found, Ok(()));
    // What is flown goes on.
    assert_eq!(flown.active_place(), Some(1));
    let one = id(&flown, 1);
    for command in [
        PlanCommand::Activate(id(&flown, 3)),
        PlanCommand::DirectTo { leg: one, direct },
    ] {
        assert_eq!(can(&flown, &command, &at(0.0)), Err(PlanRefusal::Locked));
    }
    // Direct to a point of it does not lead into it.
    let command = PlanCommand::DirectToPoint {
        point: fix("ONE", 1.0),
        direct,
    };
    let _done = carry_out(&mut flown, &command, &at(0.0)).unwrap();
    assert!(flown.active().is_some() && flown.active_place().is_none());
    let cancel = PlanCommand::CancelDirect;
    assert_eq!(can(&flown, &cancel, &at(0.0)), Err(PlanRefusal::Locked));
    let found = flown.change(NOWHERE, |plan, _| plan.look_up(two, Some(fix("TWO", 2.0))));
    assert_eq!(found, Ok(()));
    let _done = carry_out(&mut flown, &cancel, &at(0.5)).unwrap();
    assert_eq!(flown.active_place(), Some(1));
}

#[test]
fn an_airway_goes_out_by_command_and_the_flight_goes_on() {
    let mut flown = small();
    let one = id(&flown, 1);
    let points = [fix("ONE", 1.0), fix("A", 1.2), fix("B", 1.4)];
    let route = points[0].ident;
    flown
        .change(NOWHERE, |plan, numbers| {
            plan.load_airway(one, route, &points, numbers)
        })
        .unwrap();
    activate(&mut flown, 2, NOWHERE);
    let remove = PlanCommand::RemoveAirway(id(&flown, 3));
    assert_eq!(can(&flown, &remove, &NOWHERE), Ok(()));
    let done = carry_out(&mut flown, &remove, &NOWHERE).unwrap();
    assert!(done.plan_changed && done.active_changed);
    assert_eq!(flown.plan().part(Part::Enroute).len(), 2);
    assert_eq!(flown.active_place(), Some(2));
    let remove = PlanCommand::RemoveAirway(one);
    assert_eq!(can(&flown, &remove, &NOWHERE), Err(PlanRefusal::NoAirway));
}

#[test]
fn another_plan_takes_the_place_of_the_one_that_is_flown() {
    let mut flown = small();
    activate(&mut flown, 1, NOWHERE);
    let numbers = &mut Numbers::of(UnitNumber::new(1).unwrap());
    let mut plan = crate::Plan::new(RULES);
    let refuses = |flown: &mut Small, plan: &crate::Plan<12>, why| {
        let before = flown.clone();
        assert_eq!(flown.can_replace(plan), Err(why));
        assert_eq!(flown.replace(plan), Err(why));
        assert!(*flown == before);
    };
    refuses(&mut flown, &plan, PlanRefusal::NothingThere);
    for (name, lat_deg) in [("A", 1.0), ("B", 2.0)] {
        plan.add(fix(name, lat_deg), numbers).unwrap();
    }
    let first = plan.legs()[0].id();
    plan.look_up(first, None).unwrap();
    refuses(&mut flown, &plan, PlanRefusal::Locked);
    plan.look_up(first, Some(fix("A", 1.0))).unwrap();
    let revision = flown.revision();
    flown.replace(&plan).unwrap();
    assert_eq!(*flown.plan(), plan);
    assert!(flown.active().is_none());
    assert_ne!(flown.revision(), revision);
    activate(&mut flown, 1, NOWHERE);
    // One with ends and procedures.
    plan.set_origin(Some(airport("AAAA", 0.0)), numbers)
        .unwrap();
    plan.set_destination(Some(airport("BBBB", 4.0)), numbers)
        .unwrap();
    for (kind, at, ident, lat_deg) in [
        (ProcedureKind::Departure, "AAAA", "OUT", 0.5),
        (ProcedureKind::Arrival, "BBBB", "IN", 3.0),
        (ProcedureKind::Approach, "BBBB", "IAF", 3.5),
    ] {
        let legs = [leg(ident, lat_deg)];
        plan.load(procedure(kind, at, ident), &legs, numbers)
            .unwrap();
    }
    flown.replace(&plan).unwrap();
    assert_eq!(*flown.plan(), plan);
}

#[test]
fn a_plan_comes_with_the_airport_its_approach_stands_for() {
    let rules = PlanRules {
        procedure_airport: crate::ProcedureAirport::ApproachStandsForLast,
        ..RULES
    };
    let numbers = &mut Numbers::of(UnitNumber::new(1).unwrap());
    let mut plan = crate::Plan::new(rules);
    plan.add(fix("A", 1.0), numbers).unwrap();
    plan.add(airport("BBBB", 4.0).airport, numbers).unwrap();
    let approach = procedure(ProcedureKind::Approach, "BBBB", "KEY");
    plan.load(approach, &[leg("IAF", 3.5)], numbers).unwrap();
    assert!(plan.stood_for().is_some());
    let mut flown = Small::new(rules, UnitNumber::ONLY);
    flown.replace(&plan).unwrap();
    assert_eq!(*flown.plan(), plan);
}

#[test]
fn a_plan_is_not_activated_while_an_approach_stands_for_a_locked_airport() {
    let rules = PlanRules {
        procedure_airport: crate::ProcedureAirport::ApproachStandsForLast,
        ..RULES
    };
    let numbers = &mut Numbers::of(UnitNumber::new(1).unwrap());
    let mut plan = crate::Plan::new(rules);
    plan.add(fix("A", 1.0), numbers).unwrap();
    plan.add(airport("BBBB", 4.0).airport, numbers).unwrap();
    let mut flown = Small::new(rules, UnitNumber::ONLY);
    flown.replace(&plan).unwrap();
    let last = id(&flown, 1);
    let approach = procedure(ProcedureKind::Approach, "BBBB", "KEY");
    flown
        .change(NOWHERE, |plan, numbers| {
            plan.look_up(last, None)?;
            plan.load(approach, &[leg("IAF", 3.5)], numbers)
        })
        .unwrap();
    assert!(flown.plan().stood_for().is_some_and(PlanLeg::is_locked));
    assert!(flown.plan().is_locked());
    let first = PlanCommand::Activate(id(&flown, 0));
    assert_eq!(can(&flown, &first, &at(0.0)), Err(PlanRefusal::Locked));
    let other = Small::new(rules, UnitNumber::ONLY);
    assert_eq!(other.can_replace(flown.plan()), Err(PlanRefusal::Locked));
    // Entered again as the database has it, that one counts: the other does not come back.
    flown
        .change(NOWHERE, |plan, numbers| {
            plan.add(airport("BBBB", 4.0).airport, numbers)
        })
        .unwrap();
    assert!(!flown.plan().is_locked());
    assert_eq!(can(&flown, &first, &at(0.0)), Ok(()));
}
