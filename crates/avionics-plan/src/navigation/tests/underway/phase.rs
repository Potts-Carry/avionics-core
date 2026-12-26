// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The phases of a flight, and the turn that comes next.

use avionics_base::legs::{Side, turn_bank_deg};

use super::*;
use crate::{FlightPhase, MissedApproach, PhaseReach, ProcedureAirport};

const REACH: PhaseReach = PhaseReach {
    terminal_nm: 30.0,
    approach_nm: 2.0,
};

/// `nm` south of a latitude.
fn before(lat_deg: f64, nm: f64) -> LatLon {
    LatLon::new(lat_deg, 0.0).moved(180.0, nm)
}

/// With the approach to BBBB: IAFIX, FAFIX, RW36, HOLDS and the hold there.
fn with_approach(rules: PlanRules) -> Small {
    let mut plan = small_by(rules);
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    plan.load(NOWHERE, approach, None, &approach_legs())
        .unwrap();
    plan
}

#[test]
fn the_phase_follows_the_distance_to_the_airports_and_the_leg() {
    use FlightPhase::{Approach, Enroute, MissedApproach, Terminal};
    let mut plan = with_approach(RULES);
    assert_eq!(plan.phase(before(1.0, 0.0), &REACH), None);
    let near = LatLon::new(0.0, 0.0).moved(0.0, 29.9);
    let away = LatLon::new(0.0, 0.0).moved(0.0, 30.1);
    for (place, at, phase) in [
        (1, near, Terminal),
        (1, away, Enroute),
        (2, before(4.0, 30.1), Enroute),
        (2, before(4.0, 29.9), Terminal),
        // An approach is no leg between airports, however far it begins.
        (3, before(2.0, 0.0), Terminal),
        (4, before(3.9, 2.1), Terminal),
        (4, before(3.9, 1.9), Approach),
        // Behind the final fix, however long the way is.
        (5, before(3.9, 0.0), Approach),
        (6, before(4.1, 0.0), MissedApproach),
        (7, before(4.3, 0.0), MissedApproach),
    ] {
        activate(&mut plan, place, Here { at: Some(at) });
        assert_eq!(plan.phase(at, &REACH), Some(phase), "{place}");
    }
}

#[test]
fn a_runway_flown_direct_to_from_afar_is_no_approach_yet() {
    let mut plan = with_approach(RULES);
    let far = before(4.0, 20.0);
    let command = PlanCommand::DirectTo {
        leg: id(&plan, 5),
        direct: Direct::default(),
    };
    assert!(carry_out(&mut plan, &command, &Here { at: Some(far) }).is_ok());
    assert_eq!(plan.phase(far, &REACH), Some(FlightPhase::Terminal));
    let near = before(4.0, 1.9);
    assert_eq!(plan.phase(near, &REACH), Some(FlightPhase::Approach));
    // Beyond it, where the plan waits for the crew.
    let mut flight = Flight::new(plan, 3.99, 0.0, 0.0);
    assert!(flight.fly(5.0).is_empty());
    assert_eq!(flight.plan.waits(), Some(Waits::AtMissedPoint));
    let phase = flight.plan.phase(flight.at, &REACH);
    assert_eq!(phase, Some(FlightPhase::Approach));
}

#[test]
fn an_airport_outside_the_plan_has_a_terminal_area_too() {
    let mut plan = small();
    let command = PlanCommand::DirectToPoint {
        point: airport("CCCC", 2.0).airport,
        direct: Direct::default(),
    };
    let far = before(2.0, 40.0);
    assert!(carry_out(&mut plan, &command, &Here { at: Some(far) }).is_ok());
    assert_eq!(plan.phase(far, &REACH), Some(FlightPhase::Enroute));
    let near = before(2.0, 20.0);
    assert_eq!(plan.phase(near, &REACH), Some(FlightPhase::Terminal));
}

#[test]
fn an_approach_without_a_final_fix_begins_near_its_runway() {
    let mut plan = Small::new(ROW, UnitNumber::ONLY);
    let legs = [
        ProcedureLeg::to(fix("IAFIX", 3.0), FixRole::Initial),
        ProcedureLeg::to(fix("RW36", 4.0), FixRole::MissedApproachPoint),
    ];
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    let filled = plan.change(NOWHERE, |plan, numbers| {
        plan.add(fix("ONE", 3.2), numbers)?;
        plan.load(approach, &legs, numbers)
    });
    filled.unwrap();
    // The plan has no point for the airport. Its missed approach point tells where that is.
    let at = before(3.2, 0.0);
    let reach = PhaseReach {
        terminal_nm: 50.0,
        ..REACH
    };
    activate(&mut plan, 0, Here { at: Some(at) });
    assert_eq!(plan.phase(at, &reach), Some(FlightPhase::Terminal));
    assert_eq!(plan.phase(at, &REACH), Some(FlightPhase::Enroute));
    for (nm, phase) in [(2.1, FlightPhase::Terminal), (1.9, FlightPhase::Approach)] {
        let at = before(4.0, nm);
        activate(&mut plan, 2, Here { at: Some(at) });
        assert_eq!(plan.phase(at, &REACH), Some(phase));
    }
}

