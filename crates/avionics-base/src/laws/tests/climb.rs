// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;
use crate::readings::FeetPerMinute;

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
    climb.vertical_speed().expect("half a second").0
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
    for step in 0..=25 {
        assert_eq!(climb.running(), None);
        climb.measure(at(step * 20), Some(HIGH_PA), None);
    }
    // Both go on from the same state when the start is over.
    let mut theirs = climb.running().expect("half a second");
    for step in 26..=2_000_u64 {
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
fn the_first_half_second_has_an_altitude_and_no_vertical_speed_however_often_it_is_told() {
    let mut climb = Climb::default();
    for step in 0..25 {
        for _ in 0..3 {
            climb.measure(at(step * 20), rising(step * 20), None);
            assert!(climb.pressure_altitude().is_some());
            assert_eq!(climb.vertical_speed(), None);
        }
    }
    climb.measure(at(500), rising(500), None);
    close(rate(&climb), RATE, 0.2);
    let mut climb = Climb::default();
    climb.measure(at(0), rising(0), None);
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

    // After the jump the aircraft stands, and no rate of before is left.
    let mut climb = flown;
    for count in 0..500 {
        climb.measure(at(last + 20 + count * 20), jumped, None);
        assert_eq!(climb.vertical_speed().is_some(), count >= 25);
        if count >= 25 {
            close(rate(&climb), 0.0, 1e-6);
        }
    }
}

#[test]
fn without_a_pressure_nothing_is_left() {
    for bad in [None, Some(f64::NAN), Some(0.0)] {
        let mut climb = Climb::default();
        climb.measure(at(0), rising(0), None);
        for count in 1..=25 {
            climb.measure(at(count * 20), rising(count * 20), Some(f64::NAN));
        }
        close(rate(&climb), RATE, 0.2);
        climb.measure(at(520), bad, None);
        assert_eq!(climb, Climb::default());
    }
}

/// The greatest error of any vertical speed that is told, feet a minute, when the power comes
/// on in a steady climb of `fpm` and each pressure is off by up to `noise_pa`.
fn worst(fpm: f64, noise_pa: f64) -> f64 {
    let mut climb = Climb::default();
    let (mut worst, mut seed) = (0.0_f64, 1_u32);
    for count in 0..1_000_u32 {
        let feet = 3_000.0 + fpm * f64::from(count) / 3_000.0;
        let pascals = crate::laws::static_pressure(Feet(feet)).expect("in range");
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let off = f64::from(seed) / f64::from(u32::MAX) * 2.0 - 1.0;
        climb.measure(
            at(u64::from(count) * 20),
            Some(pascals + off * noise_pa),
            None,
        );
        assert_eq!(climb.vertical_speed().is_some(), count >= 25);
        if let Some(told) = climb.vertical_speed() {
            worst = worst.max((told.0 - fpm).abs());
        }
    }
    worst
}

#[test]
fn no_figure_after_power_on_is_wrong_by_a_step_of_a_display() {
    for fpm in [-258.0, 0.0, 1_500.0] {
        for noise_pa in [0.0, 0.5] {
            let worst = worst(fpm, noise_pa);
            assert!(worst < 50.0, "{fpm} with {noise_pa} Pa: {worst}");
        }
    }
}

#[test]
fn a_start_in_a_pull_up_has_the_rate_at_its_end() {
    // Up by 2 m/s², from level flight at 900 m.
    let mut climb = Climb::default();
    for count in 0..=25_u32 {
        let time_s = f64::from(count) / 50.0;
        let feet = (900.0 + time_s * time_s) * 3.280_839_895;
        let pascals = crate::laws::static_pressure(Feet(feet));
        climb.measure(at(u64::from(count) * 20), pascals, Some(2.0));
    }
    close(rate(&climb), 196.85, 0.1);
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

#[test]
fn the_start_keeps_nothing_that_is_not_finite() {
    for upward in [f64::MAX, f64::MIN, f64::INFINITY, f64::NAN] {
        let mut climb = Climb::default();
        for count in 0..400 {
            climb.measure(at(count * 5), rising(count * 5), Some(upward));
            let kept = std::format!("{climb:?}");
            assert!(!kept.contains("inf") && !kept.contains("NaN"), "{kept}");
        }
    }
}

#[test]
fn with_a_measured_rate_to_begin_with_there_is_no_half_second() {
    let begins_at = Some(FeetPerMinute(RATE));
    let mut climb = Climb::default();
    for count in 0..500 {
        climb.measure_from(at(count * 20), rising(count * 20), None, begins_at);
        // Its height is a step behind at first, and that swings it by 6.7 at most.
        close(rate(&climb), RATE, 10.0);
    }
    // After a gap it begins anew, and with it.
    climb.measure_from(at(20_000), rising(20_000), None, begins_at);
    close(rate(&climb), RATE, 0.5);
    // What is no rate is none.
    let mut climb = Climb::default();
    climb.measure_from(at(0), rising(0), None, Some(FeetPerMinute(f64::NAN)));
    assert_eq!(climb.vertical_speed(), None);
}

#[test]
fn only_the_start_takes_notice_of_a_rate_to_begin_with() {
    let [mut one, mut other] = [Climb::default(); 2];
    for count in 0..500 {
        let (now, pressure) = (at(count * 20), rising(count * 20));
        one.measure(now, pressure, None);
        let begins_at = (count > 0).then_some(FeetPerMinute(-3_000.0));
        other.measure_from(now, pressure, None, begins_at);
        assert_eq!(one, other);
    }
}

#[test]
fn a_wrong_rate_to_begin_with_dies_out() {
    for off in [-500.0, 500.0] {
        let mut climb = Climb::default();
        let begins_at = Some(FeetPerMinute(RATE + off));
        for count in 0..=1_000 {
            climb.measure_from(at(count * 20), rising(count * 20), None, begins_at);
            // Within a step of a display after 5 s, and gone after 20.
            if count > 250 {
                close(rate(&climb), RATE, 50.0);
            }
        }
        close(rate(&climb), RATE, 0.2);
    }
}
