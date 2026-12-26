// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Units whose bus is dead, while X-Plane goes on telling what they say.

use avionics_base::readings::{Range, Readings, State, UnitKind, Volts};
use avionics_base::time::Time;

use super::{Datarefs, installation, to};
use crate::datarefs::ACCELERATION;
use crate::{EngineSensors, Installation, Powerplant, Sensed, Sensors, Supplies, Supply};

const AT: Time = Time::from_micros(5_000_000);
const VOLTS: &str = "sim/cockpit2/electrical/bus_volts";

/// Every unit has a bus of its own, as far as the six go.
fn fitted() -> Installation {
    let on = |buses| {
        let least = Volts(9.0);
        Some(Supply { buses, least })
    };
    Installation {
        supplies: Supplies {
            attitude: on(&[1]),
            air_data: on(&[2]),
            receiver: on(&[3]),
            engine_interface: on(&[4]),
            coms: [on(&[5]), on(&[6])],
            navs: [on(&[6]), on(&[5])],
            ..Supplies::UNSAID
        },
        powerplant: Powerplant {
            engines: 1,
            each: EngineSensors {
                speed: Range::new(0.0, 4_000.0),
                cylinders: 1,
                head: Some(to(400.0)),
                ..EngineSensors::NONE
            },
            tanks: 1,
            fuel: Range::new(0.0, 1_000.0),
            fuel_temperature: None,
            batteries: 1,
        },
        ..installation()
    }
}

/// All buses alive but those with other `volts`.
fn datarefs(fitted: Installation, volts: &[(usize, f32)]) -> Datarefs {
    let mut datarefs = Datarefs::flying();
    datarefs.1 = fitted;
    for index in 0..6 {
        datarefs.set(&format!("{VOLTS}[{index}]"), 28.0);
    }
    for (index, volts) in volts {
        datarefs.set(&format!("{VOLTS}[{index}]"), *volts);
    }
    datarefs
}

fn sensed(fitted: Installation, volts: &[(usize, f32)]) -> Sensed {
    let datarefs = datarefs(fitted, volts);
    Sensors::new(fitted).sense_at(&datarefs.record(), AT)
}

