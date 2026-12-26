// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The phases of a flight.

use super::phase::{STAYS, before, load_other, with_approach};
use super::*;
use crate::{FlightPhase, PhaseReach, ProcedureAirport, TerminalAirports};

pub(super) const REACH: PhaseReach = PhaseReach {
    departure_nm: 30.0,
    destination_nm: 30.0,
    approach_nm: 2.0,
    airports: TerminalAirports::Every,
    with_procedures: false,
    with_approach: true,
    inside_final_fix: true,
};

/// By the distance to the two ends alone.
const ENDS: PhaseReach = PhaseReach {
    departure_nm: 25.0,
    destination_nm: 35.0,
    airports: TerminalAirports::BothEnds,
    with_approach: false,
    inside_final_fix: false,
    ..REACH
};

const ROW: PlanRules = PlanRules {
    procedure_airport: ProcedureAirport::ItsOwn,
    ..RULES
};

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
        destination_nm: 50.0,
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

#[test]
fn each_end_has_its_own_distance_and_an_airport_between_them_none() {
    let mut plan = small();
    let stop = airport("STOP", 2.0).airport;
    plan.change(NOWHERE, |plan, numbers| plan.add(stop, numbers))
        .unwrap();
    // To the airport between them: that it is flown to does not make it the destination.
    activate(&mut plan, 3, NOWHERE);
    let from = |lat_deg: f64, nm: f64| before(lat_deg, -nm);
    let row = small_row();
    for plan in [&plan, &row] {
        for (at, near) in [
            (from(0.0, 24.9), true),
            (from(0.0, 25.1), false),
            (before(4.0, 34.9), true),
            (before(4.0, 35.1), false),
            (before(2.0, 1.0), false),
        ] {
            let phase = plan.phase(at, &ENDS).unwrap();
            assert_eq!(phase == FlightPhase::Terminal, near, "{at:?}");
        }
        let all = PhaseReach {
            airports: TerminalAirports::Every,
            ..ENDS
        };
        let between = plan.phase(before(2.0, 34.9), &all);
        assert_eq!(between, Some(FlightPhase::Terminal));
        // That of departure keeps its own distance, though it is an airport of the plan too.
        for (nm, phase) in [(24.9, FlightPhase::Terminal), (25.1, FlightPhase::Enroute)] {
            assert_eq!(plan.phase(from(0.0, nm), &all), Some(phase), "{nm}");
        }
    }
}

/// AAAA, STOP, BBBB and a point behind it, as a row without ends.
fn small_row() -> Small {
    let mut plan = Small::new(ROW, UnitNumber::ONLY);
    for point in [
        airport("AAAA", 0.0).airport,
        airport("STOP", 2.0).airport,
        airport("BBBB", 4.0).airport,
        fix("LAST", 6.0),
    ] {
        plan.change(NOWHERE, |plan, numbers| plan.add(point, numbers))
            .unwrap();
    }
    activate(&mut plan, 1, NOWHERE);
    plan
}

#[test]
fn a_row_that_begins_at_a_point_has_no_airport_of_departure() {
    let mut plan = Small::new(ROW, UnitNumber::ONLY);
    for point in [
        fix("ONE", 0.0),
        airport("STOP", 1.0).airport,
        airport("BBBB", 4.0).airport,
    ] {
        plan.change(NOWHERE, |plan, numbers| plan.add(point, numbers))
            .unwrap();
    }
    activate(&mut plan, 2, NOWHERE);
    let phase = plan.phase(before(1.0, 1.0), &ENDS);
    assert_eq!(phase, Some(FlightPhase::Enroute));
}

#[test]
fn an_airport_that_a_row_begins_with_is_no_destination_unless_it_is_alone() {
    let mut plan = Small::new(ROW, UnitNumber::ONLY);
    let begin = airport("AAAA", 0.0).airport;
    plan.change(NOWHERE, |plan, numbers| plan.add(begin, numbers))
        .unwrap();
    let all = PhaseReach {
        airports: TerminalAirports::Every,
        ..ENDS
    };
    let away = before(0.0, -30.0);
    activate(&mut plan, 0, NOWHERE);
    assert_eq!(plan.phase(away, &all), Some(FlightPhase::Terminal));
    plan.change(NOWHERE, |plan, numbers| plan.add(fix("ONE", 3.0), numbers))
        .unwrap();
    activate(&mut plan, 1, NOWHERE);
    for reach in [ENDS, all] {
        assert_eq!(plan.phase(away, &reach), Some(FlightPhase::Enroute));
    }
}

