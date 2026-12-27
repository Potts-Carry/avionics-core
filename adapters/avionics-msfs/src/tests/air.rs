// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The Mach number and the temperature outside.

use avionics_base::laws::true_airspeed;
use avionics_base::readings::{AirData, Failure};

use super::*;

fn air(change: impl FnOnce(&mut StandIn)) -> AirData {
    sensed(installation(), change).readings().air[0].read_at(AT)
}

#[test]
fn the_true_airspeed_follows_from_the_temperature_of_the_still_air() {
    let air = air(|_| {});
    close(air.outside_temperature, 9.056_4);
    let mach = air.mach.valid().unwrap();
    let outside = air.outside_temperature.valid().unwrap();
    let true_airspeed = true_airspeed(mach, outside).unwrap();
    // 100 knots in the standard air at 3000 feet, where it is 0.915 as dense as at the sea.
    assert!((true_airspeed.0 - 104.5).abs() < 0.1, "{true_airspeed:?}");
}

#[test]
fn the_mach_number_ends_with_either_pressure() {
    for fault in ["AIRSPEED", "ALTIMETER"] {
        for (value, state) in [
            (1.0, State::Failed(Failure::Told)),
            (2.0, State::NoData),
            (0.0, State::Valid),
        ] {
            let air = air(|stand_in| {
                set(stand_in, &format!("PARTIAL PANEL {fault}"), value);
            });
            assert_eq!(air.mach.state(), state, "{fault} {value}");
            assert_eq!(air.outside_temperature.state(), State::Valid);
        }
    }
    for name in ["AIRSPEED INDICATED", "PRESSURE ALTITUDE"] {
        let forgotten = air(|stand_in| stand_in.forget(name));
        assert_eq!(forgotten.mach.state(), State::NoData, "{name}");
        let none = air(|stand_in| set(stand_in, name, f64::NAN));
        let not_finite = State::Failed(Failure::NotFinite);
        assert_eq!(none.mach.state(), not_finite, "{name}");
    }
    let behind = air(|stand_in| set(stand_in, "AIRSPEED INDICATED", -5.0));
    close(behind.mach, 0.0);
}

#[test]
fn a_thermometer_that_is_not_fitted_or_not_told_of_has_no_data() {
    let forgotten = air(|stand_in| stand_in.forget("AMBIENT TEMPERATURE"));
    assert_eq!(forgotten.outside_temperature.state(), State::NoData);
    let mut without = installation();
    without.ranges.outside_temperature = None;
    let asked = without.wanted().variables;
    assert!(
        asked
            .iter()
            .all(|asked| asked.name != "AMBIENT TEMPERATURE")
    );
    let sensed = sensed(without, |_| {});
    let air = sensed.readings().air[0].read_at(AT);
    assert_eq!(air.outside_temperature.state(), State::NoData);
    assert_eq!(air.mach.state(), State::Valid);
}