/// What says nothing, of all that says something with power.
fn silent(readings: Readings<'_>) -> Vec<&'static str> {
    let radio = |index: usize| readings.radios[index].read_at(AT).active.state();
    let engines = [
        readings.engines.is_empty(),
        readings.cylinders.is_empty(),
        readings.tanks.is_empty(),
        readings.batteries.is_empty(),
    ];
    let all = [
        ("attitude", readings.attitude.is_empty()),
        ("heading", readings.heading.is_empty()),
        ("air", readings.air.is_empty()),
        ("track", readings.track.is_empty()),
        ("position", readings.position.is_empty()),
        ("utc", readings.utc.is_empty()),
        ("variation", readings.variation.is_none()),
        ("engines", engines == [true; 4]),
        ("com 1", radio(0) == State::NoData),
        ("com 2", radio(1) == State::NoData),
        ("nav 1", radio(2) == State::NoData),
        ("nav 2", radio(3) == State::NoData),
    ];
    let silent = all.into_iter().filter(|(_, is_silent)| *is_silent);
    silent.map(|(name, _)| name).collect()
}

#[test]
fn a_unit_whose_bus_is_dead_is_silent_and_no_other() {
    assert!(silent(sensed(fitted(), &[]).readings()).is_empty());
    for (index, names) in [
        (0, &["attitude", "heading"][..]),
        (1, &["air"]),
        (2, &["track", "position", "utc", "variation"]),
        (3, &["engines"]),
        (4, &["com 1", "nav 2"]),
        (5, &["com 2", "nav 1"]),
    ] {
        for volts in [0.0, 8.9, f32::NAN] {
            let sensed = sensed(fitted(), &[(index, volts)]);
            assert_eq!(silent(sensed.readings()), names, "{volts} V");
        }
        let sensed = sensed(fitted(), &[(index, 9.0)]);
        assert!(silent(sensed.readings()).is_empty(), "it is enough");
    }
}

#[test]
fn a_unit_of_which_the_deck_says_no_bus_has_power_always() {
    let mut fitted = fitted();
    fitted.supplies = Supplies::UNSAID;
    let dead: Vec<(usize, f32)> = (0..6).map(|index| (index, 0.0)).collect();
    assert!(silent(sensed(fitted, &dead).readings()).is_empty());
}

/// A mistake of a deck must not look like power.
#[test]
fn there_is_no_power_from_a_bus_that_is_not_there() {
    for buses in [&[0][..], &[7], &[]] {
        let mut fitted = fitted();
        let least = Volts(9.0);
        fitted.supplies.receiver = Some(Supply { buses, least });
        let sensed = sensed(fitted, &[]);
        assert_eq!(
            silent(sensed.readings()),
            ["track", "position", "utc", "variation"]
        );
    }
}

#[test]
fn one_of_its_buses_is_enough_for_a_unit() {
    let mut fitted = fitted();
    let least = Volts(9.0);
    let buses = &[2, 3];
    fitted.supplies.receiver = Some(Supply { buses, least });
    fitted.supplies.air_data = None;
    for (dead, names) in [
        (&[(1, 0.0)][..], &[][..]),
        (&[(2, 0.0)], &[]),
        (
            &[(1, 0.0), (2, 0.0)],
            &["track", "position", "utc", "variation"],
        ),
    ] {
        let sensed = sensed(fitted, dead);
        assert_eq!(silent(sensed.readings()), names, "{dead:?}");
    }
}

/// Nobody hears of a failure from a unit without power.
#[test]
fn a_unit_that_has_failed_and_has_no_power_is_silent() {
    let mut datarefs = datarefs(fitted(), &[(2, 0.0), (4, 0.0)]);
    for failure in ["rel_gps", "rel_com1"] {
        datarefs.set(&format!("sim/operation/failures/{failure}"), 6.0);
    }
    let sensed = Sensors::new(fitted()).sense_at(&datarefs.record(), AT);
    assert_eq!(
        silent(sensed.readings()),
        ["track", "position", "utc", "variation", "com 1", "nav 2"]
    );
}

/// The last second of the vertical speed in a height that stays, while the aircraft is said to
/// gain speed upward.
fn climb(volts_of_attitude: f32) -> f64 {
    let mut datarefs = datarefs(fitted(), &[(0, volts_of_attitude)]);
    datarefs.set(ACCELERATION[1], 1.0);
    let mut sensors = Sensors::new(fitted());
    let mut last = 0.0;
    for frame in 0..=250 {
        let at = Time::from_micros(20_000 * frame);
        let sensed = sensors.sense_at(&datarefs.record(), at);
        let air = sensed.readings().air[0].read_at(at);
        last = air.vertical_speed.valid().map_or(0.0, |climb| climb.0);
    }
    last
}

#[test]
fn an_attitude_unit_without_power_has_no_part_in_the_vertical_speed() {
    assert!(climb(28.0) > 100.0);
    assert!(climb(0.0).abs() < 1e-3);
}

#[test]
fn an_air_data_unit_measures_anew_when_its_power_comes_back() {
    let mut sensors = Sensors::new(fitted());
    let mut climb = |frame: u64, volts: f32| {
        let at = Time::from_micros(20_000 * frame);
        let datarefs = datarefs(fitted(), &[(1, volts)]);
        let sensed = sensors.sense_at(&datarefs.record(), at);
        let air = sensed.readings().air.first().copied();
        air.map(|air| air.read_at(at).vertical_speed.state())
    };
    for frame in 0..=30 {
        climb(frame, 28.0);
    }
    assert_eq!(climb(31, 28.0), Some(State::Valid));
    assert_eq!(climb(32, 0.0), None);
    assert_eq!(climb(33, 28.0), Some(State::NoData));
}

#[test]
fn every_radio_that_is_fitted_is_still_told_of() {
    let sensed = sensed(fitted(), &[(4, 0.0), (5, 0.0)]);
    let units = sensed.readings().radios.iter().map(|radio| {
        let unit = radio.from().unit();
        (unit.kind, unit.number)
    });
    let all = [
        (UnitKind::Com, 1),
        (UnitKind::Com, 2),
        (UnitKind::Nav, 1),
        (UnitKind::Nav, 2),
    ];
    assert!(units.eq(all));
}
