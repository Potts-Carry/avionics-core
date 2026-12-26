// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;
use crate::readings::Knots;

/// ICAO Doc 7488 and U.S. Standard Atmosphere 1976, table I: geopotential metres and pascals.
const ATMOSPHERE: [(f64, f64); 7] = [
    (-2_000.0, 127_774.0),
    (0.0, 101_325.0),
    (1_000.0, 89_874.6),
    (3_048.0, 69_682.0),
    (5_000.0, 54_019.9),
    (11_000.0, 22_632.1),
    (20_000.0, 5_474.89),
];

#[test]
fn a_pressure_has_the_altitude_of_the_standard_atmosphere() {
    for (metres, pascals) in ATMOSPHERE {
        let feet = pressure_altitude(pascals).expect("in its range").0;
        close(feet, metres / 0.304_8, 1.0);
    }
}

#[test]
fn an_altitude_has_the_pressure_it_was_made_of() {
    // The first and the last row are the ends of the range, but for their last figure.
    for (metres, pascals) in ATMOSPHERE[1..6].iter().copied() {
        let made = static_pressure(Feet(metres / 0.304_8)).expect("in its range");
        close(made, pascals, 1.0);
    }
    for feet in (-6_500..=65_600_i32).step_by(100).map(f64::from) {
        let pressure = static_pressure(Feet(feet)).expect("in its range");
        close(
            pressure_altitude(pressure).expect("in its range").0,
            feet,
            1e-6,
        );
    }
    for feet in [
        -6_600.0,
        65_700.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert_eq!(static_pressure(Feet(feet)), None, "{feet}");
    }
}

#[test]
fn an_altimeter_set_for_a_station_shows_its_elevation_there() {
    // The reduction of the weather services in hectopascals and metres, Smithsonian
    // Meteorological Tables: it says what a station of this pressure and elevation reports.
    for (hpa, metres) in [(950.0, 500.0), (850.0, 1_500.0), (1_000.0, 100.0)] {
        let sum = libm::pow(hpa, 0.190_284) + 8.418_496_052_8e-5 * metres;
        let reported = libm::pow(sum, 1.0 / 0.190_284);
        let hundredths = libm::round(reported / 33.863_89 * 100.0) as u16;
        let there = pressure_altitude(hpa * 100.0).expect("in its range");
        let setting = AltimeterSetting::InchesOfMercury { hundredths };
        let shown = altitude(there, setting).expect("a setting").0;
        // Half of the last figure of the setting is 5 ft.
        close(shown, metres / 0.304_8, 7.0);
    }
}

#[test]
fn a_setting_shifts_the_altitude_as_the_decks_did_before() {
    // The law as it stood in a deck, bit for bit.
    let before = |pressure_ft: f64, inhg: f64| {
        pressure_ft + 145_366.45 * (1.0 - libm::pow(29.92 / inhg, 0.190_284))
    };
    for hundredths in 2_800..=3_100_u16 {
        for pressure_ft in [-1_000.0, 0.0, 8_437.5, 41_000.0] {
            let setting = AltimeterSetting::InchesOfMercury { hundredths };
            let shown = altitude(Feet(pressure_ft), setting).expect("a setting").0;
            let theirs = before(pressure_ft, f64::from(hundredths) / 100.0);
            assert_eq!(shown.to_bits(), theirs.to_bits());
        }
    }
}

#[test]
fn the_standard_setting_shows_the_pressure_altitude_and_both_units_agree() {
    let shown = |setting| altitude(Feet(5_000.0), setting).expect("a setting").0;
    close(shown(AltimeterSetting::Standard), 5_000.0, 0.0);
    // 30.00 inches are 1015.9 hectopascals.
    let inches = shown(AltimeterSetting::InchesOfMercury { hundredths: 3_000 });
    let hectopascals = shown(AltimeterSetting::Hectopascals { whole: 1_016 });
    close(inches, hectopascals, 3.0);
}

#[test]
fn an_indicator_follows_the_law_of_airspeed_indicators() {
    // 100 kt have 1630 Pa, and Mach 0.5 at sea level is half its speed of sound.
    close(airspeed(1_630.3).expect("subsonic").0, 100.0, 0.05);
    let half = SEA / 0.843_0 - SEA;
    close(airspeed(half).expect("subsonic").0, 330.7, 0.2);
    close(airspeed(0.0).expect("at rest").0, 0.0, 0.0);
}

const SEA: f64 = 101_325.0;

#[test]
fn an_airspeed_has_the_impact_pressure_that_shows_it() {
    // The same figures as above, the other way.
    let half = SEA / 0.843_0 - SEA;
    for (knots, pascals, within) in [(0.0, 0.0, 0.0), (100.0, 1_630.3, 1.5), (330.7, half, 25.0)] {
        let impact = impact_pressure(Knots(knots)).expect("subsonic");
        close(impact, pascals, within);
    }
    for knots in [1.0, 60.0, 250.0, 661.0] {
        let impact = impact_pressure(Knots(knots)).expect("subsonic");
        close(airspeed(impact).expect("subsonic").0, knots, 1e-6);
    }
    for knots in [-1.0, 662.0, f64::NAN, f64::INFINITY] {
        assert_eq!(impact_pressure(Knots(knots)), None, "{knots}");
    }
}

