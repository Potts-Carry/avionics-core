// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the knobs in the simulator's cockpit send.

use std::time::Instant;

use super::*;
use crate::simulator::Event;
use crate::{Msfs, Simulation};

const HEADING: &str = "HEADING_BUG_SET";
const ALTITUDE: &str = "AP_ALT_VAR_SET_ENGLISH";

const fn key(name: &'static str, value: u32) -> Event {
    Event { name, value }
}

fn turn(stand_in: &mut StandIn, msfs: &mut Msfs<Way>) -> (Simulation, Vec<Event>) {
    stand_in.fly(0.02);
    stand_in.send();
    let turn = msfs.turn_blocking(Instant::now()).unwrap();
    (turn.simulation, turn.keys)
}

fn flying() -> (StandIn, Msfs<Way>) {
    let mut stand_in = StandIn::start();
    let mut msfs = Msfs::open(stand_in.way(), installation());
    let first = turn(&mut stand_in, &mut msfs);
    assert_eq!(first, (Simulation::Flies, Vec::new()));
    (stand_in, msfs)
}

#[test]
fn a_turn_has_the_finished_values_in_their_order_and_once() {
    let (mut stand_in, mut msfs) = flying();
    let pressed = [key(HEADING, 90), key(ALTITUDE, 5_500), key(HEADING, 92)];
    for Event { name, value } in pressed {
        stand_in.press(name, value);
    }
    stand_in.press("AUTOPILOT_OFF", 0);
    let told = turn(&mut stand_in, &mut msfs);
    assert_eq!(told, (Simulation::Flies, pressed.into()));
    assert_eq!(turn(&mut stand_in, &mut msfs).1, []);
    assert_eq!(stand_in.events(), [], "nothing is sent by it");
}

#[test]
fn a_crew_turns_knobs_in_a_pause_and_not_in_the_menus() {
    let (mut stand_in, mut msfs) = flying();
    stand_in.pause(true);
    stand_in.press(HEADING, 90);
    let told = turn(&mut stand_in, &mut msfs);
    assert_eq!(told, (Simulation::Paused, vec![key(HEADING, 90)]));
    stand_in.pause(false);
    stand_in.run(false);
    stand_in.press(HEADING, 180);
    let told = turn(&mut stand_in, &mut msfs);
    assert_eq!(told, (Simulation::NoFlight, Vec::new()));
    // Nor does it come later.
    stand_in.run(true);
    let told = turn(&mut stand_in, &mut msfs);
    assert_eq!(told, (Simulation::Flies, Vec::new()));
}
