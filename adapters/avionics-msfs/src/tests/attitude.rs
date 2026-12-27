// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The unit that measures how the aircraft lies.

use avionics_base::readings::{Attitude, Failure, Heading};

use super::*;

const BUS: &str = "ELECTRICAL BUS VOLTAGE:1";
const FAILS: &str = "PARTIAL PANEL ATTITUDE";

/// The unit in an aircraft, step by step.
struct Flown {
    stand_in: StandIn,
    way: Way,
    sensors: Sensors,
}

impl Flown {
    fn start() -> Self {
        let (stand_in, way) = started(&installation());
        Self {
            stand_in,
            way,
            sensors: Sensors::new(installation()),
        }
    }

    /// What it says, `at_s` seconds after the start.
    fn at(&mut self, at_s: u64) -> (Attitude, Heading) {
        let at = Time::from_micros(at_s * 1_000_000);
        let told = frame(&mut self.stand_in, &mut self.way);
        let sensed = self
            .sensors
            .sense_at(&Record::read(&told, &installation()), at);
        let readings = sensed.readings();
        (
            readings.attitude[0].read_at(at),
            readings.heading[0].read_at(at),
        )
    }

    /// Of pitch and heading.
    fn states(&mut self, at_s: u64) -> [State; 2] {
        let (attitude, heading) = self.at(at_s);
        let state = attitude.pitch.state();
        let others = [
            attitude.bank.state(),
            attitude.side_force.state(),
            attitude.load_factor.state(),
            attitude.turn.state(),
        ];
        assert_eq!(others, [state; 4], "one unit measures all of them");
        [state, heading.magnetic.state()]
    }
}

#[test]
fn it_measures_nose_up_and_right_wing_down() {
    let sensed = sensed(installation(), |stand_in| stand_in.lie(7.0, 20.0));
    let readings = sensed.readings();
    let attitude = readings.attitude[0].read_at(AT);
    close(attitude.pitch, 7.0);
    close(attitude.bank, 20.0);
    close(readings.heading[0].read_at(AT).magnetic, 56.0);
    // The tangent of 20 degrees by g over 105 knots of true airspeed.
    let turn = attitude.turn.valid().unwrap().0;
    assert!((turn - 3.79).abs() < 0.01, "{turn}");
}

#[test]
fn it_tells_no_more_than_its_resolution() {
    let sensed = sensed(installation(), |stand_in| {
        stand_in.lie(7.3, -20.2);
        set(stand_in, "PLANE HEADING DEGREES MAGNETIC", 359.8);
    });
    let readings = sensed.readings();
    let attitude = readings.attitude[0].read_at(AT);
    close(attitude.pitch, 7.5);
    close(attitude.bank, -20.0);
    // The step nearest to that is north, which is zero and not 360.
    close(readings.heading[0].read_at(AT).magnetic, 0.0);
    // It prints what it says, and what the aircraft does is nowhere.
    let all = format!("{sensed:?}");
    assert!(
        all.contains("7.5") && !all.contains("7.3") && !all.contains("20.2"),
        "{all}"
    );
}

#[test]
fn the_ball_is_in_the_middle_of_a_clean_turn_and_falls_to_the_low_wing_without_one() {
    let force = |change: fn(&mut StandIn)| {
        let sensed = sensed(installation(), change);
        sensed.readings().attitude[0].read_at(AT).side_force
    };
    let clean = force(|stand_in| stand_in.lie(2.0, 30.0));
    assert!(clean.valid().unwrap().0.abs() < 1e-4);
    // Held in a bank without turning: half of gravity pulls to the right, and it is felt to the left.
    let slips = force(|stand_in| {
        stand_in.lie(0.0, 30.0);
        set(stand_in, "ACCELERATION BODY X", 0.0);
    });
    close(slips, -0.5);
    let skids = force(|stand_in| set(stand_in, "ACCELERATION BODY X", 3.217_4));
    close(skids, 0.1);
}

#[test]
fn the_load_factor_is_one_in_level_flight_and_grows_in_a_turn() {
    let load = |change: fn(&mut StandIn)| {
        let sensed = sensed(installation(), change);
        sensed.readings().attitude[0].read_at(AT).load_factor
    };
    close(load(|_| {}), 1.0);
    close(load(|stand_in| stand_in.lie(2.0, 60.0)), 2.0);
    let pulled = |roll, faster| {
        let sensed = sensed(installation(), |stand_in| {
            stand_in.lie(0.0, roll);
            set(stand_in, "ACCELERATION BODY Y", faster);
        });
        sensed.readings().attitude[0].read_at(AT).load_factor
    };
    close(pulled(0.0, 16.087), 1.5);
    // Lying on its back without falling: it hangs in the belts.
    close(pulled(180.0, 0.0), -1.0);
}

#[test]
fn out_of_its_range_it_has_failed() {
    let fitted = Installation {
        ranges: Ranges {
            pitch: to(30.0),
            ..installation().ranges
        },
        ..installation()
    };
    let sensed = sensed(fitted, |stand_in| stand_in.lie(31.0, 0.0));
    let attitude = sensed.readings().attitude[0].read_at(AT);
    assert_eq!(attitude.pitch.state(), State::Failed(Failure::OutOfRange));
    assert_eq!(attitude.bank.state(), State::Valid);
}

