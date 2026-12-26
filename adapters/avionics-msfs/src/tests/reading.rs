// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The units but that of the attitude, each with its signs, its faults and what it lacks.

use avionics_base::readings::Failure;

use super::*;

const TOLD: State = State::Failed(Failure::Told);

#[test]
fn a_flight_is_read() {
    let sensed = sensed(installation(), |stand_in| {
        stand_in.lie(5.0, 0.0);
        stand_in.fly(60.0);
    });
    let readings = sensed.readings();
    let air = readings.air[0].read_at(AT);
    close(air.airspeed, 100.0);
    // Three degrees up along 105 knots.
    close(air.pressure_altitude, 3_556.499);
    close(air.vertical_speed, 556.499);
    assert_eq!(air.mach.state(), State::NoData);
    let position = readings.position[0].read_at(AT);
    close(position.latitude, 39.150_624);
    close(position.longitude, -75.443_405);
    close(position.height_above_sea, 3_556.499);
    close(position.vertical_speed, 556.499);
    let track = readings.track[0].read_at(AT);
    close(track.true_track, 45.0);
    close(track.ground_speed, 105.0);
    close(readings.variation.unwrap().read_at(AT).east, -11.0);
    let bus = readings.buses[0].read_at(AT);
    close(bus.volts, 28.0);
    close(bus.load, 17.5);
    let radios = readings.radios;
    let tuned = |index: usize| radios[index].read_at(AT);
    close(tuned(0).active, 118_005.0);
    close(tuned(0).standby, 121_500.0);
    close(tuned(1).active, 124_350.0);
    close(tuned(2).active, 113_950.0);
    close(tuned(3).standby, 111_700.0);
    assert_eq!(readings.air[0].at(), AT);
}

#[test]
fn a_display_has_no_voltage_that_is_known() {
    let sensed = sensed(installation(), |_| {});
    let displays = sensed.readings().displays;
    let numbers = displays.iter().map(|told| told.from().unit().number);
    assert_eq!(numbers.collect::<Vec<_>>(), [1, 2]);
    for told in displays {
        let display = told.read_at(AT);
        assert_eq!(display.supply.state(), State::NoData);
        assert_eq!(display.picture.state(), State::NoData);
    }
}

#[test]
fn a_fault_of_an_instrument_is_of_its_value_alone() {
    for (index, fault) in ["AIRSPEED", "ALTIMETER", "VERTICAL VELOCITY"]
        .iter()
        .enumerate()
    {
        for (value, state) in [(1.0, TOLD), (2.0, State::NoData), (0.0, State::Valid)] {
            let sensed = sensed(installation(), |stand_in| {
                set(stand_in, &format!("PARTIAL PANEL {fault}"), value);
            });
            let air = sensed.readings().air[0].read_at(AT);
            let mut expected = [State::Valid; 3];
            expected[index] = state;
            let states = [
                air.airspeed.state(),
                air.pressure_altitude.state(),
                air.vertical_speed.state(),
            ];
            assert_eq!(states, expected, "{fault} {value}");
        }
    }
}

#[test]
fn what_the_simulator_does_not_know_has_no_data() {
    let sensed = sensed(installation(), |stand_in| {
        for name in [
            "PLANE PITCH DEGREES",
            "PLANE HEADING DEGREES MAGNETIC",
            "AIRSPEED INDICATED",
            "GPS POSITION LAT",
            "GPS GROUND SPEED",
            "SIM ON GROUND",
            "ELEVATOR TRIM UP LIMIT",
            "NAV STANDBY FREQUENCY:2",
            "ELECTRICAL BUS AMPS:1",
            // Of a fault that it does not know nothing is broken.
            "PARTIAL PANEL ALTIMETER",
            "COM STATUS:1",
        ] {
            stand_in.forget(name);
        }
    });
    let readings = sensed.readings();
    let attitude = readings.attitude[0].read_at(AT);
    let airframe = readings.airframe.unwrap().read_at(AT);
    let track = readings.track[0].read_at(AT);
    let air = readings.air[0].read_at(AT);
    for state in [
        attitude.pitch.state(),
        // It is worked out of the pitch as well.
        attitude.side_force.state(),
        attitude.load_factor.state(),
        readings.heading[0].read_at(AT).magnetic.state(),
        readings.variation.unwrap().read_at(AT).east.state(),
        air.airspeed.state(),
        readings.position[0].read_at(AT).latitude.state(),
        track.ground_speed.state(),
        // Nobody knows whether it moves.
        track.true_track.state(),
        airframe.on_ground.state(),
        airframe.pitch_trim.state(),
        readings.radios[3].read_at(AT).standby.state(),
        readings.buses[0].read_at(AT).load.state(),
    ] {
        assert_eq!(state, State::NoData);
    }
    close(attitude.bank, 0.0);
    close(air.pressure_altitude, 3_000.0);
    close(readings.radios[0].read_at(AT).active, 118_005.0);
}