#[test]
fn a_destination_behind_an_approach_has_its_terminal_area() {
    let mut plan = small();
    let legs = [ProcedureLeg::to(fix("VISUAL", 3.0), FixRole::Initial)];
    let approach = procedure(ProcedureKind::Approach, "BBBB", "VIS");
    plan.load(NOWHERE, approach, None, &legs).unwrap();
    let at = before(4.0, 20.0);
    activate(&mut plan, 2, Here { at: Some(at) });
    assert_eq!(plan.phase(at, &REACH), Some(FlightPhase::Terminal));
}

/// From AAAA to the north, and at ONE to the east.
fn corner() -> Flight {
    let mut plan = Small::new(RULES, UnitNumber::ONLY);
    let filled = plan.change(NOWHERE, |plan, numbers| {
        plan.set_origin(Some(airport("AAAA", 0.0)), numbers)?;
        plan.add(fix("ONE", 0.5), numbers)?;
        plan.add(point("EAST", PointKind::Fix, 0.5, 0.5), numbers)
    });
    filled.unwrap();
    activate(&mut plan, 1, NOWHERE);
    Flight::new(plan, 0.2, 0.0, 0.0)
}

#[test]
fn the_turn_ahead_is_told_with_the_bank_it_takes() {
    let mut flight = corner();
    let moving = flight.moving();
    assert_eq!(
        flight.plan.turn_ahead(&moving),
        None,
        "nothing is flown yet"
    );
    flight.look();
    let turn = flight.plan.turn_ahead(&moving).unwrap();
    assert_eq!(turn.side, Side::Right);
    close(turn.by_deg / 45.0, 1.0);
    close(turn.bank_deg, turn_bank_deg(120.0, PACE.radius_nm()));
    // The corner is cut by one radius before the fix, as it turns by a right angle.
    let to_fix = flight.at.distance_nm(LatLon::new(0.5, 0.0));
    close(turn.to_go_nm, to_fix - PACE.radius_nm());
    // Faster, and with a wind, the same turn takes more bank.
    let mut faster = moving;
    faster.pace.airspeed_kt = 150.0;
    faster.pace.wind.kt = 20.0;
    let steeper = flight.plan.turn_ahead(&faster).unwrap();
    close(steeper.bank_deg, turn_bank_deg(170.0, PACE.radius_nm()));
    // It comes nearer, and once it is flown it is not ahead any more.
    assert!(flight.fly(5.0).is_empty());
    let nearer = flight.plan.turn_ahead(&flight.moving()).unwrap();
    assert!((nearer.to_go_nm - (turn.to_go_nm - 5.0)).abs() < 0.05);
    assert!(flight.fly(nearer.to_go_nm + 0.1).is_empty());
    assert_eq!(flight.plan.turn_ahead(&flight.moving()), None);
    // The last leg leads into no turn.
    assert_eq!(flight.fly(2.0), names(["EAST"]));
    flight.fly(2.0);
    assert_eq!(flight.plan.turn_ahead(&flight.moving()), None);
}

#[test]
fn a_hold_has_no_turn_ahead() {
    let mut plan = with_approach(RULES);
    activate(&mut plan, 7, NOWHERE);
    let mut flight = Flight::new(plan, 4.2, 0.0, 0.0);
    flight.look();
    assert!(flight.plan.flown().unwrap().row().segments.len() > 1);
    assert_eq!(flight.plan.turn_ahead(&flight.moving()), None);
}

#[test]
fn a_missed_approach_that_is_chosen_early_follows_the_final_course() {
    let mut plan = with_approach(RULES);
    activate(&mut plan, 4, NOWHERE);
    let mut flight = Flight::new(plan, 3.8, 0.0, 0.0);
    flight.look();
    let revision = flight.plan.revision();
    flight.command(&PlanCommand::GoMissed);
    assert!(flight.plan.goes_missed());
    assert_ne!(flight.plan.revision(), revision);
    flight.refused(&PlanCommand::GoMissed, PlanRefusal::NoMissedApproach);
    // The final fix, the runway, and on from there without a word of the crew.
    assert_eq!(flight.fly(11.0), names(["RW36"]));
    assert!(flight.plan.goes_missed());
    assert_eq!(flight.fly(3.0), names(["HOLDS"]));
    assert!(!flight.plan.goes_missed());
    assert_eq!(flight.plan.waits(), None);
    flight.refused(&PlanCommand::GoMissed, PlanRefusal::NoMissedApproach);
}

