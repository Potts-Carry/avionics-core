// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A simulator that flies, pauses, falls silent and begins anew.

use std::collections::VecDeque;
use std::time::Instant;

use avionics_base::readings::Failure;
use avionics_base::step::{Events, Pacer};

use super::*;
use crate::simulator::{Event, NotSent, Wanted};
use crate::{Msfs, Simulation, Turn};

const FRAME: Duration = Duration::from_millis(20);
const CAMERA: &str = "CAMERA STATE";

/// The two, and a clock that goes as the test says.
struct Together {
    simulator: StandIn,
    msfs: Msfs<Way>,
    pacer: Pacer,
    events: Events,
    sensors: Sensors,
    sensed: Sensed,
    /// All that has passed for the avionics.
    now: Time,
    clock: Instant,
}

impl Together {
    fn start() -> Self {
        let simulator = StandIn::start();
        Self {
            msfs: Msfs::open(simulator.way(), installation()),
            simulator,
            pacer: Pacer::new(0),
            events: Events::new(),
            sensors: Sensors::new(installation()),
            sensed: Sensed::default(),
            now: Time::START,
            clock: Instant::now(),
        }
    }

    /// It has flown for a second.
    fn flying() -> Self {
        let mut together = Self::start();
        for _ in 0..50 {
            assert_eq!(together.frame().simulation, Simulation::Flies);
        }
        together
    }

    /// Time passes, and the simulator says nothing more than it has.
    fn wait(&mut self, passed: Duration) -> Turn {
        self.clock += passed;
        let turn = self.msfs.turn_blocking(self.clock).unwrap();
        let (steps, _) = turn.go_on(&mut self.pacer, &mut self.events);
        self.now = steps.last().unwrap_or(self.now);
        let record = turn.record.as_ref();
        if let Some(sensed) = record.and_then(|record| self.sensors.sense(record, &self.pacer)) {
            self.sensed = sensed;
        }
        turn
    }

    /// The simulator sends what it has now.
    fn say(&mut self) -> Turn {
        self.simulator.send();
        self.wait(FRAME)
    }

    fn frame(&mut self) -> Turn {
        self.simulator.fly(FRAME.as_secs_f64());
        self.say()
    }

    /// Frames for longer than any silence is taken for a late one, in which nothing is flown.
    fn stands_in(&mut self, simulation: Simulation) {
        let before = self.now;
        for _ in 0..12 {
            self.simulator.send();
            let turn = self.wait(Duration::from_millis(600));
            assert_eq!(turn.simulation, simulation);
            assert!(!turn.is_new_flight);
        }
        assert_eq!((self.now, self.pitch()), (before, State::Valid));
    }

    fn pitch(&self) -> State {
        let attitude = self.sensed.readings().attitude;
        let read = attitude.first().map(|told| told.read_at(self.now));
        read.map_or(State::NoData, |attitude| attitude.pitch.state())
    }

    fn passed_since(&self, before: Time) -> f64 {
        self.now.since(before).unwrap().as_secs_f64()
    }
}

#[test]
fn a_flight_is_read_as_it_is_flown() {
    let mut together = Together::start();
    assert_eq!(together.wait(FRAME).simulation, Simulation::Silent);
    assert!(together.sensed.readings().attitude.is_empty());
    assert_eq!(together.msfs.aircraft(), None);
    let first = together.frame();
    assert_eq!(first.simulation, Simulation::Flies);
    assert!(!first.is_new_flight, "there was none before");
    assert_eq!(together.msfs.aircraft(), Some("A light single"));
    together.simulator.lie(2.0, 15.0);
    let before = together.now;
    for _ in 0..50 {
        assert_eq!(together.frame().simulation, Simulation::Flies);
    }
    let passed = together.passed_since(before);
    assert!((passed - 1.0).abs() < 0.011, "{passed}");
    let readings = together.sensed.readings();
    close(readings.attitude[0].read_at(together.now).bank, 15.0);
    let age = together.now.since(readings.air[0].at());
    assert!(age.is_none_or(|age| age < FRAME), "{age:?}");
}

