// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A row of points in which an approach stands for the airport the row ends with.

use super::*;
use crate::{Inverting, StoredPlan};

const ROW: PlanRules = PlanRules {
    procedure_airport: ProcedureAirport::ApproachStandsForLast,
    inverting: Inverting::LeavesThemOut,
    ..RULES
};

const DEPARTURE: (ProcedureKind, &str) = (ProcedureKind::Departure, "OUT");
const ARRIVAL: (ProcedureKind, &str) = (ProcedureKind::Arrival, "STAR");
const APPROACH: (ProcedureKind, &str) = (ProcedureKind::Approach, "IAF");

/// AAAA, ONE, TWO and BBBB.
fn row(rules: PlanRules, numbers: &mut Numbers) -> Small {
    let mut plan = Small::new(rules);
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

/// Loads a procedure of `at` with one leg, which is called as given.
fn load(plan: &mut Small, (kind, ident): (ProcedureKind, &str), at: &str, n: &mut Numbers) {
    plan.load(procedure(kind, at, ident), &[leg(ident, 3.0)], n)
        .unwrap();
}

fn stood_for(plan: &Small) -> Option<&str> {
    let point = plan.stood_for()?.point();
    point.map(|point| &*point.ident)
}

#[test]
fn an_approach_of_any_airport_stands_for_the_last_and_gives_it_back() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    let before = plan.clone();
    for at in ["BBBB", "CCCC", "BBBB"] {
        load(&mut plan, APPROACH, at, numbers);
        assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "IAF"]);
        assert_eq!(stood_for(&plan), Some("BBBB"));
        assert!(plan.destination().is_none());
    }
    plan.remove_part(Part::Approach).unwrap();
    // The same legs, with the same numbers.
    assert_eq!(plan, before);
    // The last leg of the approach takes the approach along.
    load(&mut plan, APPROACH, "CCCC", numbers);
    plan.remove(plan.legs()[3].id()).unwrap();
    assert_eq!(plan, before);
}

#[test]
fn an_approach_behind_another_point_stands_for_none() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    plan.add(fix("LAST", 4.5), numbers).unwrap();
    load(&mut plan, APPROACH, "BBBB", numbers);
    let all = ["AAAA", "ONE", "TWO", "BBBB", "LAST", "IAF"];
    assert_eq!((idents(&plan), stood_for(&plan)), (all.to_vec(), None));
    plan.remove_part(Part::Approach).unwrap();
    assert_eq!(idents(&plan), all[..5]);
}

#[test]
fn an_arrival_and_an_approach_of_another_airport_lie_as_they_were_loaded() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    load(&mut plan, ARRIVAL, "CCCC", numbers);
    let over = ["AAAA", "ONE", "TWO", "BBBB", "STAR", "IAF"];
    assert_eq!(idents(&plan), over[..5]);
    load(&mut plan, APPROACH, "CCCC", numbers);
    assert_eq!(idents(&plan), over);
    plan.remove_part(Part::Approach).unwrap();
    assert_eq!(idents(&plan), over[..5]);

    let mut plan = row(ROW, numbers);
    load(&mut plan, APPROACH, "CCCC", numbers);
    load(&mut plan, ARRIVAL, "CCCC", numbers);
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "STAR", "IAF"]);
    plan.remove_part(Part::Approach).unwrap();
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "STAR", "BBBB"]);
    plan.remove_part(Part::Arrival).unwrap();
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "BBBB"]);
}

#[test]
fn an_approach_takes_the_airport_from_behind_its_arrival() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    load(&mut plan, ARRIVAL, "BBBB", numbers);
    let before = plan.clone();
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "STAR", "BBBB"]);
    load(&mut plan, APPROACH, "BBBB", numbers);
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "STAR", "IAF"]);
    plan.remove_part(Part::Approach).unwrap();
    assert_eq!(plan, before);
}