#[test]
fn what_is_no_number_has_failed() {
    let sensed = sensed(installation(), |stand_in| {
        set(stand_in, "AIRSPEED INDICATED", f64::NAN);
        set(stand_in, "PRESSURE ALTITUDE", f64::INFINITY);
        set(stand_in, "PLANE BANK DEGREES", f64::NAN);
        set(stand_in, "GPS GROUND TRUE TRACK", f64::NAN);
        set(stand_in, "SIM ON GROUND", f64::NAN);
    });
    let readings = sensed.readings();
    let air = readings.air[0].read_at(AT);
    let not_finite = State::Failed(Failure::NotFinite);
    assert_eq!(air.airspeed.state(), not_finite);
    assert_eq!(air.pressure_altitude.state(), not_finite);
    assert_eq!(readings.attitude[0].read_at(AT).bank.state(), not_finite);
    let on_ground = readings.airframe.unwrap().read_at(AT).on_ground;
    assert_eq!(on_ground.state(), State::NoData);
    assert_ne!(
        readings.track[0].read_at(AT).true_track.state(),
        State::Valid
    );
}

#[test]
fn wind_from_behind_is_no_airspeed_and_no_fault() {
    let sensed = sensed(installation(), |stand_in| {
        set(stand_in, "AIRSPEED INDICATED", -4.0);
    });
    close(sensed.readings().air[0].read_at(AT).airspeed, 0.0);
}

#[test]
fn a_receiver_that_hardly_moves_tells_no_track() {
    for (knots, state) in [(4.9, State::NoData), (5.0, State::Valid)] {
        let sensed = sensed(installation(), |stand_in| {
            set(stand_in, "GPS GROUND SPEED", knots);
        });
        let track = sensed.readings().track[0].read_at(AT);
        assert_eq!(track.true_track.state(), state);
        close(track.ground_speed, knots);
    }
}

#[test]
fn the_trim_is_a_share_of_the_way_to_its_side() {
    for (degrees, share) in [(8.0, 0.5), (-5.0, -0.25), (0.0, 0.0), (16.0, 1.0)] {
        let sensed = sensed(installation(), |stand_in| {
            set(stand_in, "ELEVATOR TRIM POSITION", degrees);
        });
        let airframe = sensed.readings().airframe.unwrap().read_at(AT);
        close(airframe.pitch_trim, share);
        assert_eq!(airframe.on_ground.known(), Some(false));
    }
    let sensed = sensed(installation(), |stand_in| {
        set(stand_in, "ELEVATOR TRIM UP LIMIT", 0.0);
    });
    let trim = sensed.readings().airframe.unwrap().read_at(AT).pitch_trim;
    assert_eq!(trim.state(), State::NoData);
}

#[test]
fn a_radio_says_how_it_is() {
    let states = |name: &str, value| {
        let sensed = sensed(installation(), |stand_in| set(stand_in, name, value));
        let radios = sensed.readings().radios;
        [0, 1, 2, 3].map(|index: usize| {
            let radio = radios[index].read_at(AT);
            assert_eq!(radio.active.state(), radio.standby.state());
            radio.active.state()
        })
    };
    const V: State = State::Valid;
    const N: State = State::NoData;
    for (name, value, expected) in [
        ("COM STATUS:1", 0.0, [V, V, V, V]),
        ("COM STATUS:1", -1.0, [N, V, V, V]),
        ("COM STATUS:1", 1.0, [N, V, V, V]),
        ("COM STATUS:2", 2.0, [V, N, V, V]),
        ("COM STATUS:2", 3.0, [V, TOLD, V, V]),
        ("PARTIAL PANEL COMM", 1.0, [TOLD, TOLD, V, V]),
        ("PARTIAL PANEL COMM", 2.0, [N, N, V, V]),
        ("NAV AVAILABLE:2", 0.0, [V, V, V, N]),
    ] {
        assert_eq!(states(name, value), expected, "{name} {value}");
    }
}

#[test]
fn a_frequency_is_a_whole_number_of_kilohertz_and_never_zero() {
    let sensed = sensed(installation(), |stand_in| {
        set(stand_in, "NAV ACTIVE FREQUENCY:1", 110_499.999_999_9);
        set(stand_in, "NAV STANDBY FREQUENCY:1", 0.0);
    });
    let radio = sensed.readings().radios[2].read_at(AT);
    assert_eq!(radio.active.valid().unwrap().0, 110_500.0);
    assert_eq!(radio.standby.state(), State::NoData);
}

#[test]
fn a_bus_has_the_number_of_its_place() {
    let fitted = Installation {
        buses: &[7, 1],
        ..installation()
    };
    let sensed = sensed(fitted, |_| {});
    let buses = sensed.readings().buses;
    assert_eq!(buses[0].from().unit().number, 1);
    assert_eq!(buses[0].read_at(AT).volts.state(), State::NoData);
    close(buses[1].read_at(AT).volts, 28.0);
}