#[test]
fn at_its_point_the_missed_approach_is_flown_at_once() {
    for stopped in [false, true] {
        let mut plan = with_approach(RULES);
        activate(&mut plan, 5, NOWHERE);
        let mut flight = Flight::new(plan, 3.95, 0.0, 0.0);
        flight.look();
        if stopped {
            // Before the point a plan that was stopped goes on again.
            flight.command(&PlanCommand::Stop);
            flight.command(&PlanCommand::GoMissed);
            assert_eq!(flight.plan.waits(), None);
        } else {
            assert!(flight.fly(6.0).is_empty());
            flight.command(&PlanCommand::GoMissed);
            assert_eq!(flight.goal(), names(["HOLDS"])[0]);
        }
        assert_eq!(flight.plan.goes_missed(), stopped);
    }
}

#[test]
fn a_missed_approach_is_chosen_for_the_approach_that_is_flown() {
    let mut flight = Flight::new(with_approach(RULES), 1.5, 0.0, 0.0);
    flight.refused(&PlanCommand::GoMissed, PlanRefusal::NoMissedApproach);
    activate(&mut flight.plan, 2, NOWHERE);
    flight.refused(&PlanCommand::GoMissed, PlanRefusal::NoMissedApproach);
    // Another leg that the crew chooses ends it, and so does the approach that goes.
    for command in [
        PlanCommand::Activate(id(&flight.plan, 5)),
        PlanCommand::RemovePart(Part::Approach),
    ] {
        activate(&mut flight.plan, 4, NOWHERE);
        flight.command(&PlanCommand::GoMissed);
        flight.command(&command);
        assert!(!flight.plan.goes_missed());
    }
}

#[test]
fn an_approach_without_a_missed_approach_has_none_to_choose() {
    let mut plan = small_by(PlanRules {
        active_removed: ActiveRemoved::DirectToIt,
        ..RULES
    });
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    let legs = approach_legs();
    plan.load(NOWHERE, approach, None, &legs[..3]).unwrap();
    activate(&mut plan, 4, NOWHERE);
    let mut flight = Flight::new(plan, 3.8, 0.0, 0.0);
    flight.refused(&PlanCommand::GoMissed, PlanRefusal::NoMissedApproach);
    flight.plan.load(NOWHERE, approach, None, &legs).unwrap();
    flight.command(&PlanCommand::GoMissed);
    // The point is flown to still, but the missed approach has gone.
    flight.command(&PlanCommand::RemovePart(Part::Approach));
    assert_eq!(flight.goal(), names(["FAFIX"])[0]);
    assert!(!flight.plan.goes_missed());
}

const ROW: PlanRules = PlanRules {
    procedure_airport: ProcedureAirport::ItsOwn,
    ..RULES
};

const STAYS: PlanRules = PlanRules {
    missed_approach: MissedApproach::StaysWhileFlown,
    ..RULES
};

fn other_legs() -> [ProcedureLeg; 3] {
    [
        ProcedureLeg::to(fix("OTHER", 3.6), FixRole::Final),
        ProcedureLeg::to(fix("RW18", 3.95), FixRole::MissedApproachPoint),
        ProcedureLeg::to(fix("AWAY", 3.5), FixRole::Missed),
    ]
}

fn load_other(plan: &mut Small, here: Here) {
    let other = procedure(ProcedureKind::Approach, "BBBB", "R18");
    plan.load(here, other, None, &other_legs()).unwrap();
}

#[test]
fn a_missed_approach_that_is_flown_stays_before_another_approach() {
    let mut plan = with_approach(STAYS);
    activate(&mut plan, 6, at(4.1));
    let flown = id(&plan, 6);
    load_other(&mut plan, at(4.1));
    let all = [
        "AAAA", "ONE", "TWO", "HOLDS", "HOLDS", "OTHER", "RW18", "AWAY",
    ];
    assert_eq!(idents(plan.plan()), all);
    assert_eq!(plan.active().unwrap().leg().id(), flown);
    assert_eq!(plan.active_place(), Some(3));
    assert_eq!(plan.plan().to_landing(), 0..7);
    let title = plan.plan().procedure(ProcedureKind::Approach).unwrap().key;
    assert_eq!(&*title, "R18");
    let phase = plan.phase(before(4.1, 0.0), &REACH);
    assert_eq!(phase, Some(FlightPhase::MissedApproach));
    // The way left leads to the new landing.
    let there = LatLon::new(4.3, 0.0).distance_nm(LatLon::new(3.6, 0.0));
    let more = LatLon::new(3.6, 0.0).distance_nm(LatLon::new(3.95, 0.0));
    let left = plan.remaining(at(4.3)).unwrap();
    assert!(left.nm >= there + more - 0.01, "{left:?}");
    // Loaded once more, only what is flown stays: nothing of the second one.
    load_other(&mut plan, at(4.1));
    assert_eq!(idents(plan.plan()), all);
    // On the new approach the old missed approach is of no use any more.
    activate(&mut plan, 5, at(4.1));
    load_other(&mut plan, at(4.1));
    assert_eq!(
        idents(plan.plan()),
        ["AAAA", "ONE", "TWO", "OTHER", "RW18", "AWAY"]
    );
}

