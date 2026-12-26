// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is refused, and that nothing has changed then.

use std::sync::Mutex;
use std::thread;

use super::*;

type Change<'a> = &'a dyn Fn(&mut Small, &mut Numbers) -> Result<(), PlanRefusal>;

/// `change` is refused as `why`, and neither the plan nor the numbers are touched.
fn refused(plan: &mut Small, numbers: &mut Numbers, why: PlanRefusal, change: Change<'_>) {
    let before = (plan.clone(), numbers.clone());
    assert_eq!(change(plan, numbers), Err(why));
    assert!(
        before == (plan.clone(), numbers.clone()),
        "{why:?} has changed something"
    );
}

fn full(numbers: &mut Numbers) -> Small {
    let mut plan = small(numbers);
    for at in plan.legs().len()..12 {
        let ident = format!("P{at}");
        plan.add(fix(&ident, 2.1), numbers).unwrap();
    }
    assert_eq!(plan.legs().len(), 12);
    plan
}

#[test]
fn a_full_plan_takes_no_more() {
    let numbers = &mut numbers();
    let mut plan = full(numbers);
    let why = PlanRefusal::Full;
    refused(&mut plan, numbers, why, &|plan, numbers| {
        plan.add(fix("MORE", 3.0), numbers)
    });
    refused(&mut plan, numbers, why, &|plan, numbers| {
        let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
        plan.load(departure, &[leg("OUTA", 0.2)], numbers)
    });
    // What takes the place of another leg still goes in.
    plan.set_origin(Some(airport("CCCC", 0.1)), numbers)
        .unwrap();
    let approach = procedure(ProcedureKind::Approach, "BBBB", "R36");
    plan.load(approach, &approach_legs()[..1], numbers).unwrap();
    assert_eq!(plan.legs().len(), 12);
    refused(&mut plan, numbers, why, &|plan, numbers| {
        plan.load(approach, &approach_legs()[..2], numbers)
    });
    plan.set_origin(None, numbers).unwrap();
    plan.add(fix("MORE", 3.0), numbers).unwrap();
    refused(&mut plan, numbers, why, &|plan, numbers| {
        plan.set_origin(Some(airport("AAAA", 0.0)), numbers)
    });
}

#[test]
fn a_procedure_that_just_fits_goes_in_whole_and_a_longer_one_not_at_all() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let arrival = procedure(ProcedureKind::Arrival, "BBBB", "IN1");
    let legs: Vec<_> = (0..9).map(|at| leg(&format!("I{at}"), 3.0)).collect();
    refused(&mut plan, numbers, PlanRefusal::Full, &|plan, numbers| {
        plan.load(arrival, &legs, numbers)
    });
    plan.load(arrival, &legs[..8], numbers).unwrap();
    assert_eq!(plan.legs().len(), 12);
    // It makes room for itself.
    plan.load(arrival, &legs[1..], numbers).unwrap();
    assert_eq!(plan.part(Part::Arrival).len(), 8);
}

#[test]
fn a_procedure_belongs_to_the_airport_at_its_end() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let legs = [leg("SOME", 0.5)];
    for (kind, wrong) in [
        (ProcedureKind::Departure, "BBBB"),
        (ProcedureKind::Arrival, "AAAA"),
        (ProcedureKind::Approach, "AAAA"),
    ] {
        refused(
            &mut plan,
            numbers,
            PlanRefusal::OtherAirport,
            &|plan, numbers| plan.load(procedure(kind, wrong, "KEY"), &legs, numbers),
        );
    }
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    plan.load(departure, &legs, numbers).unwrap();
    let arrival = procedure(ProcedureKind::Arrival, "BBBB", "IN1");
    plan.load(arrival, &legs, numbers).unwrap();
    for end in [None, Some(airport("CCCC", 3.0))] {
        let why = PlanRefusal::HasProcedure;
        refused(&mut plan, numbers, why, &|plan, numbers| {
            plan.set_origin(end.clone(), numbers)
        });
        refused(&mut plan, numbers, why, &|plan, numbers| {
            plan.set_destination(end.clone(), numbers)
        });
    }
}

