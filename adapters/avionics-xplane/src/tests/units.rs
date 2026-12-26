// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Units with their laws, their faults and what they remember.

use std::time::Duration;

use avionics_base::readings::{Failure, State};
use avionics_base::time::Time;

use super::{Datarefs, close, installation};
use crate::{Sensed, Sensors};

const GAUGES: &str = "sim/cockpit2/gauges/indicators";
const AT: Time = Time::from_micros(5_000_000);

/// What the units say after they have measured for a while.
fn sensed(datarefs: &Datarefs) -> Sensed {
    let mut sensors = Sensors::new(installation());
    let frames = (0..=25).map(|frame| Time::from_micros(4_500_000 + 20_000 * frame));
    let last = frames
        .map(|at| sensors.sense_at(&datarefs.record(), at))
        .last();
    let last = last.unwrap();
    assert_eq!(last.readings().air[0].at(), AT);
    last
}

/// The names of the values that have failed, and whether each says so itself.
fn failed(sensed: &Sensed) -> Vec<&'static str> {
    let readings = sensed.readings();
    let attitude = readings.attitude[0].read_at(AT);
    let heading = readings.heading[0].read_at(AT);
    let air = readings.air[0].read_at(AT);
    let track = readings.track[0].read_at(AT);
    let position = readings.position[0].read_at(AT);
    let utc = readings.utc[0].read_at(AT);
    let radio = |index: usize| readings.radios[index].read_at(AT).active.state();
    let all = [
        ("pitch", attitude.pitch.state()),
        ("bank", attitude.bank.state()),
        ("side", attitude.side_force.state()),
        ("load", attitude.load_factor.state()),
        ("turn", attitude.turn.state()),
        ("heading", heading.magnetic.state()),
        ("magnetometer", heading.magnetometer),
        ("airspeed", air.airspeed.state()),
        ("mach", air.mach.state()),
        ("altitude", air.pressure_altitude.state()),
        ("climb", air.vertical_speed.state()),
        ("temperature", air.outside_temperature.state()),
        ("track", track.true_track.state()),
        ("ground speed", track.ground_speed.state()),
        ("latitude", position.latitude.state()),
        ("longitude", position.longitude.state()),
        ("height", position.height_above_sea.state()),
        ("sinking", position.vertical_speed.state()),
        ("time", utc.time.state()),
        (
            "variation",
            readings.variation.unwrap().read_at(AT).east.state(),
        ),
        ("com 1", radio(0)),
        ("com 2", radio(1)),
        ("nav 1", radio(2)),
        ("nav 2", radio(3)),
    ];
    let of = |(name, state)| match state {
        State::Valid => None,
        State::Failed(Failure::Told) => Some(name),
        other => panic!("{name}: {other:?}"),
    };
    all.into_iter().filter_map(of).collect()
}

#[test]
fn a_unit_that_xplane_fails_fails_here_and_no_other() {
    let of_attitude = ["pitch", "bank", "side", "load", "turn", "heading"];
    for (failure, names) in [
        ("rel_g_arthorz", &of_attitude[..]),
        // Of the horizon with a needle, and yet the attitude for glass displays stands still.
        ("rel_ss_ahz", &of_attitude[..]),
        ("rel_g_magmtr", &["heading", "magnetometer"]),
        (
            "rel_adc_comp",
            &["airspeed", "mach", "altitude", "climb", "temperature"],
        ),
        ("rel_g_asi", &["airspeed", "mach"]),
        ("rel_g_alt", &["mach", "altitude"]),
        ("rel_g_oat", &["temperature"]),
        ("rel_g_vvi", &["climb"]),
        (
            "rel_gps",
            &[
                "track",
                "ground speed",
                "latitude",
                "longitude",
                "height",
                "sinking",
                "time",
                "variation",
            ],
        ),
        ("rel_com1", &["com 1"]),
        ("rel_nav2", &["nav 2"]),
        ("rel_navcom2", &["com 2", "nav 2"]),
    ] {
        let mut datarefs = Datarefs::flying();
        let path = format!("sim/operation/failures/{failure}");
        datarefs.set(&path, 6.0);
        assert_eq!(failed(&sensed(&datarefs)), names, "{failure}");
        // It may fail some day, or at a key; it has not failed.
        datarefs.set(&path, 2.0);
        assert!(failed(&sensed(&datarefs)).is_empty(), "{failure}");
    }
}