#[test]
fn an_arrival_comes_before_its_airport_in_the_middle() {
    let numbers = &mut numbers();
    let mut plan = Small::new(ROW);
    for point in [
        fix("ONE", 1.0),
        airport("BBBB", 1.5).airport,
        fix("TWO", 2.0),
        airport("BBBB", 1.5).airport,
        fix("SIX", 3.5),
        airport("CCCC", 4.0).airport,
    ] {
        plan.add(point, numbers).unwrap();
    }
    let before = plan.clone();
    load(&mut plan, ARRIVAL, "BBBB", numbers);
    // Before the last place where it stands.
    let all = ["ONE", "BBBB", "TWO", "STAR", "BBBB", "SIX", "CCCC"];
    assert_eq!(idents(&plan), all);
    assert_eq!(plan.part(Part::Destination).len(), 3);
    load(&mut plan, APPROACH, "CCCC", numbers);
    assert_eq!(idents(&plan)[5..], ["SIX", "IAF"]);
    plan.remove_part(Part::Approach).unwrap();
    assert_eq!(idents(&plan), all);
    assert_eq!(plan.part(Part::Destination).len(), 3);
    let last = plan.legs().last().map(PlanLeg::part);
    assert_eq!(last, Some(Part::Destination));
    plan.remove_part(Part::Arrival).unwrap();
    assert_eq!(plan, before);
    // Behind an approach that is there already nothing is moved.
    load(&mut plan, APPROACH, "CCCC", numbers);
    load(&mut plan, ARRIVAL, "BBBB", numbers);
    let all = ["ONE", "BBBB", "TWO", "BBBB", "SIX", "STAR", "IAF"];
    assert_eq!(idents(&plan), all);
}

#[test]
fn an_airport_that_was_added_again_comes_back_once() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    load(&mut plan, APPROACH, "BBBB", numbers);
    plan.add(airport("BBBB", 4.0).airport, numbers).unwrap();
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "BBBB", "IAF"]);
    let mut other = plan.clone();
    load(&mut other, APPROACH, "BBBB", numbers);
    assert_eq!(idents(&other), ["AAAA", "ONE", "TWO", "IAF"]);
    for plan in [&mut plan, &mut other] {
        plan.remove_part(Part::Approach).unwrap();
        assert_eq!(idents(plan), ["AAAA", "ONE", "TWO", "BBBB"]);
    }
}

#[test]
fn a_full_row_has_room_for_an_approach_in_the_place_of_its_airport() {
    let numbers = &mut numbers();
    let mut plan = Small::new(ROW);
    for at in 0..11_u8 {
        plan.add(fix(&format!("P{at}"), f64::from(at)), numbers)
            .unwrap();
    }
    plan.add(airport("BBBB", 20.0).airport, numbers).unwrap();
    let before = plan.clone();
    let two = [leg("IAF", 19.0), leg("MAP", 19.5)];
    let approach = procedure(APPROACH.0, "BBBB", "KEY");
    assert_eq!(plan.load(approach, &two, numbers), Err(PlanRefusal::Full));
    assert_eq!(plan, before);
    plan.load(approach, &two[..1], numbers).unwrap();
    assert_eq!(plan.legs().len(), 12);
    // Another in its place, and the airport again.
    plan.load(approach, &two[..1], numbers).unwrap();
    plan.remove_part(Part::Approach).unwrap();
    assert_eq!(plan, before);
}

#[test]
fn turned_round_it_begins_with_the_airport() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    load(&mut plan, DEPARTURE, "AAAA", numbers);
    load(&mut plan, APPROACH, "CCCC", numbers);
    plan.invert().unwrap();
    assert_eq!(idents(&plan), ["BBBB", "TWO", "ONE", "AAAA"]);
    assert!(plan.stood_for().is_none());
}

#[test]
fn it_is_kept_with_the_airport() {
    let numbers = &mut numbers();
    for first in [APPROACH, ARRIVAL] {
        let mut plan = row(ROW, numbers);
        load(&mut plan, first, "BBBB", numbers);
        load(&mut plan, APPROACH, "BBBB", numbers);
        let mut stored = StoredPlan::new();
        plan.store(&mut stored);
        let mut again = Small::new(ROW);
        again.restore(&stored, numbers).unwrap();
        assert_eq!(idents(&again), ["AAAA", "ONE", "TWO", "BBBB"]);
        if first == ARRIVAL {
            load(&mut again, ARRIVAL, "BBBB", numbers);
        }
        assert!(!again.is_same_way(&plan));
        load(&mut again, APPROACH, "BBBB", numbers);
        assert!(again.is_same_way(&plan));
        assert_eq!(stood_for(&again), Some("BBBB"));
    }
}

