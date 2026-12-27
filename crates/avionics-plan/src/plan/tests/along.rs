// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Points along the way of a plan.

use avionics_base::legs::{Code, Given, Path};

use super::*;
use crate::LegSource;

/// ONE, TWO and THREE to the north, a tenth of a degree or six miles apart, behind AAAA.
fn row(numbers: &mut Numbers) -> Small {
    let mut plan = Small::new(RULES);
    plan.set_origin(Some(airport("AAAA", 0.9)), numbers)
        .unwrap();
    plan.set_destination(Some(airport("BBBB", 1.4)), numbers)
        .unwrap();
    for (ident, lat_deg) in [("ONE", 1.0), ("TWO", 1.1), ("THREE", 1.2)] {
        plan.add(fix(ident, lat_deg), numbers).unwrap();
    }
    plan
}

fn put(plan: &mut Small, place: usize, nm: f64, numbers: &mut Numbers) -> Result<(), PlanRefusal> {
    let of = plan.legs()[place].id();
    let before = plan.clone();
    let done = plan.insert_along(of, nm, numbers);
    if done.is_err() {
        assert_eq!(*plan, before);
    }
    done
}

#[test]
fn a_point_lies_at_its_distance_before_or_behind_another() {
    let numbers = &mut numbers();
    let mut plan = row(numbers);
    put(&mut plan, 2, -2.5, numbers).unwrap();
    put(&mut plan, 3, 4.0, numbers).unwrap();
    let names = ["AAAA", "ONE", "TWO", "TWO", "TWO", "THREE", "BBBB"];
    assert_eq!(idents(&plan), names);
    let of = Ident::new("TWO").unwrap();
    let two = LatLon::new(1.1, 0.0);
    for (place, nm) in [(2, -2.5), (4, 4.0)] {
        let leg = &plan.legs()[place];
        let point = leg.point().unwrap();
        assert!((point.at.distance_nm(two) - f64::abs(nm)).abs() < 1e-6);
        assert!((point.at.lat_deg - 1.1) * nm > 0.0);
        assert!(point.at.lon_deg.abs() < 1e-9);
        assert_eq!(leg.part(), Part::Enroute);
        let LegSource::Along(way) = leg.source() else {
            panic!("it does not tell that it lies along the way");
        };
        assert_eq!((way.of, way.nm), (of, nm));
    }
    // The way is as long as before, and the point stays when the other goes.
    let whole = plan.distance(0..7).nm;
    assert!((whole - row(numbers).distance(0..5).nm).abs() < 1e-6);
    let at = plan.legs()[4].point().unwrap().at;
    plan.remove(plan.legs()[3].id()).unwrap();
    assert_eq!(plan.legs()[3].point().unwrap().at, at);
}

#[test]
fn it_has_to_lie_on_the_leg_beside_that_point() {
    let numbers = &mut numbers();
    let mut plan = row(numbers);
    // Six miles are a little less than a tenth of a degree, and 6.1 are more.
    put(&mut plan, 2, 5.9, numbers).unwrap();
    for (place, nm) in [
        (1, 6.1),
        (1, -6.1),
        (1, 0.0),
        (1, f64::NAN),
        (1, f64::INFINITY),
        (0, -1.0),
        (5, 1.0),
    ] {
        let done = put(&mut plan, place, nm, numbers);
        assert_eq!(done, Err(PlanRefusal::NotOnWay), "{place} {nm}");
    }
    let gone = numbers.next().unwrap();
    assert_eq!(
        plan.insert_along(gone, 1.0, numbers),
        Err(PlanRefusal::NoSuchLeg)
    );
    put(&mut plan, 1, 3.0, numbers).unwrap();
    assert_eq!(
        put(&mut plan, 1, 3.0, numbers),
        Err(PlanRefusal::NotOnWay),
        "the leg behind ONE ends there now"
    );
    // Nor does it lie where the leg begins, as nearly as that can be reckoned.
    let nm = plan.figures().nth(2).unwrap().nm.unwrap();
    assert_eq!(
        put(&mut plan, 2, 1e-9 - nm, numbers),
        Err(PlanRefusal::NotOnWay)
    );
    let few = &mut Numbers::nearly_given(0);
    assert_eq!(put(&mut plan, 1, 1.0, few), Err(PlanRefusal::NoNumber));
}

