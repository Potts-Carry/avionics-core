// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Airways in a plan.

use super::*;
use crate::LegSource;

const POINTS: PlanRules = PlanRules {
    turned_airway: TurnedAirway::BecomesPoints,
    ..RULES
};

const LEFT_OUT: PlanRules = PlanRules {
    inverting: Inverting::LeavesThemOut,
    ..RULES
};

fn along(names: &[&str]) -> Vec<NavPoint> {
    let named = names.iter().enumerate();
    named
        .map(|(at, name)| fix(name, 1.0 + at as f64 * 0.1))
        .collect()
}

fn id(plan: &Small, ident: &str) -> LegId {
    let place = idents(plan).iter().position(|there| *there == ident);
    plan.legs()[place.unwrap()].id()
}

fn route(name: &str) -> Ident {
    Ident::new(name).unwrap()
}

/// AAAA, ONE, V16 over A and B to C, LAST, BBBB.
fn plan_by(rules: PlanRules, numbers: &mut Numbers) -> Small {
    let mut plan = Small::new(rules);
    plan.set_origin(Some(airport("AAAA", 0.0)), numbers)
        .unwrap();
    plan.set_destination(Some(airport("BBBB", 4.0)), numbers)
        .unwrap();
    plan.add(fix("ONE", 1.0), numbers).unwrap();
    plan.add(fix("LAST", 3.0), numbers).unwrap();
    let points = along(&["ONE", "A", "B", "C"]);
    plan.load_airway(id(&plan, "ONE"), route("V16"), &points, numbers)
        .unwrap();
    assert_eq!(
        idents(&plan),
        ["AAAA", "ONE", "A", "B", "C", "LAST", "BBBB"]
    );
    plan
}

/// The names of the legs of the airway that `ident` lies in.
fn of(plan: &Small, ident: &str) -> Vec<std::string::String> {
    let airway = plan.airway(id(plan, ident));
    let places = airway.map_or(0..0, |airway| airway.places);
    let names = idents(plan);
    names[places].iter().copied().map(Into::into).collect()
}

fn refuses(
    plan: &mut Small,
    why: PlanRefusal,
    change: impl FnOnce(&mut Small) -> Result<(), PlanRefusal>,
) {
    let before = plan.clone();
    assert_eq!(change(plan), Err(why));
    assert_eq!(*plan, before);
}

#[test]
fn an_airway_is_one_group_behind_its_entry() {
    let numbers = &mut numbers();
    let mut plan = plan_by(RULES, numbers);
    for ident in ["A", "B", "C"] {
        assert_eq!(of(&plan, ident), ["A", "B", "C"]);
    }
    for ident in ["AAAA", "ONE", "LAST", "BBBB"] {
        assert_eq!(plan.airway(id(&plan, ident)), None);
        assert_eq!(
            plan.remove_airway(id(&plan, ident)),
            Err(PlanRefusal::NoAirway)
        );
    }
    let leg = plan.legs()[3].clone();
    assert!(matches!(leg.source(), LegSource::Airway(on) if on.route == route("V16")));
    // The same one again behind it is another one.
    let more = [fix("C", 1.3), fix("D", 1.4)];
    plan.load_airway(id(&plan, "C"), route("V16"), &more, numbers)
        .unwrap();
    assert_eq!(of(&plan, "C"), ["A", "B", "C"]);
    assert_eq!(of(&plan, "D"), ["D"]);
    plan.remove_airway(id(&plan, "B")).unwrap();
    assert_eq!(idents(&plan), ["AAAA", "ONE", "D", "LAST", "BBBB"]);
}