#[test]
fn plans_that_give_back_other_airports_are_not_the_same_way() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    load(&mut plan, APPROACH, "BBBB", numbers);
    let mut other = plan.clone();
    other.remove_part(Part::Approach).unwrap();
    other.remove(other.legs()[3].id()).unwrap();
    load(&mut other, APPROACH, "BBBB", numbers);
    assert_eq!(idents(&other), idents(&plan));
    assert!(!other.is_same_way(&plan) && !plan.is_same_way(&other));
    other.add(airport("CCCC", 4.0).airport, numbers).unwrap();
    load(&mut other, APPROACH, "BBBB", numbers);
    assert_eq!(idents(&other), idents(&plan));
    assert!(!other.is_same_way(&plan));
}

#[test]
fn an_end_that_is_set_takes_the_place_of_the_airport() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    load(&mut plan, APPROACH, "BBBB", numbers);
    let mut other = plan.clone();
    let end = airport("CCCC", 5.0);
    plan.set_destination(Some(end.clone()), numbers).unwrap();
    let approach = procedure(APPROACH.0, "CCCC", "KEY");
    other
        .load_at(end, approach, &[leg("IAF", 3.0)], numbers)
        .unwrap();
    for plan in [&mut plan, &mut other] {
        assert!(plan.stood_for().is_none());
        plan.remove_part(Part::Approach).unwrap();
        assert_eq!(idents(plan), ["AAAA", "ONE", "TWO", "CCCC"]);
    }
}

#[test]
fn nothing_is_left_of_it_in_an_empty_plan() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    load(&mut plan, APPROACH, "BBBB", numbers);
    plan.clear();
    assert!(plan.stood_for().is_none());
}

#[test]
fn by_the_other_rules_an_approach_stands_for_none() {
    let numbers = &mut numbers();
    let own = PlanRules {
        procedure_airport: ProcedureAirport::ItsOwn,
        ..RULES
    };
    let mut plan = row(own, numbers);
    load(&mut plan, APPROACH, "BBBB", numbers);
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "BBBB", "IAF"]);
    assert!(plan.stood_for().is_none());
    let mut plan = small(numbers);
    let other = procedure(APPROACH.0, "CCCC", "KEY");
    let refused = plan.load(other, &[leg("IAF", 3.0)], numbers);
    assert_eq!(refused, Err(PlanRefusal::OtherAirport));
    load(&mut plan, APPROACH, "BBBB", numbers);
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "IAF"]);
    assert!(plan.stood_for().is_none());
}

/// A landing on the way: the order of the parts is the same in every plan, so the departure from
/// the airport in the middle comes before the whole row.
#[test]
fn a_departure_does_not_follow_an_arrival_at_its_airport() {
    let numbers = &mut numbers();
    let mut plan = Small::new(ROW);
    for point in [
        fix("ONE", 1.0),
        airport("CCCC", 1.5).airport,
        fix("TWO", 2.0),
    ] {
        plan.add(point, numbers).unwrap();
    }
    load(&mut plan, ARRIVAL, "CCCC", numbers);
    load(&mut plan, DEPARTURE, "CCCC", numbers);
    assert_eq!(idents(&plan), ["OUT", "ONE", "STAR", "CCCC", "TWO"]);
}

#[test]
fn a_round_trip_ends_with_its_arrival() {
    let numbers = &mut numbers();
    let mut plan = Small::new(ROW);
    plan.add(airport("AAAA", 0.0).airport, numbers).unwrap();
    plan.add(fix("ONE", 1.0), numbers).unwrap();
    load(&mut plan, DEPARTURE, "AAAA", numbers);
    load(&mut plan, ARRIVAL, "AAAA", numbers);
    assert_eq!(idents(&plan), ["AAAA", "OUT", "ONE", "STAR"]);
}

