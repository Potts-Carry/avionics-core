// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A simulator that is a stand-in, with units of no aircraft there is.

mod air;
mod attitude;
mod connection;
mod flying;
mod holder;
mod keys;
mod list;
mod port;
mod powerplant;
mod reading;
mod simconnect;
mod simulator;
mod standstill;
mod transponder;
mod tuning;

use std::time::Duration;

use avionics_base::readings::{Knots, Quantity, Range, Reading, State, Volts};
use avionics_base::time::Time;

use crate::simulator::{Frame, Heard};
use crate::{
    AttitudeUnit, EngineSensors, Installation, Powerplant, Ranges, Record, Resolution, Sensed,
    Sensors, Simulator, StandIn, Way,
};

const AT: Time = Time::from_micros(5_000_000);
const ALIGNMENT: Duration = Duration::from_secs(45);

/// Two radios of each kind, one bus, two displays, and nothing that hears the engine.
fn installation() -> Installation {
    Installation {
        ranges: Ranges {
            pitch: to(90.0),
            bank: to(180.0),
            side_force: to(2.0),
            load_factor: to(10.0),
            turn: to(100.0),
            bearing: Range::new(0.0, 360.0).unwrap(),
            airspeed: Range::new(0.0, 400.0).unwrap(),
            mach: Range::new(0.0, 1.0).unwrap(),
            outside_temperature: Range::new(-90.0, 70.0),
            pressure_altitude: Range::new(-1_500.0, 50_000.0).unwrap(),
            vertical_speed: to(10_000.0),
            ground_speed: Range::new(0.0, 1_000.0).unwrap(),
            latitude: to(90.0),
            longitude: to(180.0),
            height_above_sea: Range::new(-1_500.0, 60_000.0).unwrap(),
            variation: to(180.0),
            com: Range::new(118_000.0, 137_000.0).unwrap(),
            nav: Range::new(108_000.0, 118_000.0).unwrap(),
            volts: Range::new(0.0, 40.0).unwrap(),
            load: to(200.0),
        },
        attitude: AttitudeUnit {
            resolution: Resolution::new(0.5).unwrap(),
            buses: Some(&[1]),
            least: Volts(20.0),
            alignment: ALIGNMENT,
        },
        coms: 2,
        navs: 2,
        transponder: true,
        buses: &[1],
        displays: 2,
        keys: &["HEADING_BUG_SET", "AP_ALT_VAR_SET_ENGLISH"],
        powerplant: Powerplant::NONE,
        pitch_trim: true,
        least_speed_for_track: Knots(5.0),
    }
}

/// As much to both sides.
fn to<Q: Quantity>(greatest: f64) -> Range<Q> {
    Range::new(-greatest, greatest).unwrap()
}

/// One engine with four cylinders, two tanks and a battery.
fn powerplant() -> Powerplant {
    Powerplant {
        engines: 1,
        each: EngineSensors {
            speed: Range::new(0.0, 5_000.0),
            fuel_flow: Range::new(0.0, 300.0),
            oil_pressure: Range::new(0.0, 200.0),
            oil_temperature: Range::new(-60.0, 200.0),
            starter: true,
            cylinders: 4,
            exhaust: Range::new(-60.0, 1_200.0),
            head: Range::new(-60.0, 400.0),
            ..EngineSensors::NONE
        },
        tanks: 2,
        fuel: Range::new(0.0, 500.0),
        batteries: 1,
    }
}

fn started(fitted: &Installation) -> (StandIn, Way) {
    let stand_in = StandIn::start();
    let mut way = stand_in.way();
    way.ask(fitted.wanted());
    assert_eq!(way.next_blocking(Duration::ZERO), Ok(Heard::Met));
    (stand_in, way)
}

/// What the stand-in tells now.
fn frame(stand_in: &mut StandIn, way: &mut Way) -> Frame {
    stand_in.send();
    match way.next_blocking(Duration::ZERO) {
        Ok(Heard::Frame(frame)) => frame,
        other => panic!("{other:?}"),
    }
}

/// What new units say of a flight that `change` has changed.
fn sensed(fitted: Installation, change: impl FnOnce(&mut StandIn)) -> Sensed {
    let (mut stand_in, mut way) = started(&fitted);
    change(&mut stand_in);
    let record = Record::read(&frame(&mut stand_in, &mut way), &fitted);
    Sensors::new(fitted).sense_at(&record, AT)
}

fn set(stand_in: &mut StandIn, name: &str, value: f64) {
    assert!(stand_in.set(name, value), "it has no {name}");
}

fn close<Q: Quantity>(reading: Reading<Q>, expected: f64) {
    assert_eq!(reading.state(), State::Valid, "not {expected}");
    let is = reading.valid().unwrap().value();
    assert!((is - expected).abs() < 1e-3, "{is}, not {expected}");
}
