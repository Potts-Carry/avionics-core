// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Plans that are a row of points, in which procedures have airports of their own.

use super::*;

const ROW: PlanRules = PlanRules {
    procedure_airport: ProcedureAirport::ItsOwn,
    ..RULES
};

/// AAAA, ONE, TWO and BBBB, all of them points like any other.
fn row(numbers: &mut Numbers) -> Small {
    let mut plan = Small::new(ROW);
    for point in [
        airport("AAAA", 0.0).airport,
        fix("ONE", 1.0),
        fix("TWO", 2.0),
        airport("BBBB", 4.0).airport,
    ] {
        plan.add(point, numbers).unwrap();
    }
    plan
}

fn load(plan: &mut Small, kind: ProcedureKind, airport: &str, legs: &[&str], n: &mut Numbers) {
    let legs: Vec<_> = legs.iter().map(|ident| leg(ident, 3.0)).collect();
    plan.load(procedure(kind, airport, "KEY"), &legs, n)
        .unwrap();
}

fn parts(plan: &Small) -> Vec<Part> {
    plan.legs().iter().map(PlanLeg::part).collect()
}

#[test]
fn an_approach_follows_the_whole_row() {
    let numbers = &mut numbers();
    let mut plan = row(numbers);
    load(
        &mut plan,
        ProcedureKind::Approach,
        "BBBB",
        &["IAF"],
        numbers,
    );
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "BBBB", "IAF"]);
    assert!(plan.origin().is_none() && plan.destination().is_none());
    load(
        &mut plan,
        ProcedureKind::Arrival,
        "BBBB",
        &["STAR"],
        numbers,
    );
    plan.add(fix("BEHIND", 4.5), numbers).unwrap();
    let all = ["AAAA", "ONE", "TWO", "BBBB", "BEHIND", "STAR", "IAF"];
    assert_eq!(idents(&plan), all);
    // Another one takes its place, wherever it leads.
    load(
        &mut plan,
        ProcedureKind::Approach,
        "CCCC",
        &["ELSE"],
        numbers,
    );
    let all = ["AAAA", "ONE", "TWO", "BBBB", "BEHIND", "STAR", "ELSE"];
    assert_eq!(idents(&plan), all);
}

#[test]
fn an_airport_goes_alone() {
    let numbers = &mut numbers();
    let mut plan = row(numbers);
    load(
        &mut plan,
        ProcedureKind::Departure,
        "AAAA",
        &["OUT"],
        numbers,
    );
    load(
        &mut plan,
        ProcedureKind::Approach,
        "BBBB",
        &["IAF"],
        numbers,
    );
    for ident in ["AAAA", "BBBB"] {
        let place = idents(&plan).iter().position(|there| *there == ident);
        let id = plan.legs()[place.unwrap()].id();
        plan.remove(id).unwrap();
    }
    assert_eq!(idents(&plan), ["OUT", "ONE", "TWO", "IAF"]);
    for kind in [ProcedureKind::Departure, ProcedureKind::Approach] {
        assert!(!plan.procedure(kind).unwrap().is_changed);
    }
}

#[test]
fn a_departure_comes_behind_its_airport() {
    let numbers = &mut numbers();
    let mut plan = row(numbers);
    let there = ids(plan.legs());
    load(
        &mut plan,
        ProcedureKind::Departure,
        "AAAA",
        &["OUT"],
        numbers,
    );
    assert_eq!(idents(&plan), ["AAAA", "OUT", "ONE", "TWO", "BBBB"]);
    let (before, out, enroute) = (Part::BeforeDeparture, Part::Departure, Part::Enroute);
    assert_eq!(parts(&plan), [before, out, enroute, enroute, enroute]);
    // The same airport again: what the crew has put before the departure stays there.
    plan.add_before_departure(fix("FIRST", 0.1), numbers)
        .unwrap();
    load(
        &mut plan,
        ProcedureKind::Departure,
        "AAAA",
        &["NEW"],
        numbers,
    );
    let all = ["AAAA", "FIRST", "NEW", "ONE", "TWO", "BBBB"];
    assert_eq!(idents(&plan), all);
    // Another airport, in the middle of a longer flight.
    load(
        &mut plan,
        ProcedureKind::Departure,
        "BBBB",
        &["ON"],
        numbers,
    );
    let all = ["AAAA", "FIRST", "ONE", "TWO", "BBBB", "ON"];
    assert_eq!(idents(&plan), all);
    assert_eq!(parts(&plan)[..5], [before; 5]);
    // One that the row does not have.
    load(
        &mut plan,
        ProcedureKind::Departure,
        "CCCC",
        &["OFF"],
        numbers,
    );
    let all = ["OFF", "AAAA", "FIRST", "ONE", "TWO", "BBBB"];
    assert_eq!(idents(&plan), all);
    assert_eq!(parts(&plan)[1..], [enroute; 5]);
    plan.remove_part(Part::Departure).unwrap();
    let first = plan.place_of(there[0]);
    assert_eq!(first, Some(0));
}