#[test]
fn a_turn_takes_all_that_waits_and_reads_the_newest() {
    let mut together = Together::flying();
    let before = together.now;
    for pitch_deg in 3..13 {
        together.simulator.lie(f64::from(pitch_deg), 0.0);
        together.simulator.fly(0.1);
        together.simulator.send();
    }
    together.wait(FRAME);
    let passed = together.passed_since(before);
    assert!((passed - 1.0).abs() < 0.011, "{passed}");
    let attitude = together.sensed.readings().attitude[0];
    close(attitude.read_at(together.now).pitch, 12.0);
    assert_eq!(together.wait(FRAME).record, None);
}

#[test]
fn a_silence_is_first_late_then_stands_still_and_then_ages() {
    let mut together = Together::flying();
    let before = together.now;
    let mut silent = Duration::ZERO;
    let mut until = |together: &mut Together, millis| {
        let until = Duration::from_millis(millis);
        let turn = together.wait(until - silent);
        silent = until;
        turn.simulation
    };
    assert_eq!(until(&mut together, 700), Simulation::Flies);
    assert_eq!(until(&mut together, 701), Simulation::StandsStill);
    assert_eq!(until(&mut together, 19_999), Simulation::StandsStill);
    assert_eq!((together.now, together.pitch()), (before, State::Valid));
    assert_eq!(until(&mut together, 20_000), Simulation::Silent);
    assert_eq!(together.now, before);
    until(&mut together, 20_300);
    assert!((together.passed_since(before) - 0.3).abs() < 0.011);
    assert_eq!(together.pitch(), State::NoData);
    until(&mut together, 20_600);
    assert_eq!(together.pitch(), State::Failed(Failure::Silent));
    let turn = together.frame();
    assert!(!turn.is_new_flight, "it is the same flight");
    assert_eq!(together.pitch(), State::Valid);
}

#[test]
fn only_what_is_beyond_standing_still_counts_as_silence() {
    let mut together = Together::flying();
    let before = together.now;
    together.wait(Duration::from_secs(15));
    together.wait(Duration::from_secs(6));
    assert!((together.passed_since(before) - 1.0).abs() < 0.011);
}

#[test]
fn a_clock_that_goes_on_without_frames_is_waited_for_less_long() {
    for (flown_s, simulation) in [(5.0, Simulation::Silent), (0.5, Simulation::StandsStill)] {
        let mut together = Together::flying();
        let before = together.now;
        together.simulator.fly(flown_s);
        together.simulator.tell_clock();
        let turn = together.wait(Duration::from_millis(4_900));
        assert_eq!(turn.simulation, Simulation::StandsStill);
        assert_eq!(together.now, before);
        let turn = together.wait(Duration::from_millis(200));
        assert_eq!(turn.simulation, simulation, "{flown_s}");
        // With a frame it flies again.
        assert_eq!(together.frame().simulation, Simulation::Flies);
        assert_eq!(together.wait(FRAME).simulation, Simulation::Flies);
    }
}

/// There the frames go on, so a silence is no standstill.
#[test]
fn nothing_from_the_menus_is_a_silence() {
    let mut together = Together::flying();
    set(&mut together.simulator, CAMERA, 12.0);
    for _ in 0..35 {
        together.simulator.send();
        together.wait(Duration::from_millis(600));
    }
    let turn = together.wait(Duration::from_millis(701));
    assert_eq!(turn.simulation, Simulation::Silent);
}

#[test]
fn a_simulator_whose_clock_stands_stands_still() {
    let mut together = Together::flying();
    let before = together.now;
    // Frames that tell no new moment are none.
    for millis in [300, 300, 200] {
        together.simulator.send();
        together.wait(Duration::from_millis(millis));
    }
    assert_eq!(together.say().simulation, Simulation::StandsStill);
    assert_eq!(together.now, before);
}

#[test]
fn a_pause_is_as_long_as_the_simulator_says() {
    let mut together = Together::flying();
    together.simulator.pause(true);
    together.stands_in(Simulation::Paused);
    // What is set in a pause is read.
    set(&mut together.simulator, "COM ACTIVE FREQUENCY:1", 122_800.0);
    // In some of its pauses the simulator's clock goes on.
    let before = together.now;
    let turn = together.frame();
    assert_eq!(turn.simulation, Simulation::Paused);
    assert!(turn.record.is_some());
    assert_eq!(together.now, before);
    let radio = together.sensed.readings().radios[0].read_at(together.now);
    close(radio.active, 122_800.0);
    together.simulator.pause(false);
    assert_eq!(together.frame().simulation, Simulation::Flies);
    assert!(together.passed_since(before) < 0.031);
}