#[test]
fn a_radio_that_is_off_has_no_data_and_has_not_failed() {
    let mut datarefs = Datarefs::flying();
    datarefs.set("sim/cockpit2/radios/actuators/com1_power", 0.0);
    let states = |datarefs: &Datarefs| {
        let sensed = sensed(datarefs);
        let radio = sensed.readings().radios[0].read_at(AT);
        [radio.active.state(), radio.standby.state()]
    };
    assert_eq!(states(&datarefs), [State::NoData; 2]);
    datarefs.set("sim/operation/failures/rel_com1", 6.0);
    assert_eq!(states(&datarefs), [State::Failed(Failure::Told); 2]);
}

#[test]
fn a_receiver_that_hardly_moves_tells_no_track() {
    let mut datarefs = Datarefs::flying();
    for (metres_a_second, state) in [(2.5, State::NoData), (2.6, State::Valid)] {
        datarefs.set("sim/flightmodel/position/groundspeed", metres_a_second);
        let track = sensed(&datarefs).readings().track[0].read_at(AT);
        assert_eq!(track.true_track.state(), state);
        assert_eq!(track.ground_speed.state(), State::Valid);
    }
}

#[test]
fn wind_from_behind_is_no_airspeed_and_no_fault() {
    let mut datarefs = Datarefs::flying();
    datarefs.set(&format!("{GAUGES}/airspeed_kts_pilot"), -4.0);
    close(
        sensed(&datarefs).readings().air[0].read_at(AT).airspeed,
        0.0,
    );
}

#[test]
fn a_banked_turn_is_felt_by_two_gyroscopes() {
    let mut datarefs = Datarefs::flying();
    for (path, value) in [
        ("sim/cockpit2/gauges/indicators/roll_AHARS_deg_pilot", 19.0),
        ("sim/cockpit2/gauges/indicators/pitch_AHARS_deg_pilot", 0.0),
        ("sim/flightmodel/position/Q", 1.19),
        ("sim/flightmodel/position/R", 4.17),
    ] {
        datarefs.set(path, value);
    }
    let turn = |datarefs: &Datarefs| {
        let sensed = sensed(datarefs);
        let attitude = sensed.readings().attitude[0].read_at(AT);
        attitude.turn.valid().unwrap().0
    };
    // X-Plane's heading went round with 4.2 degrees a second, by a bank read off roughly.
    let rate = turn(&datarefs);
    assert!((rate - 4.2).abs() < 0.2, "{rate}");
    datarefs.set("sim/flightmodel/position/Q", 0.0);
    datarefs.set("sim/flightmodel/position/R", -3.0);
    assert!(turn(&datarefs) < 0.0);
    // With the nose up 60 degrees the heading goes round twice as fast as the yaw.
    datarefs.set("sim/cockpit2/gauges/indicators/roll_AHARS_deg_pilot", 0.0);
    datarefs.set("sim/cockpit2/gauges/indicators/pitch_AHARS_deg_pilot", 60.0);
    let rate = turn(&datarefs);
    assert!((rate + 6.0).abs() < 1e-3, "{rate}");
}

#[test]
fn the_pressure_altitude_does_not_depend_on_the_setting_of_the_altimeter() {
    let setting = "sim/cockpit2/gauges/actuators/barometer_setting_in_hg_stby";
    let mut datarefs = Datarefs::flying();
    let mut altitude = |inhg, indicated| {
        datarefs.set(setting, inhg);
        datarefs.set(&format!("{GAUGES}/altitude_ft_stby"), indicated);
        sensed(&datarefs).readings().air[0]
            .read_at(AT)
            .pressure_altitude
    };
    // Altimeters with these settings, all at 4,000 ft of pressure altitude, on X-Plane 12.4.4.
    for (inhg, indicated) in [(29.921_26, 4_000.0), (30.42, 4_458.0)] {
        let feet = altitude(inhg, indicated).valid().unwrap().0;
        assert!((feet - 4_000.0).abs() < 2.0, "{inhg}: {feet}");
    }
    assert_eq!(altitude(0.0, 4_000.0).state(), State::NoData, "it has none");
}

#[test]
fn the_vertical_speed_is_that_of_the_pressure_altitude() {
    let mut sensors = Sensors::new(installation());
    let mut datarefs = Datarefs::flying();
    let mut at = Time::START;
    let mut climb = |altitude: f32| {
        at = at.after(Duration::from_millis(50));
        datarefs.set(&format!("{GAUGES}/altitude_ft_stby"), altitude);
        let sensed = sensors.sense_at(&datarefs.record(), at);
        sensed.readings().air[0].read_at(at).vertical_speed
    };
    assert_eq!(climb(3_000.0).state(), State::NoData, "it was one altitude");
    let last = (1_u16..400).map(|n| climb(3_000.0 + 0.5 * f32::from(n)));
    let last = last.last().unwrap().valid().unwrap().0;
    assert!((last - 600.0).abs() < 5.0, "{last}");
    assert_eq!(climb(9_000.0).state(), State::NoData, "it was put there");
}
