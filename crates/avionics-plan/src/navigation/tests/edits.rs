// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Points put in and legs taken out by command.

use super::*;
use crate::Part;
use crate::plan::tests::idents;

fn insert(flown: &Small, ident: &str, lat_deg: f64, before: Option<usize>) -> PlanCommand {
    PlanCommand::Insert {
        point: fix(ident, lat_deg),
        before: before.map(|place| id(flown, place)),
    }
}

fn done(flown: &mut Small, command: &PlanCommand) {
    assert_eq!(can(flown, command, &at(0.0)), Ok(()));
    assert!(carry_out(flown, command, &at(0.0)).unwrap().plan_changed);
}

fn refused(flown: &mut Small, command: &PlanCommand, why: PlanRefusal) {
    let before = flown.clone();
    assert_eq!(can(flown, command, &at(0.0)), Err(why));
    assert_eq!(carry_out(flown, command, &at(0.0)).err(), Some(why));
    assert!(*flown == before, "{why:?} has changed something");
}

fn load(flown: &mut Small, kind: ProcedureKind, legs: &[ProcedureLeg]) {
    let airport = if kind == ProcedureKind::Departure {
        "AAAA"
    } else {
        "BBBB"
    };
    let loaded = procedure(kind, airport, "KEY");
    flown
        .change(NOWHERE, |plan, numbers| plan.load(loaded, legs, numbers))
        .unwrap();
}

fn is_changed(flown: &Small, kind: ProcedureKind) -> bool {
    flown.plan().procedure(kind).unwrap().is_changed
}

#[test]
fn a_point_goes_before_the_leg_or_to_the_end() {
    let mut flown = small();
    for (command, all) in [
        (
            insert(&flown, "MID", 1.5, Some(2)),
            &["AAAA", "ONE", "MID", "TWO", "BBBB"][..],
        ),
        (
            insert(&flown, "LAST", 3.0, None),
            &["AAAA", "ONE", "MID", "TWO", "LAST", "BBBB"],
        ),
        (
            insert(&flown, "END", 3.5, Some(3)),
            &["AAAA", "ONE", "MID", "TWO", "LAST", "END", "BBBB"],
        ),
    ] {
        done(&mut flown, &command);
        assert_eq!(idents(flown.plan()), all);
    }
    assert_eq!(flown.plan().part(Part::Enroute).len(), 5);
}

#[test]
fn a_point_becomes_part_of_what_it_stands_in() {
    let mut flown = small();
    load(
        &mut flown,
        ProcedureKind::Departure,
        &[leg("OUTA", 0.2), leg("OUTB", 0.5)],
    );
    load(
        &mut flown,
        ProcedureKind::Arrival,
        &[leg("INA", 3.0), leg("INB", 3.5)],
    );
    let command = insert(&flown, "EARLY", 0.1, Some(1));
    done(&mut flown, &command);
    assert_eq!(flown.plan().places(Part::BeforeDeparture), 1..2);
    assert!(!is_changed(&flown, ProcedureKind::Departure));
    let command = insert(&flown, "INTO", 0.3, Some(3));
    done(&mut flown, &command);
    assert_eq!(flown.plan().places(Part::Departure), 2..5);
    assert!(is_changed(&flown, ProcedureKind::Departure));
    // Before an arrival the enroute part ends, and behind it the arrival does.
    let command = insert(&flown, "LAST", 2.5, Some(7));
    done(&mut flown, &command);
    assert_eq!(flown.plan().places(Part::Enroute), 5..8);
    assert!(!is_changed(&flown, ProcedureKind::Arrival));
    let command = insert(&flown, "INC", 3.6, Some(10));
    done(&mut flown, &command);
    assert_eq!(flown.plan().places(Part::Arrival), 8..11);
    assert!(is_changed(&flown, ProcedureKind::Arrival));
}

#[test]
fn a_point_that_cannot_stand_there_is_refused() {
    let mut flown = small();
    let command = insert(&flown, "BAD", 0.0, Some(0));
    refused(&mut flown, &command, PlanRefusal::BeginsThere);
    let command = insert(&flown, "BAD", 95.0, None);
    refused(&mut flown, &command, PlanRefusal::NotSound);
    for before in [1, 2] {
        let command = insert(&flown, "ONE", 1.0, Some(before));
        refused(&mut flown, &command, PlanRefusal::SamePoint);
    }
    let gone = Numbers::of(UnitNumber::new(7).unwrap()).next();
    let command = PlanCommand::Insert {
        point: fix("NEW", 1.0),
        before: gone,
    };
    refused(&mut flown, &command, PlanRefusal::NoSuchLeg);
    load(&mut flown, ProcedureKind::Approach, &approach_legs());
    let command = insert(&flown, "NEW", 3.8, Some(4));
    refused(&mut flown, &command, PlanRefusal::PartOfApproach);
    for at in 0..4 {
        let command = insert(&flown, ["P", "Q", "R", "S"][at], 2.5, Some(3));
        done(&mut flown, &command);
    }
    assert_eq!(flown.plan().legs().len(), 12);
    let command = insert(&flown, "MORE", 2.6, None);
    refused(&mut flown, &command, PlanRefusal::Full);
}