#[test]
fn an_airway_that_does_not_join_or_does_not_fit_is_refused() {
    let numbers = &mut numbers();
    let mut plan = plan_by(RULES, numbers);
    let last = id(&plan, "LAST");
    let moved = [fix("LAST", 3.1), fix("X", 3.2)];
    let off = [fix("LAST", 3.0), fix("X", f64::NAN)];
    let long: Vec<_> = (0..7).map(|at| fix("LAST", 3.0 + f64::from(at))).collect();
    for (points, why) in [
        (&along(&["ONE", "A"])[..], PlanRefusal::AirwayNotJoined),
        (&moved, PlanRefusal::AirwayNotJoined),
        (&off[..1], PlanRefusal::AirwayNotJoined),
        (&[], PlanRefusal::AirwayNotJoined),
        (&off, PlanRefusal::NotSound),
        (&long, PlanRefusal::Full),
    ] {
        refuses(&mut plan, why, |plan| {
            plan.load_airway(last, route("V1"), points, numbers)
        });
    }
    let end = id(&plan, "BBBB");
    let behind = [fix("BBBB", 4.0), fix("X", 5.0)];
    refuses(&mut plan, PlanRefusal::EndsThere, |plan| {
        plan.load_airway(end, route("V1"), &behind, numbers)
    });
    let few = &mut Numbers::nearly_given(1);
    refuses(&mut plan, PlanRefusal::NoNumber, |plan| {
        plan.load_airway(last, route("V1"), &long[..3], few)
    });
    // Exactly full is not too much.
    plan.load_airway(last, route("V1"), &long[..6], numbers)
        .unwrap();
    assert_eq!(plan.legs().len(), 12);
}

#[test]
fn a_point_between_makes_two_of_it_until_it_goes() {
    let numbers = &mut numbers();
    let mut plan = plan_by(RULES, numbers);
    let before = Some(id(&plan, "B"));
    plan.insert(fix("MINE", 1.15), before, numbers).unwrap();
    assert_eq!(of(&plan, "A"), ["A"]);
    assert_eq!(of(&plan, "C"), ["B", "C"]);
    assert_eq!(plan.airway(id(&plan, "MINE")), None);
    plan.remove(id(&plan, "MINE")).unwrap();
    assert_eq!(of(&plan, "B"), ["A", "B", "C"]);
    plan.remove(id(&plan, "B")).unwrap();
    assert_eq!(of(&plan, "C"), ["A", "C"]);
}

#[test]
fn points_along_the_way_do_not_divide_it() {
    let numbers = &mut numbers();
    let mut plan = plan_by(RULES, numbers);
    for ident in ["ONE", "A", "C"] {
        plan.insert_along(id(&plan, ident), 2.0, numbers).unwrap();
    }
    let names = [
        "AAAA", "ONE", "ONE", "A", "A", "B", "C", "C", "LAST", "BBBB",
    ];
    assert_eq!(idents(&plan), names);
    let airway = plan.airway(id(&plan, "B")).unwrap();
    assert_eq!(airway.places, 3..7);
    // The one between A and B lies in it, and those before and behind do not.
    let lie_in_it = |place: usize| plan.airway(plan.legs()[place].id()).is_some();
    let all: Vec<_> = (0..10).filter(|place| lie_in_it(*place)).collect();
    assert_eq!(all, [3, 4, 5, 6]);
    plan.remove_airway(id(&plan, "B")).unwrap();
    assert_eq!(idents(&plan), ["AAAA", "ONE", "ONE", "C", "LAST", "BBBB"]);
}

