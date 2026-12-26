// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Plans that are turned round, and plans that are the same way.

use super::*;
use crate::Inverting;

const KINDS: [ProcedureKind; 3] = [
    ProcedureKind::Departure,
    ProcedureKind::Arrival,
    ProcedureKind::Approach,
];

fn by(inverting: Inverting) -> PlanRules {
    PlanRules { inverting, ..RULES }
}

fn load(plan: &mut Small, kind: ProcedureKind, numbers: &mut Numbers) {
    let (airport, legs) = match kind {
        ProcedureKind::Departure => ("AAAA", std::vec![leg("OUT", 0.5)]),
        ProcedureKind::Arrival => ("BBBB", std::vec![leg("IN", 3.5)]),
        ProcedureKind::Approach => ("BBBB", approach_legs()),
    };
    plan.load(procedure(kind, airport, "KEY"), &legs, numbers)
        .unwrap();
}

#[test]
fn a_plan_is_turned_round_with_its_numbers() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let mut there = ids(plan.legs());
    plan.invert().unwrap();
    assert_eq!(idents(&plan), ["BBBB", "TWO", "ONE", "AAAA"]);
    there.reverse();
    assert_eq!(ids(plan.legs()), there);
    assert_eq!(plan.origin(), Some(&airport("BBBB", 4.0)));
    assert_eq!(plan.destination(), Some(&airport("AAAA", 0.0)));
    assert_eq!(plan.part(Part::Enroute).len(), 2);
    // Nothing leads to its new beginning, and there is a way to its new end.
    let lengths: Vec<_> = plan.figures().map(|leg| leg.nm.is_some()).collect();
    assert_eq!(lengths, [false, true, true, true]);
    plan.invert().unwrap();
    assert_eq!(plan, small(&mut super::numbers()));
}

#[test]
fn a_runway_stays_with_its_airport() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let end = PlanEnd {
        runway: Some(runway("RW36", 3.99)),
        ..airport("BBBB", 4.0)
    };
    plan.set_destination(Some(end.clone()), numbers).unwrap();
    plan.invert().unwrap();
    assert_eq!(plan.origin(), Some(&end));
    assert_eq!(idents(&plan), ["RW36", "TWO", "ONE", "AAAA"]);
}

#[test]
fn a_row_of_points_without_ends_is_turned_round() {
    let numbers = &mut numbers();
    let mut plan = Small::new(RULES);
    assert_eq!(plan.invert(), Err(PlanRefusal::NothingThere));
    for (ident, lat_deg) in [("ONE", 1.0), ("TWO", 2.0), ("THREE", 3.0)] {
        plan.add(fix(ident, lat_deg), numbers).unwrap();
    }
    plan.invert().unwrap();
    assert_eq!(idents(&plan), ["THREE", "TWO", "ONE"]);
    assert_eq!(plan.part(Part::Enroute).len(), 3);
}

#[test]
fn a_full_plan_with_one_end_is_turned_round() {
    for is_origin in [true, false] {
        let numbers = &mut numbers();
        let mut plan = Plan::<3>::new(RULES);
        let end = Some(airport("AAAA", 0.0));
        if is_origin {
            plan.set_origin(end, numbers).unwrap();
        } else {
            plan.set_destination(end, numbers).unwrap();
        }
        plan.add(fix("ONE", 1.0), numbers).unwrap();
        plan.add(fix("TWO", 2.0), numbers).unwrap();
        plan.invert().unwrap();
        let turned = if is_origin {
            ["TWO", "ONE", "AAAA"]
        } else {
            ["AAAA", "TWO", "ONE"]
        };
        assert_eq!(idents(&plan), turned);
        assert_eq!(plan.origin().is_some(), !is_origin);
        assert_eq!(plan.destination().is_some(), is_origin);
    }
}

#[test]
fn the_rule_says_which_procedures_are_in_the_way() {
    for kind in KINDS {
        for inverting in [
            Inverting::NoProcedure,
            Inverting::NoApproach,
            Inverting::LeavesThemOut,
        ] {
            let numbers = &mut numbers();
            let mut plan = small_by(by(inverting), numbers);
            load(&mut plan, kind, numbers);
            let before = plan.clone();
            let is_refused = match inverting {
                Inverting::NoProcedure => true,
                Inverting::NoApproach => kind == ProcedureKind::Approach,
                Inverting::LeavesThemOut => false,
            };
            if is_refused {
                assert_eq!(plan.invert(), Err(PlanRefusal::HasProcedure));
                assert_eq!(plan, before);
            } else {
                plan.invert().unwrap();
                assert_eq!(idents(&plan), ["BBBB", "TWO", "ONE", "AAAA"]);
                assert!(KINDS.iter().all(|kind| plan.procedure(*kind).is_none()));
            }
        }
    }
}