/// An autopilot goes by these readings and by this time, and has to live through both.
#[test]
fn the_readings_survive_a_long_pause_and_a_long_jump() {
    let mut together = Together::flying();
    let before = together.now;
    together.simulator.pause(true);
    for _ in 0..60 {
        together.simulator.fly(1.0);
        assert_eq!(together.say().simulation, Simulation::Paused);
        assert_eq!((together.now, together.pitch()), (before, State::Valid));
    }
    together.simulator.pause(false);
    together.frame();
    assert!(together.passed_since(before) < 0.031, "a minute was paused");
    // A minute in one frame, as after a hurry or when frames were lost.
    let before = together.now;
    together.simulator.fly(60.0);
    let turn = together.say();
    assert_eq!(turn.simulation, Simulation::Flies);
    assert!(!turn.is_new_flight);
    let passed = together.passed_since(before);
    assert!((passed - 60.0).abs() < 0.011, "{passed}");
    assert_eq!(together.pitch(), State::Valid);
    let age = together.now.since(together.sensed.readings().air[0].at());
    assert!(age.is_none_or(|age| age < FRAME), "{age:?}");
    let before = together.now;
    assert_eq!(together.frame().simulation, Simulation::Flies);
    assert!(together.passed_since(before) < 0.031);
    assert_eq!(together.pitch(), State::Valid);
}

#[test]
fn an_aircraft_that_is_moved_about_does_not_fly() {
    let mut together = Together::flying();
    set(&mut together.simulator, "IS SLEW ACTIVE", 1.0);
    together.simulator.lie(40.0, 0.0);
    together.stands_in(Simulation::Paused);
    let attitude = together.sensed.readings().attitude[0];
    close(attitude.read_at(together.now).pitch, 2.0);
}

#[test]
fn the_menus_are_no_flight_however_long_they_last() {
    for camera in [11.0, 12.0, 32.0, f64::NAN] {
        let mut together = Together::flying();
        set(&mut together.simulator, CAMERA, camera);
        // Its clock goes on there.
        together.simulator.fly(30.0);
        together.stands_in(Simulation::NoFlight);
        let before = together.now;
        set(&mut together.simulator, CAMERA, 10.0);
        assert_eq!(together.frame().simulation, Simulation::Flies);
        assert!(together.passed_since(before) < 0.031, "{camera}");
    }
    let mut together = Together::flying();
    together.simulator.run(false);
    together.stands_in(Simulation::NoFlight);
    together.simulator.run(true);
    together.simulator.forget(CAMERA);
    together.stands_in(Simulation::NoFlight);
}

#[test]
fn a_clock_that_goes_back_begins_another_flight() {
    let mut together = Together::flying();
    let before = together.now;
    together.simulator.begin();
    let turn = together.frame();
    assert!(turn.is_new_flight);
    assert_eq!(turn.record.unwrap().clock(), Some(0));
    assert!(together.now >= before, "time never goes back");
    assert_eq!(together.pitch(), State::Valid);
    let next = together.frame();
    assert!(!next.is_new_flight);
    assert!(together.passed_since(before) > 0.0);
}

#[test]
fn a_flight_that_begins_in_the_menus_is_told_with_its_first_record() {
    let mut together = Together::flying();
    set(&mut together.simulator, CAMERA, 12.0);
    together.simulator.begin();
    together.stands_in(Simulation::NoFlight);
    set(&mut together.simulator, CAMERA, 2.0);
    assert!(together.frame().is_new_flight);
    assert!(!together.frame().is_new_flight);
}

#[test]
fn another_aircraft_is_another_flight() {
    let mut together = Together::flying();
    together.simulator.load("A light twin");
    let first = together.frame();
    assert!(first.is_new_flight);
    assert_eq!(first.record.unwrap().clock(), Some(0));
    assert_eq!(together.msfs.aircraft(), Some("A light twin"));
    assert!(!together.frame().is_new_flight);
}

