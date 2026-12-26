// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What stands where, and an end that comes with its procedure.

use super::*;

const STAYS: PlanRules = PlanRules {
    destination: DestinationLeg::StaysBeforeApproach,
    active_removed: ActiveRemoved::NextLeg,
};

fn approach() -> LoadedProcedure {
    procedure(ProcedureKind::Approach, "BBBB", "R36")
}

fn arrival() -> LoadedProcedure {
    procedure(ProcedureKind::Arrival, "BBBB", "IN1")
}

fn departure() -> LoadedProcedure {
    procedure(ProcedureKind::Departure, "AAAA", "OUT1")
}

#[test]
fn a_destination_that_stays_is_flown_over_before_the_approach() {
    let numbers = &mut numbers();
    let mut plan = small_by(STAYS, numbers);
    let was = plan.part(Part::Destination)[0].clone();
    assert!(!was.leg().overfly);
    plan.load(approach(), &approach_legs()[..3], numbers)
        .unwrap();
    let all = ["AAAA", "ONE", "TWO", "BBBB", "IAFIX", "FAFIX", "RW36"];
    assert_eq!(idents(&plan), all);
    let is = &plan.part(Part::Destination)[0];
    assert!(is.leg().overfly && is.id() == was.id());
    // It is still flown over when its runway is chosen afterwards.
    let end = PlanEnd {
        runway: Some(runway("36", 3.99)),
        ..airport("BBBB", 4.0)
    };
    plan.set_destination(Some(end), numbers).unwrap();
    let is = &plan.part(Part::Destination)[0];
    assert!(is.leg().overfly && is.id() == was.id());
}

#[test]
fn an_arrival_leads_to_the_approach_without_the_destination() {
    for arrival_first in [true, false] {
        let numbers = &mut numbers();
        let mut plan = small_by(STAYS, numbers);
        let legs = [leg("INA", 3.0)];
        if arrival_first {
            plan.load(arrival(), &legs, numbers).unwrap();
            assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "INA", "BBBB"]);
        }
        plan.load(approach(), &approach_legs()[..1], numbers)
            .unwrap();
        if !arrival_first {
            plan.load(arrival(), &legs, numbers).unwrap();
        }
        assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "INA", "IAFIX"]);
        assert!(plan.destination().is_some());
    }
}

#[test]
fn a_destination_that_stays_needs_its_place() {
    let numbers = &mut numbers();
    let mut plan = small_by(STAYS, numbers);
    let legs: Vec<_> = (0..9).map(|at| leg(&format!("L{at}"), 3.0)).collect();
    let before = plan.clone();
    assert_eq!(
        plan.load(approach(), &legs, numbers),
        Err(PlanRefusal::Full)
    );
    assert!(plan == before);
    plan.load(approach(), &legs[1..], numbers).unwrap();
    assert_eq!(plan.legs().len(), 12);
    // An arrival makes room by the leg that gives way.
    plan.load(arrival(), &legs[..1], numbers).unwrap();
    assert_eq!(plan.legs().len(), 12);
}

#[test]
fn a_procedure_brings_its_end_into_an_empty_plan() {
    let numbers = &mut numbers();
    let mut plan = Small::new(RULES);
    let end = PlanEnd {
        runway: Some(runway("36", 0.01)),
        ..airport("AAAA", 0.0)
    };
    let legs = [leg("OUTA", 0.2)];
    plan.load_at(end.clone(), departure(), &legs, numbers)
        .unwrap();
    assert_eq!(plan.origin(), Some(&end));
    assert_eq!(idents(&plan), ["36", "OUTA"]);
    let end = airport("BBBB", 4.0);
    plan.load_at(end.clone(), approach(), &approach_legs()[..1], numbers)
        .unwrap();
    assert_eq!(plan.destination(), Some(&end));
    assert_eq!(idents(&plan), ["36", "OUTA", "IAFIX"]);
}

