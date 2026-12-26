// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Points that are put behind a leg.

use super::*;

const ROW: PlanRules = PlanRules {
    procedure_airport: ProcedureAirport::ItsOwn,
    ..RULES
};

fn load(plan: &mut Small, kind: ProcedureKind, at: &str, names: &[&str], numbers: &mut Numbers) {
    let legs: Vec<_> = names.iter().map(|name| leg(name, 2.5)).collect();
    plan.load(procedure(kind, at, "KEY"), &legs, numbers)
        .unwrap();
}

/// Puts a point behind the first leg to `ident`.
fn put(plan: &mut Small, ident: &str, new: &str, numbers: &mut Numbers) -> Result<(), PlanRefusal> {
    let place = idents(plan).iter().position(|there| *there == ident);
    let after = plan.legs()[place.unwrap()].id();
    let before = plan.clone();
    let done = plan.insert_after(fix(new, 5.0), after, numbers);
    if done.is_err() {
        assert_eq!(*plan, before);
    }
    done
}

/// ONE and BBBB, with an arrival to that.
fn arriving(numbers: &mut Numbers) -> Small {
    let mut plan = Small::new(ROW);
    plan.add(fix("ONE", 1.0), numbers).unwrap();
    plan.add(airport("BBBB", 4.0).airport, numbers).unwrap();
    load(
        &mut plan,
        ProcedureKind::Arrival,
        "BBBB",
        &["INA", "INB"],
        numbers,
    );
    assert_eq!(idents(&plan), ["ONE", "INA", "INB", "BBBB"]);
    plan
}

#[test]
fn a_point_comes_behind_any_leg_between_the_ends() {
    let numbers = &mut numbers();
    let mut plan = Small::new(RULES);
    plan.set_origin(Some(airport("AAAA", 0.0)), numbers)
        .unwrap();
    plan.set_destination(Some(airport("BBBB", 4.0)), numbers)
        .unwrap();
    put(&mut plan, "AAAA", "ONE", numbers).unwrap();
    assert_eq!(plan.part(Part::Enroute).len(), 1);
    load(
        &mut plan,
        ProcedureKind::Departure,
        "AAAA",
        &["OUTA", "OUTB"],
        numbers,
    );
    load(&mut plan, ProcedureKind::Arrival, "BBBB", &["IN"], numbers);
    put(&mut plan, "ONE", "TWO", numbers).unwrap();
    put(&mut plan, "OUTB", "ZERO", numbers).unwrap();
    let is_changed = |plan: &Small, kind| plan.procedure(kind).unwrap().is_changed;
    assert!(!is_changed(&plan, ProcedureKind::Departure));
    put(&mut plan, "OUTA", "MORE", numbers).unwrap();
    assert!(is_changed(&plan, ProcedureKind::Departure));
    put(&mut plan, "AAAA", "NEAR", numbers).unwrap();
    assert!(!is_changed(&plan, ProcedureKind::Arrival));
    put(&mut plan, "IN", "LAST", numbers).unwrap();
    assert!(is_changed(&plan, ProcedureKind::Arrival));
    let all = [
        "AAAA", "NEAR", "OUTA", "MORE", "OUTB", "ZERO", "ONE", "TWO", "IN", "LAST", "BBBB",
    ];
    assert_eq!(idents(&plan), all);
    let of = |part| plan.part(part).len();
    assert_eq!(of(Part::BeforeDeparture), 1);
    assert_eq!((of(Part::Departure), of(Part::Enroute)), (3, 3));
    assert_eq!(of(Part::Arrival), 2);
}

#[test]
fn nothing_comes_behind_the_destination_or_into_an_approach() {
    let numbers = &mut numbers();
    let mut plan = Small::new(RULES);
    plan.set_destination(Some(airport("BBBB", 4.0)), numbers)
        .unwrap();
    let refused = put(&mut plan, "BBBB", "NEW", numbers);
    assert_eq!(refused, Err(PlanRefusal::EndsThere));
    let approach = procedure(ProcedureKind::Approach, "BBBB", "KEY");
    plan.load(approach, &approach_legs(), numbers).unwrap();
    for ident in ["IAFIX", "RW36", "HOLDS"] {
        let refused = put(&mut plan, ident, "NEW", numbers);
        assert_eq!(refused, Err(PlanRefusal::PartOfApproach), "{ident}");
    }
    let gone = plan.legs()[0].id();
    plan.clear();
    let refused = plan.insert_after(fix("NEW", 5.0), gone, numbers);
    assert_eq!(refused, Err(PlanRefusal::NoSuchLeg));
}