#[test]
fn without_power_it_says_nothing_and_then_it_aligns() {
    let mut flown = Flown::start();
    // It was on before anybody listened, and is not taken to align.
    assert_eq!(flown.states(10), [State::Valid; 2]);
    set(&mut flown.stand_in, BUS, 19.9);
    // What it said last grows old.
    assert_eq!(flown.states(11), [State::Failed(Failure::Silent); 2]);
    set(&mut flown.stand_in, BUS, 20.0);
    assert_eq!(flown.states(20), [State::NoData; 2]);
    assert_eq!(flown.states(64), [State::NoData; 2]);
    // Power that fails once more begins it anew.
    set(&mut flown.stand_in, BUS, 0.0);
    flown.at(64);
    set(&mut flown.stand_in, BUS, 28.0);
    assert_eq!(flown.states(65), [State::NoData; 2]);
    assert_eq!(flown.states(109), [State::NoData; 2]);
    assert_eq!(flown.states(110), [State::Valid; 2]);
}

#[test]
fn an_aircraft_that_is_met_cold_has_no_attitude_yet() {
    let mut flown = Flown::start();
    set(&mut flown.stand_in, BUS, 0.0);
    let told = frame(&mut flown.stand_in, &mut flown.way);
    let record = Record::read(&told, &installation());
    let sensed = flown.sensors.sense_at(&record, Time::START);
    assert!(sensed.readings().attitude.is_empty() && sensed.readings().heading.is_empty());
    set(&mut flown.stand_in, BUS, 28.0);
    assert_eq!(flown.states(1), [State::NoData; 2]);
    assert_eq!(flown.states(46), [State::Valid; 2]);
}

#[test]
fn a_bus_that_tells_no_voltage_gives_no_power_that_is_known_of() {
    let mut flown = Flown::start();
    flown.stand_in.forget(BUS);
    let told = frame(&mut flown.stand_in, &mut flown.way);
    let record = Record::read(&told, &installation());
    let sensed = flown.sensors.sense_at(&record, AT);
    assert!(sensed.readings().attitude.is_empty());
    // The deck may not know the bus.
    let unit = AttitudeUnit {
        buses: None,
        ..installation().attitude
    };
    let fitted = Installation {
        attitude: unit,
        ..installation()
    };
    let sensed = super::sensed(fitted, |stand_in| stand_in.forget(BUS));
    close(sensed.readings().attitude[0].read_at(AT).pitch, 2.0);
}

#[test]
fn it_fails_when_the_simulator_says_so_and_aligns_afterwards() {
    let mut flown = Flown::start();
    set(&mut flown.stand_in, FAILS, 1.0);
    assert_eq!(flown.states(1), [State::Failed(Failure::Told); 2]);
    set(&mut flown.stand_in, FAILS, 0.0);
    assert_eq!(flown.states(2), [State::NoData; 2]);
    assert_eq!(flown.states(47), [State::Valid; 2]);
    // One that is blank is as one without power.
    set(&mut flown.stand_in, FAILS, 2.0);
    assert_eq!(flown.states(48), [State::Failed(Failure::Silent); 2]);
    set(&mut flown.stand_in, FAILS, 0.0);
    assert_eq!(flown.states(49), [State::NoData; 2]);
    // What has no meaning is a fault.
    set(&mut flown.stand_in, FAILS, 7.0);
    assert_eq!(flown.states(50), [State::Failed(Failure::Told); 2]);
}

#[test]
fn the_heading_fails_alone() {
    for (fault, magnetic) in [(1.0, State::Failed(Failure::Told)), (2.0, State::NoData)] {
        let sensed = sensed(installation(), |stand_in| {
            set(stand_in, "PARTIAL PANEL HEADING", fault);
        });
        let readings = sensed.readings();
        let heading = readings.heading[0].read_at(AT);
        assert_eq!(
            [heading.magnetic.state(), heading.magnetometer],
            [magnetic; 2]
        );
        close(readings.attitude[0].read_at(AT).pitch, 2.0);
    }
}

#[test]
fn a_resolution_is_a_number_above_zero() {
    for wrong in [0.0, -0.1, f64::NAN, f64::INFINITY] {
        assert_eq!(Resolution::new(wrong), None);
    }
}

#[test]
fn one_of_its_buses_is_enough() {
    for buses in [&[1, 2], &[2, 1]] {
        let fitted = Installation {
            attitude: AttitudeUnit {
                buses: Some(buses),
                ..installation().attitude
            },
            buses: &[],
            ..installation()
        };
        // The simulator does not know the second.
        assert_eq!(sensed(fitted, |_| {}).readings().attitude.len(), 1);
        let dead = sensed(fitted, |stand_in| set(stand_in, BUS, 19.9));
        assert!(dead.readings().attitude.is_empty(), "{buses:?}");
    }
    let without = Installation {
        attitude: AttitudeUnit {
            buses: Some(&[]),
            ..installation().attitude
        },
        ..installation()
    };
    assert!(sensed(without, |_| {}).readings().attitude.is_empty());
}
