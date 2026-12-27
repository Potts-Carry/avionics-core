// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Points that are looked up again.

use super::*;
use crate::LegSource;

fn small(numbers: &mut Numbers) -> Small {
    let mut plan = Small::new(RULES);
    plan.set_origin(Some(airport("AAAA", 0.0)), numbers)
        .unwrap();
    plan.add(fix("ONE", 1.0), numbers).unwrap();
    plan.add(fix("TWO", 2.0), numbers).unwrap();
    plan
}

#[test]
fn a_point_that_is_not_found_stays_and_is_locked() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let before = plan.clone();
    let one = plan.legs()[1].id();
    plan.look_up(one, None).unwrap();
    assert!(plan.is_locked());
    let locked: Vec<_> = plan.legs().iter().map(PlanLeg::is_locked).collect();
    assert_eq!(locked, [false, true, false]);
    assert_eq!(plan.legs()[1].point(), before.legs()[1].point());
    // Found where it was, all is as before.
    plan.look_up(one, Some(fix("ONE", 1.0))).unwrap();
    assert_eq!(plan, before);
    // It can go instead.
    plan.look_up(one, None).unwrap();
    plan.remove(one).unwrap();
    assert!(!plan.is_locked());
}

#[test]
fn a_point_that_has_moved_takes_its_leg_along() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let one = plan.legs()[1].id();
    plan.look_up(one, Some(fix("ONE", 1.1))).unwrap();
    let leg = &plan.legs()[1];
    assert_eq!((leg.id(), leg.is_locked()), (one, false));
    assert_eq!(leg.known_end(), Some(LatLon::new(1.1, 0.0)));
    assert_eq!(leg.point().unwrap().at, LatLon::new(1.1, 0.0));
    let before = plan.clone();
    let off = plan.look_up(one, Some(fix("ONE", f64::NAN)));
    assert_eq!(off, Err(PlanRefusal::NotSound));
    let gone = numbers.next().unwrap();
    assert_eq!(plan.look_up(gone, None), Err(PlanRefusal::NoSuchLeg));
    assert_eq!(plan, before);
}

#[test]
fn an_end_is_locked_until_its_airport_is_found_or_exchanged() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let mut end = airport("BBBB", 4.0);
    end.runway = Some(runway("36", 3.9));
    plan.set_destination(Some(end), numbers).unwrap();
    let last = plan.legs()[3].id();
    plan.look_up(last, None).unwrap();
    assert!(plan.is_locked() && plan.legs()[3].is_locked());
    // An approach in its place does not hide that.
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    plan.load(approach, &approach_legs()[..3], numbers).unwrap();
    assert!(plan.is_locked());
    assert!(!plan.legs().iter().any(PlanLeg::is_locked));
    plan.remove_part(Part::Approach).unwrap();
    assert!(plan.legs()[3].is_locked());
    plan.look_up(last, Some(airport("BBBB", 4.1).airport))
        .unwrap();
    assert!(!plan.is_locked());
    let end = plan.destination().unwrap();
    assert_eq!(end.airport.at, LatLon::new(4.1, 0.0));
    assert_eq!(plan.legs()[3].known_end(), Some(LatLon::new(3.9, 0.0)));

    let first = plan.legs()[0].id();
    plan.look_up(first, None).unwrap();
    assert!(plan.legs()[0].is_locked());
    plan.set_origin(Some(airport("AAAA", 0.0)), numbers)
        .unwrap();
    assert!(!plan.is_locked());
}

#[test]
fn points_of_a_group_are_not_looked_up_by_themselves() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let departure = procedure(ProcedureKind::Departure, "AAAA", "KEY");
    plan.load(departure, &[leg("OUT", 0.5)], numbers).unwrap();
    let two = plan.legs()[3].id();
    let points = [fix("TWO", 2.0), fix("A", 2.1)];
    let route = Ident::new("V1").unwrap();
    plan.load_airway(two, route, &points, numbers).unwrap();
    plan.insert_along(two, -3.0, numbers).unwrap();
    let before = plan.clone();
    let mut refused = Vec::new();
    for leg in before.legs() {
        if plan.look_up(leg.id(), leg.point().cloned()) == Err(PlanRefusal::NotByItself) {
            refused.push(leg.clone());
        }
    }
    assert_eq!(plan, before);
    assert_eq!(refused.len(), 3);
    assert_eq!(refused[0].part(), Part::Departure);
    assert!(matches!(refused[1].source(), LegSource::Along(_)));
    assert!(matches!(refused[2].source(), LegSource::Airway(_)));
}
