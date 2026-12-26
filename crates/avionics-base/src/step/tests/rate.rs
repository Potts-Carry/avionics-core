// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

/// The rates at steps of 20 ms, each with what is said there.
fn rates(rate: &mut Rate, messages: &[Message<One>]) -> Vec<Option<f64>> {
    let mut clock = Clock::new();
    let steps = messages.iter().zip(0..);
    steps
        .map(|(message, step)| {
            let tick = clock.tick(at(step * 20)).expect("a later step");
            rate.step(&tick, message, One::value)
        })
        .collect()
}

#[test]
fn a_rate_goes_by_the_time_between_two_measurements() {
    let said = [
        told(1, 0, Some(1.0)),
        told(1, 0, Some(1.0)),
        told(1, 25, Some(2.0)),
        told(1, 25, Some(2.0)),
    ];
    let known = Some(40.0);
    assert_eq!(rates(&mut Rate::new(), &said), [None, None, known, known]);
}

#[test]
fn a_rate_begins_anew_with_another_unit_and_after_a_missing_value() {
    let said = [
        told(1, 0, Some(1.0)),
        told(2, 20, Some(3.0)),
        told(2, 40, Some(3.0)),
        told(2, 60, None),
        told(2, 80, Some(5.0)),
        told(2, 70, Some(4.0)),
    ];
    let wanted = [None, None, Some(0.0), None, None, None];
    assert_eq!(rates(&mut Rate::new(), &said), wanted);
}

#[test]
fn an_angle_goes_the_shorter_way() {
    let said = [told(1, 0, Some(359.0)), told(1, 20, Some(1.0))];
    let turned = rates(&mut Rate::of_angle(), &said)[1].expect("a rate");
    assert!((turned - 100.0).abs() < 1e-9, "{turned}");
}

#[test]
fn a_rate_is_not_known_over_a_gap_nor_longer_than_its_measurement() {
    let mut rate = Rate::new();
    let mut clock = Clock::new();
    let mut step = |millis, message: &Message<One>| {
        let tick = clock.tick(at(millis)).expect("a later step");
        rate.step(&tick, message, One::value)
    };
    assert_eq!(step(0, &told(1, 0, Some(0.0))), None);
    assert_eq!(step(20, &told(1, 20, Some(1.0))), Some(50.0));
    assert_eq!(step(120, &told(1, 120, Some(2.0))), None, "a gap");
    let last = told(1, 140, Some(3.0));
    assert_eq!(step(140, &last), Some(50.0));
    let old = ms(140) + Kind::Attitude.limits().no_data_after;
    for millis in (160..500).step_by(20) {
        let wanted = (ms(millis) <= old).then_some(50.0);
        assert_eq!(step(millis, &last), wanted, "{millis}");
    }
}

/// A new measurement comes just before the old one would be too old, though the two lie
/// farther apart than that.
#[test]
fn two_measurements_too_far_apart_give_no_rate() {
    let first = told(1, 0, Some(0.0));
    let mut said = [first; 14];
    said[13] = told(1, 260, Some(9.0));
    assert_eq!(rates(&mut Rate::new(), &said)[13], None);
}

const OVER: Duration = Duration::from_secs(1);

/// What grows by 2.5 in a second, from 100 on.
fn growing(millis: u64) -> f64 {
    100.0 + 2.5 * millis as f64 / 1_000.0
}

/// The rates smoothed over a second, of what is measured at these milliseconds. The steps are
/// 20 ms apart, and each is told the last measurement.
fn smoothed(measured: impl IntoIterator<Item = (u64, f64)>) -> Vec<Option<f64>> {
    let mut messages: Vec<Message<One>> = Vec::new();
    for (millis, value) in measured {
        let last = messages.last().copied();
        while let Some(last) = last.filter(|_| messages.len() as u64 * 20 < millis) {
            messages.push(last);
        }
        messages.push(told(1, millis, Some(value)));
    }
    rates(&mut Rate::new().smoothed(OVER), &messages)
}