#[test]
fn an_approach_that_begins_far_away_is_enroute_there() {
    let mut plan = with_approach(RULES);
    let far = before(3.0, 0.0);
    let here = Here { at: Some(far) };
    activate(&mut plan, 3, here);
    assert_eq!(plan.phase(far, &ENDS), Some(FlightPhase::Enroute));
    assert_eq!(plan.phase(far, &REACH), Some(FlightPhase::Terminal));
    let near = before(4.0, 34.0);
    assert_eq!(plan.phase(near, &ENDS), Some(FlightPhase::Terminal));
}

#[test]
fn an_airport_flown_direct_to_is_the_destination_meanwhile() {
    // The approach stands in the place of the leg to BBBB.
    let mut plan = with_approach(RULES);
    let command = PlanCommand::DirectToPoint {
        point: airport("CCCC", 2.0).airport,
        direct: Direct::default(),
    };
    assert!(carry_out(&mut plan, &command, &at(2.4)).is_ok());
    for (reach, at_old) in [(ENDS, FlightPhase::Enroute), (REACH, FlightPhase::Terminal)] {
        let phase = plan.phase(before(2.0, 20.0), &reach);
        assert_eq!(phase, Some(FlightPhase::Terminal));
        assert_eq!(plan.phase(before(4.0, 20.0), &reach), Some(at_old));
    }
}

#[test]
fn far_procedures_are_terminal_where_the_deck_says_so() {
    let mut plan = small();
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT");
    let arrival = procedure(ProcedureKind::Arrival, "BBBB", "IN");
    let out = [leg("OUTA", 0.6), leg("OUTB", 0.8)];
    let ins = [leg("INA", 3.0), leg("INB", 3.2)];
    plan.load(NOWHERE, departure, None, &out).unwrap();
    plan.load(NOWHERE, arrival, None, &ins).unwrap();
    // AAAA, OUTA, OUTB, ONE, TWO, INA, INB, BBBB.
    let reach = PhaseReach {
        with_procedures: true,
        ..ENDS
    };
    let far = before(2.0, 0.0);
    for (place, is_terminal) in [
        (1, true),
        (2, true),
        (3, false),
        (4, false),
        (5, false),
        (6, true),
        (7, true),
    ] {
        activate(&mut plan, place, NOWHERE);
        let phase = plan.phase(far, &reach).unwrap();
        assert_eq!(phase == FlightPhase::Terminal, is_terminal, "{place}");
        assert_eq!(plan.phase(far, &ENDS), Some(FlightPhase::Enroute));
    }
    // Without an arrival nothing has begun.
    let mut plan = small();
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    plan.load(NOWHERE, approach, None, &approach_legs())
        .unwrap();
    activate(&mut plan, 4, NOWHERE);
    assert_eq!(plan.phase(far, &reach), Some(FlightPhase::Enroute));
}

#[test]
fn a_departure_that_is_flown_direct_to_is_not_terminal_for_that_alone() {
    let mut plan = small();
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT");
    let arrival = procedure(ProcedureKind::Arrival, "BBBB", "IN");
    let out = [leg("OUTA", 0.6), leg("OUTB", 0.8)];
    let ins = [leg("INA", 3.0), leg("INB", 3.2)];
    plan.load(NOWHERE, departure, None, &out).unwrap();
    plan.load(NOWHERE, arrival, None, &ins).unwrap();
    let reach = PhaseReach {
        with_procedures: true,
        ..ENDS
    };
    let mut flight = Flight::new(plan, 0.55, 0.0, 0.0);
    let phase = |flight: &Flight| flight.plan.phase(flight.at, &reach).unwrap();
    direct(&mut flight, 1);
    assert_eq!(phase(&flight), FlightPhase::Enroute);
    // Near the airport it is terminal all the same.
    let near = flight.plan.phase(before(0.0, -24.0), &reach);
    assert_eq!(near, Some(FlightPhase::Terminal));
    // It lasts over the next leg, until the crew activates one.
    assert_eq!(flight.fly(4.0), names(["OUTB"]));
    assert_eq!(phase(&flight), FlightPhase::Enroute);
    let second = id(&flight.plan, 2);
    flight.command(&PlanCommand::Activate(second));
    assert_eq!(phase(&flight), FlightPhase::Terminal);
    // The arrival stays terminal.
    direct(&mut flight, 6);
    assert_eq!(phase(&flight), FlightPhase::Terminal);
}