#[test]
fn points_before_a_departure_come_last() {
    let numbers = &mut numbers();
    let mut plan = small_by(by(Inverting::LeavesThemOut), numbers);
    load(&mut plan, ProcedureKind::Departure, numbers);
    plan.add_before_departure(fix("FIRST", 0.2), numbers)
        .unwrap();
    plan.invert().unwrap();
    assert_eq!(idents(&plan), ["BBBB", "TWO", "ONE", "FIRST", "AAAA"]);
    let parts: Vec<_> = plan.legs().iter().map(PlanLeg::part).collect();
    let enroute = Part::Enroute;
    assert_eq!(
        parts,
        [Part::Origin, enroute, enroute, enroute, Part::Destination]
    );
}

#[test]
fn the_same_way_does_not_ask_for_numbers() {
    let numbers = &mut numbers();
    let (one, other) = (small(numbers), small(numbers));
    assert_ne!(one, other);
    assert!(one.is_same_way(&other));
    let mut larger = Plan::<20>::new(by(Inverting::LeavesThemOut));
    larger
        .set_origin(Some(airport("AAAA", 0.0)), numbers)
        .unwrap();
    larger
        .set_destination(Some(airport("BBBB", 4.0)), numbers)
        .unwrap();
    larger.add(fix("ONE", 1.0), numbers).unwrap();
    assert!(!one.is_same_way(&larger) && !larger.is_same_way(&one));
    larger.add(fix("TWO", 2.0), numbers).unwrap();
    assert!(one.is_same_way(&larger) && larger.is_same_way(&one));
}

#[test]
fn another_point_end_or_procedure_is_another_way() {
    type Edit = fn(&mut Small, &mut Numbers);
    let edits: [Edit; 6] = [
        |plan, _| plan.invert().unwrap(),
        // The same name elsewhere.
        |plan, numbers| {
            let two = plan.legs()[2].id();
            plan.remove(two).unwrap();
            plan.add(fix("TWO", 2.5), numbers).unwrap();
        },
        |plan, numbers| {
            let end = PlanEnd {
                runway: Some(runway("RW18", 0.0)),
                ..airport("AAAA", 0.0)
            };
            plan.set_origin(Some(end), numbers).unwrap();
        },
        |plan, numbers| load(plan, ProcedureKind::Departure, numbers),
        |plan, numbers| load(plan, ProcedureKind::Arrival, numbers),
        |plan, numbers| load(plan, ProcedureKind::Approach, numbers),
    ];
    for (at, edit) in edits.into_iter().enumerate() {
        let numbers = &mut numbers();
        let one = small(numbers);
        let mut other = one.clone();
        edit(&mut other, numbers);
        assert!(!one.is_same_way(&other), "edit {at}");
        assert!(!other.is_same_way(&one), "edit {at}");
    }
}

#[test]
fn the_same_legs_by_another_procedure_are_another_way() {
    for kind in KINDS {
        let numbers = &mut numbers();
        let mut plans = [small(numbers), small(numbers)];
        for (plan, key) in plans.iter_mut().zip(["KEY", "OTHER"]) {
            let is_departure = kind == ProcedureKind::Departure;
            let airport = if is_departure { "AAAA" } else { "BBBB" };
            let loaded = procedure(kind, airport, key);
            plan.load(loaded, &[leg("VIA", 3.5)], numbers).unwrap();
        }
        assert!(!plans[0].is_same_way(&plans[1]), "{kind:?}");
    }
}

#[test]
fn a_destination_behind_an_approach_counts() {
    let numbers = &mut numbers();
    let mut plans = [small(numbers), small(numbers)];
    for (plan, ident) in plans.iter_mut().zip(["RW36", "RW18"]) {
        load(plan, ProcedureKind::Approach, numbers);
        assert!(plan.part(Part::Destination).is_empty());
        let end = PlanEnd {
            runway: Some(runway(ident, 4.0)),
            ..airport("BBBB", 4.0)
        };
        plan.set_destination(Some(end), numbers).unwrap();
    }
    assert!(!plans[0].is_same_way(&plans[1]));
}