#[test]
fn only_an_airport_counts_as_one_and_the_first_of_them() {
    let numbers = &mut numbers();
    let mut plan = Small::new(ROW);
    // A beacon can have the name of an airport.
    plan.add(fix("AAAA", 0.5), numbers).unwrap();
    for (ident, lat_deg) in [("AAAA", 0.0), ("BBBB", 4.0), ("AAAA", 0.0)] {
        plan.add(airport(ident, lat_deg).airport, numbers).unwrap();
    }
    load(
        &mut plan,
        ProcedureKind::Departure,
        "AAAA",
        &["OUT"],
        numbers,
    );
    assert_eq!(idents(&plan), ["AAAA", "AAAA", "OUT", "BBBB", "AAAA"]);
}

#[test]
fn a_procedure_fills_a_row_to_the_last_place() {
    for kind in [
        ProcedureKind::Departure,
        ProcedureKind::Arrival,
        ProcedureKind::Approach,
    ] {
        let numbers = &mut numbers();
        let mut plan = Plan::<3>::new(ROW);
        plan.add(airport("AAAA", 0.0).airport, numbers).unwrap();
        let loaded = procedure(kind, "AAAA", "KEY");
        let legs = [leg("ONE", 1.0), leg("TWO", 2.0), leg("THREE", 3.0)];
        let before = plan.clone();
        let refused = plan.load(loaded, &legs, numbers);
        assert_eq!(refused, Err(PlanRefusal::Full));
        assert_eq!(plan, before);
        plan.load(loaded, &legs[..2], numbers).unwrap();
        assert_eq!(plan.legs().len(), 3);
    }
}

#[test]
fn ends_that_are_set_can_be_changed_and_taken_out() {
    let numbers = &mut numbers();
    let mut plan = small_by(ROW, numbers);
    load(
        &mut plan,
        ProcedureKind::Departure,
        "AAAA",
        &["OUT"],
        numbers,
    );
    load(
        &mut plan,
        ProcedureKind::Arrival,
        "BBBB",
        &["STAR"],
        numbers,
    );
    plan.set_origin(Some(airport("CCCC", 0.3)), numbers)
        .unwrap();
    plan.set_destination(Some(airport("DDDD", 4.3)), numbers)
        .unwrap();
    let all = ["CCCC", "OUT", "ONE", "TWO", "STAR", "DDDD"];
    assert_eq!(idents(&plan), all);
    // An end that comes with a procedure is still that of its airport.
    let loaded = procedure(ProcedureKind::Approach, "BBBB", "KEY");
    let legs = [leg("IAF", 3.5)];
    let other = plan.load_at(airport("EEEE", 5.0), loaded, &legs, numbers);
    assert_eq!(other, Err(PlanRefusal::OtherAirport));
    plan.load_at(airport("BBBB", 4.0), loaded, &legs, numbers)
        .unwrap();
    plan.remove_part(Part::Origin).unwrap();
    assert_eq!(idents(&plan), ["OUT", "ONE", "TWO", "STAR", "IAF"]);
    assert_eq!(plan.destination(), Some(&airport("BBBB", 4.0)));
}
