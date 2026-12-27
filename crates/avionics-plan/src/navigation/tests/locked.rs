// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A plan with a point that was not found, and commands about airways.

use super::*;
use crate::{Direct, Part};

#[test]
fn a_plan_with_a_locked_point_is_not_activated() {
    let mut flown = small();
    activate(&mut flown, 1, NOWHERE);
    let direct = Direct::default();
    let two = id(&flown, 2);
    let found = flown.change(NOWHERE, |plan, _| plan.look_up(two, None));
    assert_eq!(found, Ok(()));
    // What is flown goes on.
    assert_eq!(flown.active_place(), Some(1));
    let one = id(&flown, 1);
    for command in [
        PlanCommand::Activate(id(&flown, 3)),
        PlanCommand::DirectTo { leg: one, direct },
    ] {
        assert_eq!(can(&flown, &command, &at(0.0)), Err(PlanRefusal::Locked));
    }
    // Direct to a point of it does not lead into it.
    let command = PlanCommand::DirectToPoint {
        point: fix("ONE", 1.0),
        direct,
    };
    let _done = carry_out(&mut flown, &command, &at(0.0)).unwrap();
    assert!(flown.active().is_some() && flown.active_place().is_none());
    let cancel = PlanCommand::CancelDirect;
    assert_eq!(can(&flown, &cancel, &at(0.0)), Err(PlanRefusal::Locked));
    let found = flown.change(NOWHERE, |plan, _| plan.look_up(two, Some(fix("TWO", 2.0))));
    assert_eq!(found, Ok(()));
    let _done = carry_out(&mut flown, &cancel, &at(0.5)).unwrap();
    assert_eq!(flown.active_place(), Some(1));
}

#[test]
fn an_airway_goes_out_by_command_and_the_flight_goes_on() {
    let mut flown = small();
    let one = id(&flown, 1);
    let points = [fix("ONE", 1.0), fix("A", 1.2), fix("B", 1.4)];
    let route = points[0].ident;
    flown
        .change(NOWHERE, |plan, numbers| {
            plan.load_airway(one, route, &points, numbers)
        })
        .unwrap();
    activate(&mut flown, 2, NOWHERE);
    let remove = PlanCommand::RemoveAirway(id(&flown, 3));
    assert_eq!(can(&flown, &remove, &NOWHERE), Ok(()));
    let done = carry_out(&mut flown, &remove, &NOWHERE).unwrap();
    assert!(done.plan_changed && done.active_changed);
    assert_eq!(flown.plan().part(Part::Enroute).len(), 2);
    assert_eq!(flown.active_place(), Some(2));
    let remove = PlanCommand::RemoveAirway(one);
    assert_eq!(can(&flown, &remove, &NOWHERE), Err(PlanRefusal::NoAirway));
}