/// With a point between the final fix and the runway.
fn stepped() -> Small {
    let mut plan = small();
    let mut legs = approach_legs();
    legs.insert(2, leg("STEP", 3.95));
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    plan.load(NOWHERE, approach, None, &legs).unwrap();
    plan
}

fn direct(flight: &mut Flight, place: usize) {
    let command = PlanCommand::DirectTo {
        leg: id(&flight.plan, place),
        direct: Direct::default(),
    };
    flight.command(&command);
}

#[test]
fn an_approach_joined_behind_its_final_fix_does_not_begin() {
    let mut flight = Flight::new(stepped(), 3.93, 0.0, 0.0);
    let phase = |flight: &Flight, reach| flight.plan.phase(flight.at, reach).unwrap();
    direct(&mut flight, 5);
    assert_eq!(phase(&flight, &REACH), FlightPhase::Approach);
    assert_eq!(phase(&flight, &ENDS), FlightPhase::Terminal);
    // It lasts over the next leg and at its end, where the plan waits.
    assert_eq!(flight.fly(2.0), names(["RW36"]));
    assert_eq!(phase(&flight, &ENDS), FlightPhase::Terminal);
    assert!(flight.fly(5.0).is_empty());
    assert_eq!(flight.plan.waits(), Some(Waits::AtMissedPoint));
    assert_eq!(phase(&flight, &ENDS), FlightPhase::Terminal);
    assert_eq!(phase(&flight, &REACH), FlightPhase::Approach);
    flight.command(&PlanCommand::GoOn);
    assert_eq!(phase(&flight, &ENDS), FlightPhase::MissedApproach);
}

#[test]
fn a_leg_that_is_activated_begins_the_approach_again() {
    let mut flight = Flight::new(stepped(), 3.93, 0.0, 0.0);
    let phase = |flight: &Flight| flight.plan.phase(flight.at, &ENDS).unwrap();
    direct(&mut flight, 6);
    let runway = id(&flight.plan, 6);
    flight.at = before(4.0, 1.0);
    assert_eq!(phase(&flight), FlightPhase::Terminal);
    flight.command(&PlanCommand::Activate(runway));
    assert_eq!(phase(&flight), FlightPhase::Approach);
    // Direct to the final fix itself is the approach, once that is near.
    direct(&mut flight, 4);
    flight.at = before(3.9, 1.9);
    assert_eq!(phase(&flight), FlightPhase::Approach);
}

#[test]
fn a_missed_approach_flown_direct_to_does_not_keep_the_next_one_from_beginning() {
    let mut plan = with_approach(STAYS);
    activate(&mut plan, 6, at(4.1));
    load_other(&mut plan, at(4.1));
    // To the missed approach of the second one, which leads on to a third without a hold.
    let mut flight = Flight::new(plan, 3.3, 0.0, 0.0);
    direct(&mut flight, 7);
    let here = Here {
        at: Some(flight.at),
    };
    load_other(&mut flight.plan, here);
    assert_eq!(flight.fly(17.0), names(["OTHER"]));
    let phase = flight.plan.phase(flight.at, &ENDS);
    assert_eq!(phase, Some(FlightPhase::Approach));
}

#[test]
fn an_approach_joined_late_and_missed_does_not_keep_the_next_one_from_beginning() {
    let mut plan = small_by(STAYS);
    load_other(&mut plan, NOWHERE);
    let mut flight = Flight::new(plan, 3.9, 0.0, 0.0);
    // Direct to the runway, over the missed approach, and on to an approach loaded there.
    direct(&mut flight, 4);
    flight.command(&PlanCommand::GoMissed);
    assert_eq!(flight.fly(5.0), names(["AWAY"]));
    let here = Here {
        at: Some(flight.at),
    };
    load_other(&mut flight.plan, here);
    assert_eq!(flight.fly(30.0), names(["OTHER"]));
    flight.at = before(3.6, 1.0);
    let phase = flight.plan.phase(flight.at, &ENDS);
    assert_eq!(phase, Some(FlightPhase::Approach));
}
