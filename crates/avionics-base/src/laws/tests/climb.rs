// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

/// Pascals at 5000 m in the standard atmosphere.
const HIGH_PA: f64 = 54_019.9;
/// 5 m/s in feet a minute.
const RATE: f64 = 984.252;

fn at(millis: u64) -> Time {
    Time::from_micros(millis * 1_000)
}

/// The pressure after `millis` of a climb from 5000 m at 5 m/s, by the usual short form of the
/// standard atmosphere below the tropopause.
fn rising(millis: u64) -> Option<f64> {
    let height_m = 5_000.0 + 5.0 * millis as f64 / 1_000.0;
    Some(101_325.0 * libm::pow(1.0 - 2.255_77e-5 * height_m, 5.255_88))
}

fn rate(climb: &Climb) -> f64 {
    climb.vertical_speed().expect("two measurements").0
}

#[test]
fn a_steady_climb_has_its_vertical_speed_at_any_rate_of_measuring() {
    for period in [8, 20, 25, 100] {
        let mut climb = Climb::default();
        for count in 0..=(15_000 / period) {
            let millis = count * period;
            climb.measure(at(millis), rising(millis), None);
        }
        close(rate(&climb), RATE, 0.2);
    }
}

#[test]
fn the_filter_gives_what_the_decks_flew_with_before() {
    // The filter as it stood in a deck, over steps of 20 ms.
    fn before([mut height_m, mut climb_m_s]: [f64; 2], measured_m: f64, upward: f64) -> [f64; 2] {
        let dt_s = 0.02;
        let error_m = measured_m - height_m;
        climb_m_s += (upward + 0.8 * 0.8 * error_m) * dt_s;
        height_m += (climb_m_s + 2.0 * 0.8 * 0.8 * error_m) * dt_s;
        [height_m, climb_m_s]
    }
    let mut climb = Climb::default();
    climb.measure(at(0), Some(HIGH_PA), None);
    let mut theirs = [super::super::air::height_m(HIGH_PA).expect("in range"), 0.0];
    for step in 1..=2_000_u64 {
        let turn = step as f64 / 150.0;
        let (pressure, upward) = (HIGH_PA - 300.0 * libm::sin(turn), 0.4 * libm::sin(turn));
        climb.measure(at(step * 20), Some(pressure), Some(upward));
        let measured_m = super::super::air::height_m(pressure).expect("in range");
        theirs = before(theirs, measured_m, upward);
        let [height_m, climb_m_s] = theirs;
        let feet = climb.pressure_altitude().expect("measured").0;
        assert_eq!(feet.to_bits(), (height_m * 3.280_839_895).to_bits());
        let fpm = climb_m_s * 3.280_839_895 * 60.0;
        assert_eq!(rate(&climb).to_bits(), fpm.to_bits());
    }
}

#[test]
fn one_measurement_has_an_altitude_and_no_vertical_speed_however_often_it_is_told() {
    let mut climb = Climb::default();
    for _ in 0..3 {
        climb.measure(at(0), Some(HIGH_PA), Some(1.0));
        assert!(climb.pressure_altitude().is_some());
        assert_eq!(climb.vertical_speed(), None);
    }
    climb.measure(at(20), rising(20), None);
    let once = climb;
    climb.measure(at(20), rising(20), None);
    assert_eq!(climb, once);
}

#[test]
fn a_gap_a_jump_and_a_flight_taken_back_begin_anew() {
    let mut flown = Climb::default();
    for count in 0..100 {
        flown.measure(at(count * 20), rising(count * 20), None);
    }
    let last = Duration::from_millis(99 * 20).as_millis() as u64;
    let jumped = Some(HIGH_PA - 2_000.0);
    for (millis, pressure) in [
        (last + 501, rising(last)),
        (last + 20, jumped),
        (0, rising(last)),
    ] {
        let mut climb = flown;
        climb.measure(at(millis), pressure, None);
        assert!(climb.pressure_altitude().is_some());
        assert_eq!(climb.vertical_speed(), None, "{millis}");
    }
    let mut climb = flown;
    climb.measure(at(last + 500), rising(last + 500), None);
    assert!(climb.vertical_speed().is_some());
}

#[test]
fn without_a_pressure_nothing_is_left() {
    for bad in [None, Some(f64::NAN), Some(0.0)] {
        let mut climb = Climb::default();
        climb.measure(at(0), rising(0), None);
        climb.measure(at(20), rising(20), Some(f64::NAN));
        assert!(rate(&climb).is_finite());
        climb.measure(at(40), bad, None);
        assert_eq!(climb, Climb::default());
    }
}

#[test]
fn an_acceleration_beyond_all_measure_does_not_stay_in_it() {
    let mut climb = Climb::default();
    climb.measure(at(0), rising(0), None);
    climb.measure(at(20), rising(20), Some(f64::MAX));
    assert_eq!(climb.vertical_speed(), None);
    for count in 2..1_000 {
        climb.measure(at(count * 20), rising(count * 20), None);
    }
    close(rate(&climb), RATE, 0.2);
}