#[test]
fn an_arrival_finds_its_airport_behind_a_departure() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    plan.add(fix("LAST", 4.5), numbers).unwrap();
    load(&mut plan, DEPARTURE, "AAAA", numbers);
    load(&mut plan, ARRIVAL, "BBBB", numbers);
    let all = ["AAAA", "OUT", "ONE", "TWO", "STAR", "BBBB", "LAST"];
    assert_eq!(idents(&plan), all);
}

#[test]
fn an_approach_stands_for_no_point_of_the_row_while_the_plan_has_an_end() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    plan.set_destination(Some(airport("CCCC", 5.0)), numbers)
        .unwrap();
    load(&mut plan, APPROACH, "CCCC", numbers);
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "BBBB", "IAF"]);
    assert!(plan.stood_for().is_none());
}

/// A plan of points called P0 and so on, as many as asked.
fn points(count: u8, numbers: &mut Numbers) -> Small {
    let mut plan = Small::new(ROW);
    for at in 0..count {
        let point = fix(&format!("P{at}"), f64::from(at));
        plan.add(point, numbers).unwrap();
    }
    plan
}

#[test]
fn the_room_is_counted_with_the_airport_that_goes() {
    let numbers = &mut numbers();
    let two = [leg("IAF", 19.0), leg("MAP", 19.5)];
    let approach = procedure(APPROACH.0, "BBBB", "KEY");
    // The same airport was added again behind the one that is stood for.
    let mut plan = points(10, numbers);
    let end = airport("BBBB", 20.0).airport;
    plan.add(end.clone(), numbers).unwrap();
    plan.load(approach, &two[..1], numbers).unwrap();
    plan.add(end, numbers).unwrap();
    assert_eq!(plan.legs().len(), 12);
    plan.load(approach, &two, numbers).unwrap();
    assert_eq!((plan.legs().len(), stood_for(&plan)), (12, Some("BBBB")));
    // Here none goes.
    let mut plan = points(12, numbers);
    let before = plan.clone();
    let refused = plan.load(approach, &two[..1], numbers);
    assert_eq!(refused, Err(PlanRefusal::Full));
    assert_eq!(plan, before);
}

#[test]
fn another_approach_stands_for_the_same_airport() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    load(&mut plan, APPROACH, "BBBB", numbers);
    // Another airport, one of the same name elsewhere, and another at the same place.
    for (ident, lat_deg) in [("CCCC", 5.0), ("BBBB", 4.5), ("DDDD", 4.0)] {
        let mut plan = plan.clone();
        plan.add(airport(ident, lat_deg).airport, numbers).unwrap();
        for _ in 0..2 {
            let all = ["AAAA", "ONE", "TWO", ident, "IAF"];
            assert_eq!(idents(&plan), all);
            assert_eq!(stood_for(&plan), Some("BBBB"));
            load(&mut plan, APPROACH, "BBBB", numbers);
        }
        plan.remove_part(Part::Approach).unwrap();
        assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", ident, "BBBB"]);
    }
}

/// An arrival stays whole, also where it ends at the airport itself.
#[test]
fn an_airport_that_belongs_to_the_arrival_is_not_that_of_the_row() {
    let numbers = &mut numbers();
    let to_airport = ProcedureLeg::to(airport("BBBB", 4.0).airport, FixRole::Enroute);
    let arrival = procedure(ARRIVAL.0, "CCCC", "KEY");
    let mut plan = Small::new(ROW);
    plan.add(fix("ONE", 1.0), numbers).unwrap();
    plan.load(arrival, core::slice::from_ref(&to_airport), numbers)
        .unwrap();
    load(&mut plan, APPROACH, "BBBB", numbers);
    assert_eq!(idents(&plan), ["ONE", "BBBB", "IAF"]);
    assert!(plan.stood_for().is_none());

    let mut plan = row(ROW, numbers);
    load(&mut plan, APPROACH, "BBBB", numbers);
    plan.load(arrival, &[to_airport], numbers).unwrap();
    plan.remove_part(Part::Approach).unwrap();
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "BBBB", "BBBB"]);
}