#[test]
fn what_cannot_be_flown_does_not_go_in() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let why = PlanRefusal::NotSound;
    let nowhere = airport("CCCC", f64::NAN);
    refused(&mut plan, numbers, why, &|plan, numbers| {
        plan.add(fix("BAD", 91.0), numbers)
    });
    refused(&mut plan, numbers, why, &|plan, numbers| {
        plan.set_origin(Some(nowhere.clone()), numbers)
    });
    let runway = PlanEnd {
        runway: Some(runway("36", 100.0)),
        ..airport("BBBB", 4.0)
    };
    refused(&mut plan, numbers, why, &|plan, numbers| {
        plan.set_destination(Some(runway.clone()), numbers)
    });
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    refused(&mut plan, numbers, why, &|plan, numbers| {
        plan.load(
            departure,
            &[leg("OUTA", 0.2), leg("BAD", f64::NAN)],
            numbers,
        )
    });
    refused(&mut plan, numbers, PlanRefusal::NoLegs, &|plan, numbers| {
        plan.load(departure, &[], numbers)
    });
}

#[test]
fn a_point_does_not_follow_itself() {
    let numbers = &mut numbers();
    let mut plan = small(numbers);
    let same = PlanRefusal::SamePoint;
    refused(&mut plan, numbers, same, &|plan, numbers| {
        plan.add(fix("TWO", 2.0), numbers)
    });
    plan.add(fix("ONE", 1.0), numbers).unwrap();
    // The crew may begin where a departure ends.
    let mut plan = Small::new(RULES);
    plan.set_origin(Some(airport("AAAA", 0.0)), numbers)
        .unwrap();
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    plan.load(departure, &[leg("ONE", 1.0)], numbers).unwrap();
    plan.add(fix("ONE", 1.0), numbers).unwrap();
}

#[test]
fn without_a_number_for_every_leg_none_goes_in() {
    let mut plan = small(&mut numbers());
    let numbers = &mut Numbers::nearly_given(1);
    let why = PlanRefusal::NoNumber;
    let departure = procedure(ProcedureKind::Departure, "AAAA", "OUT1");
    refused(&mut plan, numbers, why, &|plan, numbers| {
        plan.load(departure, &[leg("OUTA", 0.2), leg("OUTB", 0.5)], numbers)
    });
    plan.load(departure, &[leg("OUTA", 0.2)], numbers).unwrap();
    refused(&mut plan, numbers, why, &|plan, numbers| {
        plan.add(fix("MORE", 3.0), numbers)
    });
    refused(&mut plan, numbers, why, &|plan, numbers| {
        plan.set_destination(Some(airport("CCCC", 3.0)), numbers)
    });
    // The same leg needs no new one.
    plan.set_destination(Some(airport("BBBB", 4.0)), numbers)
        .unwrap();
}

/// Less than the plan below takes.
const STACK: usize = 128 * 1024;
type Long = Plan<300>;

#[test]
fn the_longest_plan_never_lies_on_the_stack() {
    static PLAN: Mutex<Long> = Mutex::new(Long::new(RULES));
    assert!(size_of::<Long>() > STACK, "{} bytes", size_of::<Long>());
    let work = || {
        let mut plan = PLAN.lock().unwrap();
        let numbers = &mut numbers();
        plan.set_origin(Some(airport("AAAA", 0.0)), numbers)
            .unwrap();
        plan.set_destination(Some(airport("BBBB", 4.0)), numbers)
            .unwrap();
        for at in 0..100 {
            plan.add(fix(&format!("P{at}"), 2.0), numbers).unwrap();
        }
        let legs: Vec<_> = (0..198).map(|at| leg(&format!("I{at}"), 3.0)).collect();
        let arrival = procedure(ProcedureKind::Arrival, "BBBB", "IN1");
        plan.load(arrival, &legs, numbers).unwrap();
        plan.load(arrival, &legs, numbers).unwrap();
        assert_eq!(plan.legs().len(), 300);
        assert!(plan.distance(plan.to_landing()).is_whole);
        plan.clear();
    };
    let thread = thread::Builder::new().stack_size(STACK).spawn(work);
    thread.unwrap().join().unwrap();
}

#[test]
fn a_leg_takes_half_a_kilobyte() {
    let bytes = size_of::<PlanLeg>();
    assert!((384..=512).contains(&bytes), "{bytes} bytes");
}