#[test]
fn every_missed_approach_that_was_flown_stays_while_one_is_flown() {
    let mut plan = with_approach(STAYS);
    activate(&mut plan, 6, at(4.1));
    load_other(&mut plan, at(4.1));
    // The second approach is missed too.
    activate(&mut plan, 7, at(3.8));
    load_other(&mut plan, at(3.8));
    let all = [
        "AAAA", "ONE", "TWO", "HOLDS", "HOLDS", "AWAY", "OTHER", "RW18", "AWAY",
    ];
    assert_eq!(idents(plan.plan()), all);
    assert_eq!(plan.active_place(), Some(5));
    // While none is flown, both go.
    activate(&mut plan, 7, at(3.8));
    load_other(&mut plan, at(3.8));
    let left = ["AAAA", "ONE", "TWO", "OTHER", "RW18", "AWAY"];
    assert_eq!(idents(plan.plan()), left);
}

#[test]
fn the_flight_goes_on_from_the_missed_approach_to_the_new_one() {
    let mut plan = with_approach(STAYS);
    activate(&mut plan, 6, at(4.05));
    let mut flight = Flight::new(plan, 4.05, 0.0, 0.0);
    flight.look();
    let here = Here {
        at: Some(flight.at),
    };
    load_other(&mut flight.plan, here);
    flight.fly(25.0);
    assert_eq!(flight.plan.waits(), Some(Waits::Holding));
    flight.command(&PlanCommand::GoOn);
    let passed = flight.fly(20.0);
    assert_eq!(passed.first(), names(["OTHER"]).first());
}

#[test]
fn a_missed_approach_goes_with_its_approach_unless_it_is_flown_and_the_rule_keeps_it() {
    let gone = ["AAAA", "ONE", "TWO", "OTHER", "RW18", "AWAY"];
    for (rules, active) in [(RULES, 6), (STAYS, 5), (STAYS, 2)] {
        let mut plan = with_approach(rules);
        activate(&mut plan, active, at(3.95));
        load_other(&mut plan, at(3.95));
        assert_eq!(idents(plan.plan()), gone, "{active}");
    }
    // A departure leaves the approach as it is.
    let mut plan = with_approach(STAYS);
    activate(&mut plan, 6, at(4.1));
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT");
    plan.load(at(4.1), departure, None, &[leg("OUT", 0.2)])
        .unwrap();
    assert_eq!(plan.plan().part(Part::Approach).len(), 5);
    // It counts once: with these the plan is just full.
    let four = [0.1, 0.2, 0.3, 0.4].map(|at| leg(&std::format!("D{at}"), at));
    assert_eq!(plan.load(at(4.1), departure, None, &four), Ok(()));
    assert_eq!(plan.plan().legs().len(), 12);
}

#[test]
fn a_missed_approach_that_stays_counts_when_the_plan_is_full() {
    let mut plan = with_approach(STAYS);
    activate(&mut plan, 6, at(4.1));
    // Three before the approach, two that stay, and room for seven more of twelve.
    let long = |count: u8| -> Vec<_> {
        let place = |at: u8| 3.0 + 0.1 * f64::from(at);
        let name = |at: u8| std::format!("P{at}");
        (0..count).map(|at| leg(&name(at), place(at))).collect()
    };
    let other = procedure(ProcedureKind::Approach, "BBBB", "R18");
    let before = plan.plan().clone();
    let refused = plan.load(at(4.1), other, None, &long(8));
    assert_eq!(refused, Err(PlanRefusal::Full));
    assert_eq!(*plan.plan(), before);
    assert_eq!(plan.load(at(4.1), other, None, &long(7)), Ok(()));
    assert_eq!(plan.plan().legs().len(), 12);
}

#[test]
fn a_direct_course_is_not_cancelled_onto_a_missed_approach_behind() {
    let mut plan = with_approach(STAYS);
    activate(&mut plan, 6, at(4.1));
    load_other(&mut plan, at(4.1));
    // To the new final fix from beside the old missed approach.
    let here = at(4.2);
    let command = PlanCommand::DirectTo {
        leg: id(&plan, 5),
        direct: Direct::default(),
    };
    assert!(carry_out(&mut plan, &command, &here).is_ok());
    assert!(carry_out(&mut plan, &PlanCommand::CancelDirect, &here).is_ok());
    assert!(!plan.active().unwrap().leg().is_missed());
}