#[test]
fn it_is_loaded_again_whole_or_becomes_points() {
    let numbers = &mut numbers();
    let mut plan = plan_by(RULES, numbers);
    plan.remove(id(&plan, "B")).unwrap();
    let (first, last) = (id(&plan, "A"), id(&plan, "LAST"));
    let points = [
        fix("ONE", 1.0),
        fix("NEW", 1.05),
        fix("B", 1.2),
        fix("C", 1.31),
    ];
    let wrong_exit = &points[..3];
    let wrong_entry = &points[1..];
    for points in [wrong_exit, wrong_entry, &[]] {
        refuses(&mut plan, PlanRefusal::AirwayNotJoined, |plan| {
            plan.renew_airway(first, points, numbers)
        });
    }
    refuses(&mut plan, PlanRefusal::NoAirway, |plan| {
        plan.renew_airway(last, &points, numbers)
    });
    // As many legs as the plan has room for once the old ones have gone.
    let mut long = points.to_vec();
    long.splice(
        1..1,
        (0..5).map(|at| fix("ANY", 1.001 + f64::from(at) * 0.01)),
    );
    let mut full = plan.clone();
    full.renew_airway(first, &long, numbers).unwrap();
    assert_eq!(full.legs().len(), 12);
    long.insert(1, fix("ANY", 1.0));
    refuses(&mut plan, PlanRefusal::Full, |plan| {
        plan.renew_airway(first, &long, numbers)
    });
    plan.renew_airway(first, &points, numbers).unwrap();
    assert_eq!(of(&plan, "B"), ["NEW", "B", "C"]);
    assert_eq!(plan.legs()[4].point().unwrap().at, fix("C", 1.31).at);
    assert_eq!(plan.legs().last().unwrap().part(), Part::Destination);
    plan.insert_along(id(&plan, "NEW"), 2.0, numbers).unwrap();
    let names = idents(&plan).len();
    plan.loosen_airway(id(&plan, "NEW")).unwrap();
    assert_eq!(idents(&plan).len(), names);
    // Only the point along the way is still one.
    let own = |leg: &&PlanLeg| *leg.source() == LegSource::Own;
    assert_eq!(plan.legs().iter().filter(own).count(), names - 1);
    let b = id(&plan, "B");
    refuses(&mut plan, PlanRefusal::NoAirway, |plan| {
        plan.loosen_airway(b)
    });
}

#[test]
fn it_becomes_a_part_of_an_arrival_that_it_is_put_into() {
    let numbers = &mut numbers();
    let mut plan = plan_by(RULES, numbers);
    let arrival = procedure(ProcedureKind::Arrival, "BBBB", "KEY");
    plan.load(arrival, &[leg("INA", 3.1), leg("INB", 3.2)], numbers)
        .unwrap();
    let points = [fix("INA", 3.1), fix("X", 3.15)];
    plan.load_airway(id(&plan, "INA"), route("V1"), &points, numbers)
        .unwrap();
    assert_eq!(plan.part(Part::Arrival).len(), 3);
    let is_changed = |plan: &Small| {
        plan.procedure(ProcedureKind::Arrival)
            .is_some_and(|arrival| arrival.is_changed)
    };
    assert!(is_changed(&plan));
    // With all else of the arrival gone, the airway takes it along.
    plan.remove(id(&plan, "INA")).unwrap();
    plan.remove(id(&plan, "INB")).unwrap();
    plan.remove_airway(id(&plan, "X")).unwrap();
    assert_eq!(plan.procedure(ProcedureKind::Arrival), None);
}

#[test]
fn turned_round_it_is_entered_where_it_was_left() {
    let numbers = &mut numbers();
    let mut plan = plan_by(RULES, numbers);
    plan.insert_along(id(&plan, "A"), 2.0, numbers).unwrap();
    plan.invert().unwrap();
    let names = ["BBBB", "LAST", "C", "B", "A", "A", "ONE", "AAAA"];
    assert_eq!(idents(&plan), names);
    assert_eq!(plan.airway(id(&plan, "B")).unwrap().places, 3..7);
    let way = |plan: &Small| {
        let mut legs = plan.legs().iter();
        legs.find_map(|leg| match leg.source() {
            LegSource::Along(way) => Some(way.nm),
            _ => None,
        })
    };
    assert_eq!(way(&plan), Some(-2.0));
    assert!(matches!(plan.legs()[4].source(), LegSource::Along(_)));

    let mut plan = plan_by(POINTS, numbers);
    plan.invert().unwrap();
    assert!(
        plan.legs()
            .iter()
            .all(|leg| *leg.source() == LegSource::Own)
    );

    // Entered at the origin, it is left one point earlier.
    let mut plan = plan_by(LEFT_OUT, numbers);
    let points = [airport("AAAA", 0.0).airport, fix("X", 0.1), fix("Y", 0.2)];
    plan.load_airway(id(&plan, "AAAA"), route("V2"), &points, numbers)
        .unwrap();
    plan.invert().unwrap();
    let names = ["BBBB", "LAST", "C", "B", "A", "ONE", "Y", "X", "AAAA"];
    assert_eq!(idents(&plan), names);
    assert_eq!(of(&plan, "A"), ["B", "A", "ONE"]);
    assert_eq!(of(&plan, "X"), ["X"]);
}
