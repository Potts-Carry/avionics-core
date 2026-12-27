// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Holds, and legs that end at something else than a point.

use avionics_base::legs::{Fix, Length, Side};

use super::*;

/// From AAAA along these legs, the first of which is active.
fn departure(legs: &[ProcedureLeg]) -> Flight {
    let mut plan = Small::new(RULES, UnitNumber::ONLY);
    let loaded = procedure(ProcedureKind::Departure, "AAAA", "KEY");
    plan.change(NOWHERE, |plan, numbers| {
        plan.load_at(airport("AAAA", 0.0), loaded, legs, numbers)
    })
    .unwrap();
    activate(&mut plan, 1, NOWHERE);
    Flight::new(plan, 0.0, 0.0, 0.0)
}

/// A leg of the kind `code` at or from the fix `ident` twelve miles to the north.
fn coded(code: Code, ident: &str) -> ProcedureLeg {
    let there = fix(ident, 0.2);
    let given = Given {
        fix: Some(Fix {
            ident: there.ident,
            at: there.at,
        }),
        course_deg: Some(0.0),
        turn: Some(Side::Right),
        length: Some(Length::Distance(4.0)),
        altitude_ft: Some(1_000.0),
        ..Given::default()
    };
    ProcedureLeg {
        leg: Leg::coded(code, &given).unwrap(),
        point: Some(there),
    }
}

#[test]
fn an_aircraft_that_is_put_out_of_its_hold_goes_back_to_it() {
    for leaves in [false, true] {
        let hold = coded(Code::Hm, "HOLDS");
        let mut flight = departure(&[leg("HOLDS", 0.2), hold, leg("BEHIND", 0.5)]);
        flight.fly(13.0);
        assert_eq!(flight.plan.waits(), Some(Waits::Holding));
        if leaves {
            flight.command(&PlanCommand::GoOn);
            flight.look();
        }
        // Twelve miles south of the fix, and to the west.
        (flight.at, flight.track_deg) = (LatLon::new(0.0, -0.05), 0.0);
        flight.look();
        let guidance = flight.plan.guidance(flight.at).unwrap();
        assert!(guidance.across_nm.unwrap().abs() < 0.01, "{guidance:?}");
        let fix = LatLon::new(0.2, 0.0);
        while flight.at.distance_nm(fix) > 0.1 {
            assert!(flight.fly(STEP_NM).is_empty());
            assert!(flight.at.lat_deg < 0.21, "past the fix");
        }
        let (goal, waits) = if leaves {
            (names(["BEHIND"]), None)
        } else {
            (names([]), Some(Waits::Holding))
        };
        assert_eq!(flight.fly(2.0), goal);
        assert_eq!(flight.plan.waits(), waits);
    }
}

#[test]
fn a_hold_is_flown_until_the_crew_leaves_it() {
    let hold = coded(Code::Hm, "HOLDS");
    let mut flight = departure(&[leg("HOLDS", 0.2), hold, leg("BEHIND", 0.5)]);
    assert_eq!(flight.fly(13.0), names(["HOLDS"]));
    assert_eq!(flight.plan.waits(), Some(Waits::Holding));
    assert_eq!(flight.fly(40.0), names([]));
    assert!(flight.plan.flown().unwrap().is_holding());
    // On the way outbound the turn back begins at once, and is drawn a single time.
    while flight.plan.guidance(flight.at).unwrap().to_go_nm < 7.0 {
        flight.fly(STEP_NM);
    }
    let round = flight.plan.flown().unwrap().row().clone();
    flight.command(&PlanCommand::GoOn);
    flight.look();
    assert_eq!(flight.plan.waits(), None);
    let back = flight.plan.flown().unwrap().row().clone();
    assert_ne!(back, round);
    flight.fly(5.0 * STEP_NM);
    assert_eq!(*flight.plan.flown().unwrap().row(), back);
    assert_eq!(flight.fly(14.0), names(["BEHIND"]));
}

#[test]
fn a_hold_that_is_flown_once_goes_on_while_the_plan_is_stopped() {
    let legs = [
        leg("HOLDS", 0.2),
        coded(Code::Hf, "HOLDS"),
        leg("BEHIND", 0.5),
    ];
    let mut flight = departure(&legs);
    assert_eq!(flight.fly(13.0), names(["HOLDS"]));
    assert_eq!(flight.plan.waits(), None);
    flight.command(&PlanCommand::Stop);
    assert_eq!(flight.fly(40.0), names([]));
    // Its line has an end at each round, which is not the end of the hold.
    let mut is_past = false;
    for _ in 0..1_000 {
        flight.fly(STEP_NM);
        is_past = flight.plan.guidance(flight.at).unwrap().to_go_nm < 0.0;
        if is_past {
            break;
        }
    }
    assert!(is_past);
    flight.command(&PlanCommand::GoOn);
    assert!(flight.plan.flown().unwrap().is_holding());
    assert_eq!(flight.fly(16.0), names(["BEHIND"]));
}