#[test]
fn a_point_does_not_follow_itself() {
    let numbers = &mut numbers();
    let mut plan = Small::new(ROW);
    plan.add(fix("ONE", 5.0), numbers).unwrap();
    let refused = put(&mut plan, "ONE", "ONE", numbers);
    assert_eq!(refused, Err(PlanRefusal::SamePoint));
}

#[test]
fn points_come_behind_the_airport_of_an_arrival() {
    let numbers = &mut numbers();
    let mut plan = arriving(numbers);
    put(&mut plan, "BBBB", "TWO", numbers).unwrap();
    put(&mut plan, "BBBB", "MID", numbers).unwrap();
    let all = ["ONE", "INA", "INB", "BBBB", "MID", "TWO"];
    assert_eq!(idents(&plan), all);
    assert!(plan.destination().is_none());
    assert!(!plan.procedure(ProcedureKind::Arrival).unwrap().is_changed);
    // Before one of them, too, and before an approach that follows.
    let two = plan.legs()[5].id();
    plan.insert(fix("NEAR", 4.5), Some(two), numbers).unwrap();
    load(
        &mut plan,
        ProcedureKind::Approach,
        "CCCC",
        &["IAF"],
        numbers,
    );
    let first = plan.legs()[7].id();
    plan.insert(fix("LAST", 4.7), Some(first), numbers).unwrap();
    let all = [
        "ONE", "INA", "INB", "BBBB", "MID", "NEAR", "TWO", "LAST", "IAF",
    ];
    assert_eq!(idents(&plan), all);
    assert_eq!(plan.part(Part::Destination).len(), 5);
}

#[test]
fn points_behind_the_airport_of_an_arrival_stay_with_it() {
    let numbers = &mut numbers();
    let mut plan = arriving(numbers);
    put(&mut plan, "BBBB", "TWO", numbers).unwrap();
    // Another arrival to the same airport.
    load(&mut plan, ProcedureKind::Arrival, "BBBB", &["NEW"], numbers);
    assert_eq!(idents(&plan), ["ONE", "NEW", "BBBB", "TWO"]);
    // One to another airport comes behind the whole row.
    let mut other = plan.clone();
    load(
        &mut other,
        ProcedureKind::Arrival,
        "CCCC",
        &["ELSE"],
        numbers,
    );
    assert_eq!(idents(&other), ["ONE", "BBBB", "TWO", "ELSE"]);
    assert_eq!(other.part(Part::Enroute).len(), 3);
    // Without the arrival all of them are points of the row.
    let mut without = plan.clone();
    without.remove_part(Part::Arrival).unwrap();
    assert_eq!(idents(&without), ["ONE", "BBBB", "TWO"]);
    assert_eq!(without.part(Part::Enroute).len(), 3);
    // The airport goes alone.
    let id = plan.legs()[2].id();
    plan.remove(id).unwrap();
    assert_eq!(idents(&plan), ["ONE", "NEW", "TWO"]);
}

#[test]
fn the_airport_behind_an_arrival_stays_there_whatever_else_comes() {
    let numbers = &mut numbers();
    let mut plan = arriving(numbers);
    // The row ends with the same airport once more, before the arrival.
    plan.add(airport("BBBB", 4.0).airport, numbers).unwrap();
    let all = ["ONE", "BBBB", "INA", "INB", "BBBB"];
    assert_eq!(idents(&plan), all);
    let arrival = procedure(ProcedureKind::Arrival, "BBBB", "KEY");
    plan.load(arrival, &[leg("INA", 2.5), leg("INB", 2.5)], numbers)
        .unwrap();
    assert_eq!(idents(&plan), all);
    // A departure that brings its airport.
    let departure = procedure(ProcedureKind::Departure, "AAAA", "KEY");
    let end = airport("AAAA", 0.0);
    plan.load_at(end, departure, &[leg("OUT", 0.5)], numbers)
        .unwrap();
    let all = ["AAAA", "OUT", "ONE", "BBBB", "INA", "INB", "BBBB"];
    assert_eq!(idents(&plan), all);
    assert_eq!(plan.part(Part::Destination).len(), 1);
}