#[test]
fn the_units_begin_anew_with_a_flight() {
    let mut together = Together::flying();
    let bus = "ELECTRICAL BUS VOLTAGE:1";
    set(&mut together.simulator, bus, 0.0);
    together.frame();
    set(&mut together.simulator, bus, 28.0);
    together.frame();
    assert_eq!(together.pitch(), State::NoData, "it aligns");
    together.simulator.begin();
    together.frame();
    assert_eq!(
        together.pitch(),
        State::Valid,
        "it is the unit of the flight before"
    );
}

#[test]
fn a_simulator_that_ends_is_silent_at_once_and_may_come_again() {
    let mut together = Together::flying();
    let before = together.now;
    // Not even the frame that came just before is read.
    together.simulator.send();
    together.simulator.end();
    let turn = together.wait(FRAME);
    assert_eq!((turn.simulation, turn.record), (Simulation::Silent, None));
    together.wait(Duration::from_millis(600));
    assert_eq!(together.pitch(), State::Failed(Failure::Silent));
    assert!((together.passed_since(before) - 0.62).abs() < 0.011);
    // The connection alone was broken: its clock has gone on.
    together.simulator.fly(3.0);
    together.simulator.come_again();
    let before = together.now;
    let turn = together.frame();
    assert_eq!(
        (turn.simulation, turn.is_new_flight),
        (Simulation::Flies, false)
    );
    assert_eq!(together.pitch(), State::Valid);
    // The time went on in the silence, and does not do so again for what was flown in it.
    assert_eq!(together.now, before);
    // This time it was started anew.
    together.simulator.end();
    together.wait(FRAME);
    together.simulator.begin();
    together.simulator.come_again();
    assert!(together.frame().is_new_flight);
}

#[test]
fn what_tells_no_moment_is_not_read() {
    let mut together = Together::flying();
    for clock in [f64::NAN, f64::INFINITY, -1.0] {
        set(&mut together.simulator, "SIMULATION TIME", clock);
        assert_eq!(together.say().record, None);
    }
    together.simulator.forget("SIMULATION TIME");
    assert_eq!(together.say().record, None);
    // It has not spoilt what comes after.
    let turn = together.frame();
    assert_eq!(turn.simulation, Simulation::Flies);
    assert!(!turn.is_new_flight);
}

#[test]
fn a_way_that_does_not_know_the_state_goes_by_the_clock() {
    let mut together = Together::flying();
    together.simulator.keep_state_quiet();
    assert_eq!(together.frame().simulation, Simulation::Flies);
    for _ in 0..3 {
        together.simulator.send();
        together.wait(Duration::from_millis(300));
    }
    assert_eq!(together.say().simulation, Simulation::StandsStill);
}

/// A way that tells what it was given.
struct Script(VecDeque<Heard>);

impl Simulator for Script {
    type Error = std::convert::Infallible;

    fn ask(&mut self, _: Wanted) {}

    fn next_blocking(&mut self, _: Duration) -> Result<Heard, Self::Error> {
        Ok(self.0.pop_front().unwrap_or(Heard::Nothing))
    }

    fn send(&mut self, _: Event) -> Result<(), NotSent> {
        Err(NotSent)
    }
}

#[test]
fn what_came_before_the_end_is_no_key_of_the_next_flight() {
    let (mut stand_in, mut way) = started(&installation());
    let told = Heard::Frame(frame(&mut stand_in, &mut way));
    let key = Heard::Key(Event {
        name: "HEADING_BUG_SET",
        value: 90,
    });
    let script = Script([Heard::Met, key, Heard::Gone, Heard::Met, told].into());
    let mut msfs = Msfs::open(script, installation());
    let turn = msfs.turn_blocking(Instant::now()).unwrap();
    assert_eq!(
        (turn.simulation, turn.keys),
        (Simulation::Flies, Vec::new())
    );
}

#[test]
fn a_frame_that_the_end_follows_at_once_is_not_read() {
    let (mut stand_in, mut way) = started(&installation());
    let told = Heard::Frame(frame(&mut stand_in, &mut way));
    let script = Script([Heard::Met, told, Heard::Gone].into());
    let mut msfs = Msfs::open(script, installation());
    let turn = msfs.turn_blocking(Instant::now()).unwrap();
    assert_eq!((turn.simulation, turn.record), (Simulation::Silent, None));
}