fn close(value: Option<f64>, wanted: f64, by: f64) {
    let value = value.expect("a rate");
    assert!((value - wanted).abs() <= by, "{value} is not {wanted}");
}

#[test]
fn a_smoothed_rate_of_a_steady_change_is_right_from_its_first_moment_at_any_pace() {
    for period in [20, 40, 100, 200] {
        let told =
            smoothed((0..=5_000 / period).map(|count| (count * period, growing(count * period))));
        for (rate, step) in told.into_iter().zip(0_u64..) {
            let measured = step * 20 / period * period;
            assert_eq!(rate.is_some(), measured >= 1_000, "{period} {measured}");
            if rate.is_some() {
                close(rate, 2.5, 1e-9);
            }
        }
    }
}

#[test]
fn unequal_steps_are_smoothed_as_equal_ones() {
    // It stays for two seconds and grows then, so the weights count.
    let bent = |millis: u64| (millis, growing(millis.max(2_000)));
    let equal = smoothed((0..=150).map(|step| bent(step * 20)));
    let turns = (0..=7).flat_map(|turn| [0, 20, 80, 180].map(|part| turn * 400 + part));
    let unequal = smoothed(
        turns
            .filter(|millis| *millis < 3_000)
            .chain([3_000])
            .map(bent),
    );
    // One time constant after the corner 1 - 1/e of the way is gone, and three seconds have
    // 1 - 1/e^3 of the weight.
    let wanted = 2.5 * (1.0 - libm::exp(-1.0)) / (1.0 - libm::exp(-3.0));
    for told in [equal, unequal] {
        assert_eq!(told.len(), 151);
        close(told[150], wanted, 1e-9);
    }
}

#[test]
fn noise_is_smoothed_away() {
    // Every other measurement is a tenth too large, which is 5 in a second from one to the next.
    let noisy = |step: u64| (step * 20, growing(step * 20) + 0.1 * (step % 2) as f64);
    for rate in smoothed((0..=500).map(noisy)).into_iter().skip(50) {
        close(rate, 2.5, 0.17);
    }
}

#[test]
fn a_smoothed_rate_begins_anew_as_every_rate_does() {
    let begun = |then: [Message<One>; 2]| {
        let steady = (0..=100).map(|step| told(1, step * 20, Some(growing(step * 20))));
        let mut rate = Rate::new().smoothed(OVER);
        let told = rates(&mut rate, &steady.chain(then).collect::<Vec<_>>());
        close(told[100], 2.5, 1e-9);
        [told[101], told[102]]
    };
    let next = |number, value| [2_020, 2_040].map(|millis| told(number, millis, value));
    assert_eq!(begun(next(1, None)), [None; 2], "no value");
    assert_eq!(begun(next(2, Some(9.0))), [None; 2], "another unit");
    let back = [1_990, 2_010].map(|millis| told(1, millis, Some(9.0)));
    assert_eq!(begun(back), [None; 2], "time goes back");

    let mut rate = Rate::new().smoothed(OVER);
    let mut clock = Clock::new();
    let mut step = |millis| {
        let tick = clock.tick(at(millis)).expect("a later step");
        rate.step(&tick, &told(1, millis, Some(growing(millis))), One::value)
    };
    for millis in (0..=2_000).step_by(20) {
        step(millis);
    }
    assert!(step(2_020).is_some());
    for millis in (2_120..3_120).step_by(20) {
        assert_eq!(step(millis), None, "a gap");
    }
    close(step(3_120), 2.5, 1e-9);
}

#[test]
fn a_change_beyond_all_measure_does_not_stay_in_a_smoothed_rate() {
    let mut rate = Rate::new().smoothed(OVER);
    let mut clock = Clock::new();
    let mut last = None;
    for step in 0..=60 {
        let tick = clock.tick(at(step * 20)).expect("a later step");
        let value = if step == 1 { f64::MAX } else { 0.0 };
        last = rate.step(&tick, &told(1, step * 20, Some(0.0)), |_| Some(value));
    }
    assert_eq!(last, Some(0.0));
}