#[test]
fn it_goes_into_the_part_that_its_leg_is_in() {
    let numbers = &mut numbers();
    let mut plan = row(numbers);
    let departure = procedure(ProcedureKind::Departure, "AAAA", "KEY");
    plan.load(departure, &[leg("OUTA", 0.93), leg("OUTB", 0.96)], numbers)
        .unwrap();
    // Before the first leg of the departure, within it, and behind it.
    put(&mut plan, 0, 1.0, numbers).unwrap();
    put(&mut plan, 3, -1.0, numbers).unwrap();
    put(&mut plan, 4, 1.0, numbers).unwrap();
    let parts: Vec<_> = plan.legs().iter().map(PlanLeg::part).collect();
    let [origin, before, out, enroute] = [
        Part::Origin,
        Part::BeforeDeparture,
        Part::Departure,
        Part::Enroute,
    ];
    assert_eq!(
        parts[..7],
        [origin, before, out, out, out, enroute, enroute]
    );
    let departure = plan.procedure(ProcedureKind::Departure).unwrap();
    assert!(departure.is_changed);
}

#[test]
fn in_an_approach_it_lies_before_the_final_fix() {
    let numbers = &mut numbers();
    let mut plan = Small::new(RULES);
    plan.set_destination(Some(airport("BBBB", 4.0)), numbers)
        .unwrap();
    plan.add(fix("ONE", 3.5), numbers).unwrap();
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    plan.load(approach, &approach_legs(), numbers).unwrap();
    // ONE, IAFIX, FAFIX, RW36, HOLDS and the hold there.
    for (place, nm) in [(2, -1.0), (2, 1.0), (3, -1.0), (3, 1.0), (4, -1.0)] {
        let done = put(&mut plan, place, nm, numbers);
        assert_eq!(done, Err(PlanRefusal::PartOfApproach), "{place} {nm}");
    }
    put(&mut plan, 1, 2.0, numbers).unwrap();
    assert_eq!(plan.part(Part::Approach).len(), 6);
    put(&mut plan, 1, -2.0, numbers).unwrap();
    assert_eq!(plan.part(Part::Enroute).len(), 2);
    assert_eq!(
        idents(&plan)[..5],
        ["ONE", "IAFIX", "IAFIX", "IAFIX", "FAFIX"]
    );
}

#[test]
fn on_a_missed_approach_that_stayed_it_does_not_lie() {
    let numbers = &mut numbers();
    let mut plan = Small::new(RULES);
    plan.set_destination(Some(airport("BBBB", 4.0)), numbers)
        .unwrap();
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    let mut legs = approach_legs();
    legs.insert(4, ProcedureLeg::to(fix("MORE", 4.4), FixRole::Missed));
    plan.load(approach, &legs, numbers).unwrap();
    plan.put((approach, &approach_legs()), None, Some(6), numbers)
        .unwrap();
    let names = ["HOLDS", "MORE", "HOLDS", "IAFIX", "FAFIX"];
    assert_eq!(idents(&plan)[..5], names);
    for (place, nm) in [(0, 1.0), (1, -1.0)] {
        let done = put(&mut plan, place, nm, numbers);
        assert_eq!(done, Err(PlanRefusal::PartOfApproach), "{place} {nm}");
    }
}

#[test]
fn it_lies_on_no_arc_and_beside_no_leg_without_a_point() {
    let numbers = &mut numbers();
    let mut plan = row(numbers);
    let mut arc = leg("OUTB", 0.96);
    let given = Given {
        fix: arc.leg.fix().copied(),
        centre: Some(LatLon::new(0.945, 0.0)),
        turn: Some(Side::Right),
        ..Given::default()
    };
    arc.leg = Leg::coded(Code::Rf, &given).unwrap();
    let departure = procedure(ProcedureKind::Departure, "AAAA", "KEY");
    let legs = [leg("OUTA", 0.93), arc];
    plan.load(departure, &legs, numbers).unwrap();
    assert!(matches!(plan.legs()[2].leg().path(), Path::Arc { .. }));
    assert_eq!(put(&mut plan, 2, -0.5, numbers), Err(PlanRefusal::NotOnWay));
    assert_eq!(put(&mut plan, 1, 0.5, numbers), Err(PlanRefusal::NotOnWay));
    put(&mut plan, 2, 0.5, numbers).unwrap();
}