#[test]
fn a_leg_that_ends_at_an_altitude_waits_for_it() {
    // One leads away from its fix, the other from wherever it begins.
    for code in [Code::Fa, Code::Ca] {
        let mut flight = departure(&[coded(code, "CLIMB"), leg("ONE", 0.5)]);
        flight.altitude_ft = Some(500.0);
        assert_eq!(flight.fly(5.0), names([]));
        assert_eq!(flight.plan.waits(), Some(Waits::ForAltitude));
        let guidance = flight.plan.guidance(flight.at).unwrap();
        assert!(guidance.to_go_nm > 0.0);
        assert_eq!(guidance.is_to, code == Code::Ca);
        // The crew can end it before, as it has to where no altitude is known.
        let mut ended = flight.clone();
        ended.altitude_ft = None;
        ended.command(&PlanCommand::GoOn);
        assert_eq!(ended.goal(), "ONE");
        flight.altitude_ft = Some(1_000.0);
        assert!(flight.step().active_changed);
        assert_eq!(flight.goal(), "ONE");
    }
}

#[test]
fn a_stopped_leg_without_a_point_stays_stopped_when_the_plan_changes() {
    let mut flight = departure(&[coded(Code::Ca, ""), leg("ONE", 0.5)]);
    flight.look();
    flight.command(&PlanCommand::Stop);
    flight.command(&PlanCommand::Insert {
        point: fix("LAST", 0.8),
        before: None,
    });
    assert_eq!(flight.plan.waits(), Some(Waits::Stopped));
}

#[test]
fn no_corner_is_cut_at_the_missed_approach_point() {
    let mut legs = approach_legs();
    let east = point("EAST", PointKind::Fix, 4.0, 0.3);
    legs[3] = ProcedureLeg::to(east, FixRole::Missed);
    let mut plan = small();
    let loaded = procedure(ProcedureKind::Approach, "BBBB", "KEY");
    plan.change(NOWHERE, |plan, numbers| plan.load(loaded, &legs, numbers))
        .unwrap();
    activate(&mut plan, 5, NOWHERE);
    let mut flight = Flight::new(plan, 3.95, 0.0, 0.0);
    flight.fly(4.0);
    assert_eq!(flight.plan.waits(), Some(Waits::AtMissedPoint));
    assert!(flight.at.lat_deg > 4.01 && flight.at.lon_deg.abs() < 0.001);
}

/// Such an arrival names its airport, but does not lead there. An approach that stands for the
/// last airport takes nothing out of it.
#[test]
fn an_arrival_that_ends_with_vectors_waits_for_the_crew_and_not_over_the_airport() {
    let rules = PlanRules {
        procedure_airport: crate::ProcedureAirport::ApproachStandsForLast,
        ..RULES
    };
    let mut vectors = coded(Code::Vm, "BBBB");
    vectors.point = Some(airport("BBBB", 0.2).airport);
    let arrival = procedure(ProcedureKind::Arrival, "BBBB", "IN");
    let approach = procedure(ProcedureKind::Approach, "BBBB", "KEY");
    for has_airport in [false, true] {
        let mut plan = Small::new(rules, UnitNumber::ONLY);
        plan.change(NOWHERE, |plan, numbers| {
            plan.add(fix("AAAA", -0.2), numbers)?;
            if has_airport {
                plan.add(airport("BBBB", 0.2).airport, numbers)?;
            }
            let legs = [leg("LAST", 0.0), vectors.clone()];
            plan.load(arrival, &legs, numbers)?;
            plan.load(approach, &[leg("IAF", 0.5)], numbers)
        })
        .unwrap();
        assert_eq!(idents(plan.plan()), ["AAAA", "LAST", "BBBB", "IAF"]);
        activate(&mut plan, 1, NOWHERE);
        let mut flight = Flight::new(plan, -0.1, 0.0, 0.0);
        assert_eq!(flight.fly(7.0), names(["BBBB"]));
        assert_eq!(flight.plan.waits(), Some(Waits::ForCrew));
        // It keeps the heading, past the airport as well.
        assert_eq!(flight.fly(40.0), names([]));
        assert_eq!(flight.plan.waits(), Some(Waits::ForCrew));
        flight.command(&PlanCommand::GoOn);
        assert_eq!(flight.goal(), "IAF");
    }
}

#[test]
fn no_turn_is_told_of_behind_an_end_that_is_no_place_yet() {
    let mut east = coded(Code::Vm, "");
    let given = Given {
        course_deg: Some(90.0),
        ..Given::default()
    };
    east.leg = Leg::coded(Code::Vm, &given).unwrap();
    // Up to an altitude, and then onto a heading: where that will be nobody knows.
    let mut flight = departure(&[coded(Code::Ca, ""), east]);
    flight.look();
    assert_eq!(flight.plan.waits(), Some(Waits::ForAltitude));
    assert_eq!(flight.plan.turn_ahead(&flight.moving()), None);
}

#[test]
fn a_gap_over_the_fix_of_a_hold_does_not_leave_it() {
    let hold = coded(Code::Hm, "HOLDS");
    let mut flight = departure(&[leg("HOLDS", 0.2), hold, leg("BEHIND", 0.5)]);
    flight.fly(13.0);
    // Once round, on the way inbound: north, as the leg behind the hold.
    while wrap_180(flight.track_deg).abs() < 90.0 {
        flight.fly(STEP_NM);
    }
    while wrap_180(flight.track_deg).abs() > 0.5 {
        flight.fly(STEP_NM);
    }
    flight.fly(2.0);
    flight.at = LatLon::new(0.23, 0.0);
    flight.look();
    assert_eq!(flight.plan.waits(), Some(Waits::Holding));
}
