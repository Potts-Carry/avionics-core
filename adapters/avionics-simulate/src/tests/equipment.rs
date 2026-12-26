// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use avionics_base::readings::{Axis, UnitKind};
use sim_avionics_bay::ServoState;

use super::*;

#[test]
fn the_airframe_says_whether_it_stands_and_how_far_its_flaps_and_wheels_are_out() {
    let mut world = World::new();
    world.airframe.flap_deg = 15.0;
    let said = world.said().airframe;
    assert_eq!(said.as_ref().map(Message::at), Some(ours(990)));
    for (wheels, legs, on_ground, gear_down) in [
        ([false; 3], None, false, true),
        ([false, true, false], Some([1.0; 3]), true, true),
        ([false; 3], Some([1.0, 0.5, 1.0]), false, false),
    ] {
        world.airframe.gear_wow = wheels;
        world.airframe.gear_leg_pos_norm = legs;
        let said = world.said().airframe;
        let said = body(&said.expect("an airframe"));
        assert_eq!(said.on_ground.known(), Some(on_ground));
        assert_eq!(said.gear_down.known(), Some(gear_down));
        close(said.flaps.valid().map(|it| it.0), 15.0, 0.0);
    }
}

#[test]
fn each_servo_that_is_fitted_says_how_it_is() {
    let state = |ready, failed, effort| {
        Some(ServoState {
            ready,
            failed,
            effort,
        })
    };
    let mut world = World::new();
    world.servos = ServoReport {
        roll: state(true, false, Some(-0.25)),
        pitch: state(true, true, Some(0.5)),
        yaw: None,
        trim: state(false, false, None),
    };
    let said = world.said().servos;
    let kinds: Vec<_> = said.iter().map(|it| it.from().unit().kind).collect();
    let axes = [Axis::Roll, Axis::Pitch, Axis::PitchTrim];
    assert_eq!(kinds, axes.map(UnitKind::Servo));
    assert!(said.iter().all(|servo| servo.at() == ours(990)));
    let servos: Vec<_> = said.iter().map(body).collect();
    let [roll, pitch, trim] = servos.as_slice() else {
        panic!("three servos, not {servos:?}");
    };
    assert_eq!(roll.is_ready.known(), Some(true));
    close(roll.effort.valid().map(|it| it.0), -0.25, 0.0);
    let told = State::Failed(Failure::Told);
    assert_eq!((pitch.is_ready.state(), pitch.effort.state()), (told, told));
    assert_eq!(trim.is_ready.known(), Some(false));
    assert_eq!(trim.effort.state(), State::NoData);

    // The systems of an aircraft move its servos.
    world.signals_at = Some(950);
    let said = world.said().servos;
    assert!(said.iter().all(|servo| servo.at() == ours(950)));
}