#[test]
fn it_stays_so_while_only_the_beginning_of_the_plan_is_set() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    load(&mut plan, APPROACH, "BBBB", numbers);
    let mut other = plan.clone();
    let begin = airport("DDDD", -1.0);
    plan.set_origin(Some(begin.clone()), numbers).unwrap();
    plan.set_destination(None, numbers).unwrap();
    let departure = procedure(DEPARTURE.0, "DDDD", "KEY");
    other
        .load_at(begin, departure, &[leg("OUT", -0.5)], numbers)
        .unwrap();
    for plan in [&mut plan, &mut other] {
        assert_eq!(stood_for(plan), Some("BBBB"));
        plan.remove_part(Part::Approach).unwrap();
        assert_eq!(idents(plan).last(), Some(&"BBBB"));
    }
}

#[test]
fn a_full_row_with_an_approach_still_gives_the_airport_back() {
    let numbers = &mut numbers();
    let end = airport("BBBB", 20.0).airport;
    let two = [leg("IAF", 19.0), leg("MAP", 19.5)];
    let mut plan = points(10, numbers);
    plan.add(end.clone(), numbers).unwrap();
    let approach = procedure(APPROACH.0, "BBBB", "KEY");
    plan.load(approach, &two, numbers).unwrap();
    assert_eq!(plan.legs().len(), 12);
    plan.invert().unwrap();
    assert_eq!(idents(&plan)[..2], ["BBBB", "P9"]);
    // With an end of its own the plan keeps the airport in its row, and has no room.
    let mut plan = points(11, numbers);
    plan.add(end, numbers).unwrap();
    let before = plan.clone();
    let approach = procedure(APPROACH.0, "CCCC", "KEY");
    let refused = plan.load_at(airport("CCCC", 21.0), approach, &two[..1], numbers);
    assert_eq!(refused, Err(PlanRefusal::Full));
    // Nor does an arrival take the airport out.
    let arrival = procedure(ARRIVAL.0, "BBBB", "KEY");
    let refused = plan.load(arrival, &two[..1], numbers);
    assert_eq!(refused, Err(PlanRefusal::Full));
    assert_eq!(plan, before);
}

#[test]
fn an_approach_does_not_hide_that_its_airport_was_not_found() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    let last = plan.legs()[3].id();
    plan.look_up(last, None).unwrap();
    load(&mut plan, APPROACH, "BBBB", numbers);
    assert!(plan.is_locked() && plan.stood_for().unwrap().is_locked());
    // It is kept so.
    let mut stored = StoredPlan::new();
    plan.store(&mut stored);
    let mut again = Small::new(ROW);
    again.restore(&stored, numbers).unwrap();
    load(&mut again, APPROACH, "BBBB", numbers);
    assert!(again.is_locked());
    let gone = numbers.next().unwrap();
    assert_eq!(plan.look_up(gone, None), Err(PlanRefusal::NoSuchLeg));
    // Found while the approach stands for it, it comes back where it is now.
    let moved = airport("BBBB", 4.1).airport;
    plan.look_up(last, Some(moved)).unwrap();
    assert!(!plan.is_locked());
    plan.remove_part(Part::Approach).unwrap();
    let leg = &plan.legs()[3];
    assert_eq!(leg.known_end(), Some(LatLon::new(4.1, 0.0)));
    assert_eq!((leg.id(), plan.is_locked()), (last, false));
}

#[test]
fn an_airport_that_does_not_come_back_locks_nothing() {
    let numbers = &mut numbers();
    let mut plan = row(ROW, numbers);
    plan.look_up(plan.legs()[3].id(), None).unwrap();
    load(&mut plan, APPROACH, "BBBB", numbers);
    // The row ends with the same airport again, which was found.
    plan.add(airport("BBBB", 4.0).airport, numbers).unwrap();
    assert!(!plan.is_locked());
    plan.remove_part(Part::Approach).unwrap();
    assert_eq!(idents(&plan), ["AAAA", "ONE", "TWO", "BBBB"]);
    assert!(!plan.is_locked());
}