#[test]
fn a_leg_goes_alone_and_the_last_one_takes_its_procedure_along() {
    let mut flown = small();
    load(
        &mut flown,
        ProcedureKind::Departure,
        &[leg("OUTA", 0.2), leg("OUTB", 0.5)],
    );
    let command = insert(&flown, "EARLY", 0.1, Some(1));
    done(&mut flown, &command);
    let command = PlanCommand::Remove(id(&flown, 2));
    done(&mut flown, &command);
    assert!(is_changed(&flown, ProcedureKind::Departure));
    assert_eq!(
        idents(flown.plan()),
        ["AAAA", "EARLY", "OUTB", "ONE", "TWO", "BBBB"]
    );
    let command = PlanCommand::Remove(id(&flown, 2));
    done(&mut flown, &command);
    assert!(flown.plan().procedure(ProcedureKind::Departure).is_none());
    // What stood before the departure belongs to the enroute part now.
    assert_eq!(flown.plan().places(Part::BeforeDeparture), 1..1);
    assert_eq!(flown.plan().places(Part::Enroute), 1..4);
    let command = PlanCommand::Remove(id(&flown, 0));
    done(&mut flown, &command);
    assert!(flown.plan().origin().is_none());
}

#[test]
fn the_final_course_goes_only_as_a_whole() {
    let mut flown = small();
    load(&mut flown, ProcedureKind::Approach, &approach_legs());
    for place in [4, 5] {
        let command = PlanCommand::Remove(id(&flown, place));
        refused(&mut flown, &command, PlanRefusal::PartOfApproach);
    }
    for place in [6, 6, 3] {
        let command = PlanCommand::Remove(id(&flown, place));
        done(&mut flown, &command);
    }
    assert!(is_changed(&flown, ProcedureKind::Approach));
    assert_eq!(
        idents(flown.plan()),
        ["AAAA", "ONE", "TWO", "FAFIX", "RW36"]
    );
    done(&mut flown, &PlanCommand::RemovePart(Part::Approach));
    assert_eq!(idents(flown.plan()), ["AAAA", "ONE", "TWO", "BBBB"]);
}

#[test]
fn an_end_stays_as_long_as_a_procedure_belongs_to_it() {
    let mut flown = small();
    let parts = [Part::Origin, Part::Destination];
    load(&mut flown, ProcedureKind::Departure, &[leg("OUTA", 0.2)]);
    load(&mut flown, ProcedureKind::Arrival, &[leg("INA", 3.0)]);
    for part in parts {
        refused(
            &mut flown,
            &PlanCommand::RemovePart(part),
            PlanRefusal::HasProcedure,
        );
    }
    let command = PlanCommand::Remove(id(&flown, 0));
    refused(&mut flown, &command, PlanRefusal::HasProcedure);
    for part in [
        Part::Departure,
        Part::Arrival,
        Part::Origin,
        Part::Destination,
        Part::Enroute,
    ] {
        done(&mut flown, &PlanCommand::RemovePart(part));
        refused(
            &mut flown,
            &PlanCommand::RemovePart(part),
            PlanRefusal::NothingThere,
        );
    }
    assert!(flown.plan().legs().is_empty());
}

#[test]
fn a_destination_that_stays_comes_back_without_the_arrival() {
    let rules = PlanRules {
        destination: crate::DestinationLeg::StaysBeforeApproach,
        ..RULES
    };
    let mut flown = small_by(rules);
    load(&mut flown, ProcedureKind::Arrival, &[leg("INA", 3.0)]);
    load(&mut flown, ProcedureKind::Approach, &approach_legs()[..3]);
    let all = ["AAAA", "ONE", "TWO", "INA", "IAFIX", "FAFIX", "RW36"];
    assert_eq!(idents(flown.plan()), all);
    let command = insert(&flown, "INB", 3.2, Some(4));
    done(&mut flown, &command);
    assert_eq!(flown.plan().part(Part::Arrival).len(), 2);
    done(&mut flown, &PlanCommand::RemovePart(Part::Arrival));
    let all = ["AAAA", "ONE", "TWO", "BBBB", "IAFIX", "FAFIX", "RW36"];
    assert_eq!(idents(flown.plan()), all);
    let command = insert(&flown, "INB", 3.2, Some(4));
    refused(&mut flown, &command, PlanRefusal::PartOfApproach);
}

#[test]
fn a_point_that_is_left_beside_itself_is_passed_over() {
    let mut flown = small();
    let again = fix("ONE", 1.0);
    flown
        .change(NOWHERE, |plan, numbers| plan.add(again, numbers))
        .unwrap();
    activate(&mut flown, 1, NOWHERE);
    let command = PlanCommand::Remove(id(&flown, 2));
    done(&mut flown, &command);
    assert_eq!(idents(flown.plan()), ["AAAA", "ONE", "ONE", "BBBB"]);
    assert_eq!(flown.next_place(), Some(3));
    assert_eq!(flown.plan().figures().nth(2).unwrap().nm, Some(0.0));
}

#[test]
fn a_point_is_put_behind_a_leg_or_refused_beforehand() {
    let mut flown = small();
    activate(&mut flown, 2, NOWHERE);
    let mut behind = |place: usize| {
        let command = PlanCommand::InsertAfter {
            point: fix("NEW", 2.5),
            after: id(&flown, place),
        };
        let may = can(&flown, &command, &NOWHERE);
        let done = carry_out(&mut flown, &command, &NOWHERE);
        assert_eq!(may, done.map(drop));
        done
    };
    assert_eq!(behind(3), Err(PlanRefusal::EndsThere));
    let outcome = behind(2).unwrap();
    assert!(outcome.plan_changed && !outcome.active_changed);
    let next = flown.next_place().unwrap();
    assert_eq!(&*flown.plan().legs()[next].point().unwrap().ident, "NEW");
}