#[test]
fn an_end_and_its_procedure_go_in_together_or_not_at_all() {
    let bad = [leg("BAD", f64::NAN)];
    let good = [leg("OUTA", 0.2), leg("OUTB", 0.5)];
    let many: Vec<_> = (0..12).map(|at| leg(&format!("L{at}"), 0.5)).collect();
    let end = airport("AAAA", 0.0);
    let cases = [
        (airport("CCCC", 0.0), &good[..], PlanRefusal::OtherAirport),
        (airport("AAAA", 91.0), &good[..], PlanRefusal::NotSound),
        (end.clone(), &bad[..], PlanRefusal::NotSound),
        (end.clone(), &[], PlanRefusal::NoLegs),
        (end.clone(), &many[..], PlanRefusal::Full),
    ];
    let mut plan = Small::new(RULES);
    let left = &mut numbers();
    for (end, legs, why) in cases {
        assert_eq!(plan.load_at(end, departure(), legs, left), Err(why));
        assert!(plan == Small::new(RULES) && *left == numbers(), "{why:?}");
    }
    plan.load_at(end.clone(), departure(), &many[1..], left)
        .unwrap();
    assert_eq!(plan.legs().len(), 12);
    // The end needs a number as each of the legs does.
    let mut plan = Small::new(RULES);
    let refused = plan.load_at(
        end.clone(),
        departure(),
        &good,
        &mut Numbers::nearly_given(2),
    );
    assert_eq!(refused, Err(PlanRefusal::NoNumber));
    assert!(plan == Small::new(RULES));
    plan.load_at(end, departure(), &good, &mut Numbers::nearly_given(3))
        .unwrap();
}

#[test]
fn a_procedure_that_goes_does_not_hold_its_airport() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    plan.load(departure(), &[leg("OUTA", 0.2)], numbers)
        .unwrap();
    let other = procedure(ProcedureKind::Departure, "CCCC", "OUT2");
    plan.load_at(airport("CCCC", 0.1), other, &[leg("OUTB", 0.3)], numbers)
        .unwrap();
    assert_eq!(idents(&plan), ["CCCC", "OUTB", "ONE", "TWO", "BBBB"]);
    // The approach stays, and it leads to the airport that would go.
    plan.load(approach(), &approach_legs()[..1], numbers)
        .unwrap();
    let before = plan.clone();
    let other = procedure(ProcedureKind::Arrival, "DDDD", "IN2");
    let refused = plan.load_at(airport("DDDD", 5.0), other, &[leg("INA", 3.0)], numbers);
    assert_eq!(refused, Err(PlanRefusal::HasProcedure));
    assert!(plan == before);
}

#[test]
fn the_crew_can_put_points_before_the_departure() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let refused = plan.add_before_departure(fix("EARLY", 0.1), numbers);
    assert_eq!(refused, Err(PlanRefusal::NoDeparture));
    plan.load(departure(), &[leg("OUTA", 0.2)], numbers)
        .unwrap();
    plan.add_before_departure(fix("EARLY", 0.1), numbers)
        .unwrap();
    plan.add_before_departure(fix("LATER", 0.15), numbers)
        .unwrap();
    let again = plan.add_before_departure(fix("LATER", 0.15), numbers);
    assert_eq!(again, Err(PlanRefusal::SamePoint));
    let all = ["AAAA", "EARLY", "LATER", "OUTA", "ONE", "TWO", "BBBB"];
    assert_eq!(idents(&plan), all);
    assert_eq!(plan.places(Part::BeforeDeparture), 1..3);
    // They stay when the departure is exchanged.
    plan.load(departure(), &[leg("OUTB", 0.3)], numbers)
        .unwrap();
    assert_eq!(plan.places(Part::BeforeDeparture), 1..3);
    assert_eq!(idents(&plan)[3], "OUTB");
}

#[test]
fn a_departure_holds_the_runway_it_leaves() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let from = |ident| PlanEnd {
        runway: Some(runway(ident, 0.01)),
        ..airport("AAAA", 0.0)
    };
    plan.load_at(from("36"), departure(), &[leg("OUTA", 0.2)], numbers)
        .unwrap();
    let before = plan.clone();
    for end in [from("18"), airport("AAAA", 0.0)] {
        let refused = plan.set_origin(Some(end), numbers);
        assert_eq!(refused, Err(PlanRefusal::HasProcedure));
        assert!(plan == before);
    }
    plan.set_origin(Some(from("36")), numbers).unwrap();
    // Another runway comes with the departure from there.
    plan.load_at(from("18"), departure(), &[leg("OUTB", 0.2)], numbers)
        .unwrap();
    assert_eq!(idents(&plan)[..2], ["18", "OUTB"]);
}

#[test]
fn the_hold_of_a_missed_approach_has_a_role_of_its_own() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let legs = approach_legs();
    plan.load(approach(), &legs, numbers).unwrap();
    let roles: Vec<_> = plan
        .part(Part::Approach)
        .iter()
        .map(PlanLeg::role)
        .collect();
    assert_eq!(roles[3..], [FixRole::Missed, FixRole::MissedHold]);
    // It may follow the missed approach point at once, and is not on the way to the landing.
    let straight = [legs[1].clone(), legs[2].clone(), legs[4].clone()];
    plan.load(approach(), &straight, numbers).unwrap();
    assert_eq!(plan.to_landing(), 0..plan.legs().len() - 1);
}
