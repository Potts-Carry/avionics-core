// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the crew turns in X-Plane.

use avionics_base::readings::{AltimeterSetting, Bearing, Feet};

use super::Datarefs;
use crate::Change;
use crate::dials::Dials;

const ALTIMETER: &str = "sim/cockpit2/gauges/actuators/barometer_setting_in_hg_pilot";
const HEADING: &str = "sim/cockpit2/autopilot/heading_dial_deg_mag_pilot";
const ALTITUDE: &str = "sim/cockpit2/autopilot/altitude_dial_ft";
const COURSE: &str = "sim/cockpit2/radios/actuators/nav2_obs_deg_mag_pilot";

fn altimeter(hundredths: u16) -> Change {
    Change::Altimeter(AltimeterSetting::InchesOfMercury { hundredths })
}

#[test]
fn what_is_turned_is_told_once() {
    let mut datarefs = Datarefs::flying();
    let mut dials = Dials::default();
    for (path, value) in [(ALTIMETER, 30.01), (HEADING, 360.0), (ALTITUDE, 5_000.0)] {
        datarefs.set(path, value);
    }
    let course = |nav, degrees| Change::Course {
        nav,
        course: Bearing(degrees),
    };
    let all = [
        altimeter(3_001),
        Change::Heading(Bearing(0.0)),
        Change::Altitude(Feet(5_000.0)),
        course(1, 0.0),
        course(2, 0.0),
    ];
    assert_eq!(
        dials.turned(&datarefs.record()),
        all,
        "as the cockpit is set"
    );
    assert_eq!(dials.turned(&datarefs.record()), []);
    // Less than a click is no turn.
    datarefs.set(ALTIMETER, 30.012);
    assert_eq!(dials.turned(&datarefs.record()), []);
    datarefs.set(ALTIMETER, 29.92);
    datarefs.set(COURSE, -90.0);
    let turned = [altimeter(2_992), course(2, 270.0)];
    assert_eq!(dials.turned(&datarefs.record()), turned);
}

#[test]
fn what_is_no_setting_is_no_turn() {
    let mut datarefs = Datarefs::flying();
    let mut dials = Dials::default();
    datarefs.set(ALTIMETER, 30.01);
    dials.turned(&datarefs.record());
    for sent in [f32::NAN, 0.0, -1.0, 1e9] {
        datarefs.set(ALTIMETER, sent);
        assert_eq!(dials.turned(&datarefs.record()), [], "{sent}");
    }
    datarefs.set(ALTIMETER, 30.01);
    assert_eq!(dials.turned(&datarefs.record()), [], "it is as before");
}
