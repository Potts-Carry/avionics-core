// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The engine, the tanks and the battery.

use avionics_base::readings::Failure;

use super::*;

fn fitted() -> Installation {
    Installation {
        powerplant: powerplant(),
        ..installation()
    }
}

#[test]
fn an_engine_is_read_in_the_units_of_the_avionics() {
    let sensed = sensed(fitted(), |_| {});
    let readings = sensed.readings();
    let engine = readings.engines[0].read_at(AT);
    close(engine.speed, 2_300.0);
    close(engine.fuel_flow, 55.0);
    close(engine.oil_pressure, 72.0);
    close(engine.oil_temperature, 82.0);
    assert_eq!(engine.starter.known(), Some(false));
    // They are not fitted.
    assert_eq!(engine.fan_speed.state(), State::NoData);
    assert_eq!(engine.fire.state(), State::NoData);
    let cylinders = readings.cylinders.iter().map(|told| told.read_at(AT));
    let numbers = cylinders.map(|cylinder| {
        close(cylinder.exhaust, 740.0);
        close(cylinder.head, 185.0);
        cylinder.cylinder.get()
    });
    assert_eq!(numbers.collect::<Vec<_>>(), [1, 2, 3, 4]);
}

#[test]
fn fuel_is_weighed() {
    let sensed = sensed(fitted(), |_| {});
    let tanks = sensed.readings().tanks;
    close(tanks[0].read_at(AT).fuel, 120.0);
    close(tanks[1].read_at(AT).fuel, 129.0);
    assert_eq!(tanks[0].read_at(AT).temperature.state(), State::NoData);
    let unknown = super::sensed(fitted(), |stand_in| {
        stand_in.forget("FUEL WEIGHT PER GALLON")
    });
    let fuel = unknown.readings().tanks[0].read_at(AT).fuel;
    assert_eq!(fuel.state(), State::NoData);
}

#[test]
fn a_fault_of_the_gauges_is_of_all_of_them_and_not_of_the_tanks() {
    let told = State::Failed(Failure::Told);
    let states = |name: &str| {
        let sensed = sensed(fitted(), |stand_in| set(stand_in, name, 1.0));
        let readings = sensed.readings();
        [
            readings.engines[0].read_at(AT).speed.state(),
            readings.cylinders[3].read_at(AT).head.state(),
            readings.tanks[1].read_at(AT).fuel.state(),
        ]
    };
    assert_eq!(states("PARTIAL PANEL ENGINE"), [told, told, State::Valid]);
    let fuel = states("PARTIAL PANEL FUEL INDICATOR");
    assert_eq!(fuel, [State::Valid, State::Valid, told]);
}

#[test]
fn a_battery_tells_what_it_gets_and_nothing_while_it_is_charged() {
    let of = |volts, amperes| {
        let sensed = sensed(fitted(), |stand_in| {
            set(stand_in, "ELECTRICAL BATTERY VOLTAGE:1", volts);
            set(stand_in, "ELECTRICAL BATTERY LOAD:1", amperes);
        });
        sensed.readings().batteries[0].read_at(AT)
    };
    let gives = of(24.5, 12.0);
    close(gives.volts, 24.5);
    close(gives.current, -12.0);
    let charged = of(0.0, 0.0);
    assert_eq!(charged.volts.state(), State::NoData);
    assert_eq!(charged.current.state(), State::NoData);
}

#[test]
fn more_than_the_simulator_counts_is_not_read() {
    let much = Powerplant {
        engines: 9,
        tanks: 9,
        batteries: 9,
        each: EngineSensors {
            cylinders: 99,
            ..powerplant().each
        },
        ..powerplant()
    };
    let sensed = sensed(
        Installation {
            powerplant: much,
            ..installation()
        },
        |_| {},
    );
    let readings = sensed.readings();
    let counts = [
        readings.engines.len(),
        readings.cylinders.len(),
        readings.tanks.len(),
        readings.batteries.len(),
    ];
    assert_eq!(counts, [4, 48, 2, 4]);
}