#[test]
fn a_ratio_of_pressures_has_the_mach_number_of_the_tables() {
    // NACA Report 1135, static over total pressure.
    for (wanted, ratio) in [(0.5, 0.843_0), (1.0, 0.528_3)] {
        for pascals in [SEA, 22_632.1] {
            let shown = mach(pascals / ratio - pascals, pascals).expect("subsonic");
            close(shown.0, wanted, 3e-4);
        }
    }
}

#[test]
fn high_up_an_airspeed_worked_out_from_density_would_be_too_low() {
    // Mach 0.75 at 37,000 ft: by the root of the density ratio it would be 229 kt.
    let static_pa = 21_662.7;
    let impact = static_pa * (libm::pow(1.0 + 0.2 * 0.75 * 0.75, 3.5) - 1.0);
    close(airspeed(impact).expect("subsonic").0, 242.0, 1.0);
    close(mach(impact, static_pa).expect("subsonic").0, 0.75, 1e-9);
}

#[test]
fn where_no_law_holds_there_is_no_value() {
    let none = [0.0, -1.0, 5_000.0, 130_000.0, f64::NAN, f64::INFINITY];
    for static_pa in none {
        assert_eq!(pressure_altitude(static_pa), None, "{static_pa}");
        assert_eq!(mach(100.0, static_pa), None, "{static_pa}");
    }
    for impact in [91_000.0, -5_000.0, f64::NAN, f64::INFINITY] {
        assert_eq!(airspeed(impact), None, "{impact}");
        assert_eq!(mach(impact, SEA), None, "{impact}");
    }
    for setting in [
        AltimeterSetting::Hectopascals { whole: 0 },
        AltimeterSetting::Hectopascals { whole: 2_000 },
        AltimeterSetting::InchesOfMercury { hundredths: 0 },
    ] {
        assert_eq!(altitude(Feet(0.0), setting), None, "{setting:?}");
    }
    assert_eq!(altitude(Feet(f64::NAN), AltimeterSetting::Standard), None);
}

#[test]
fn a_little_wind_from_behind_is_no_airspeed_and_no_fault() {
    close(airspeed(-100.0).expect("at rest").0, 0.0, 0.0);
    close(mach(-100.0, SEA).expect("at rest").0, 0.0, 0.0);
}

#[test]
fn the_true_airspeed_follows_the_speed_of_sound_in_air_of_that_temperature() {
    // U.S. Standard Atmosphere 1976, table I: degrees Celsius and metres a second.
    for (celsius, sound) in [(15.0, 340.294), (-17.474, 320.545), (-56.5, 295.069)] {
        for part in [0.0, 0.5, 1.0] {
            let shown = true_airspeed(Mach(part), Celsius(celsius)).expect("subsonic");
            close(shown.0, part * sound * 3_600.0 / 1_852.0, 0.02);
        }
    }
}

#[test]
fn a_temperature_or_a_mach_number_out_of_reason_has_no_true_airspeed() {
    for mach in [-0.1, 1.1, f64::NAN, f64::INFINITY] {
        assert_eq!(true_airspeed(Mach(mach), Celsius(15.0)), None, "{mach}");
    }
    for celsius in [-273.15, -300.0, 288.15, f64::NAN, f64::INFINITY] {
        assert_eq!(
            true_airspeed(Mach(0.5), Celsius(celsius)),
            None,
            "{celsius}"
        );
    }
}

#[test]
fn the_standard_atmosphere_is_no_warmer_than_itself() {
    // U.S. Standard Atmosphere 1976, table I: metres and degrees Celsius.
    for (metres, celsius) in [
        (-1_000.0, 21.5),
        (0.0, 15.0),
        (5_000.0, -17.5),
        (11_000.0, -56.5),
        (15_000.0, -56.5),
    ] {
        let there = Feet(metres / 0.304_8);
        for warmer in [-12.0, 0.0, 20.0] {
            let told = above_standard(there, Celsius(celsius + warmer)).expect("in its layers");
            close(told.0, warmer, 1e-9);
        }
    }
}

#[test]
fn air_out_of_reason_is_not_compared_with_the_standard() {
    for feet in [-9_000.0, 70_000.0, f64::NAN, f64::INFINITY] {
        assert_eq!(above_standard(Feet(feet), Celsius(0.0)), None, "{feet}");
    }
    for celsius in [-101.0, 71.0, f64::NAN] {
        assert_eq!(above_standard(Feet(0.0), Celsius(celsius)), None);
    }
}
