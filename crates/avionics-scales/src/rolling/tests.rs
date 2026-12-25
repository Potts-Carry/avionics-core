// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

/// Compares the figures of a wheel, which has to show some.
fn near<T: PartialEq + core::fmt::Debug, const N: usize>(
    shown: &Option<[(T, f64); N]>,
    wanted: &[(T, f64)],
) {
    let shown = shown.as_ref().unwrap();
    assert_eq!(shown.len(), wanted.len());
    for ((figure, above), (other, place)) in shown.iter().zip(wanted) {
        assert_eq!(figure, other, "{shown:?}");
        assert!((above - place).abs() < 1e-6, "{shown:?}");
    }
}

#[test]
fn the_lowest_wheel_turns_all_the_time_and_greater_values_come_from_above() {
    let ones = |value| lowest(value, 1.0, 10);
    near(&ones(247.0), &[(6, -1.0), (7, 0.0), (8, 1.0), (9, 2.0)]);
    near(
        &ones(249.25),
        &[(8, -1.25), (9, -0.25), (0, 0.75), (1, 1.75)],
    );
    let twenties = |value| lowest(value, 20.0, 5);
    near(
        &twenties(1_550.0),
        &[(1, -1.5), (2, -0.5), (3, 0.5), (4, 1.5)],
    );
}

/// What stands in the counters of 02177-03b#fig-2-5 and #fig-2-8.
#[test]
fn knots_feet_and_meters_roll_with_the_steps_of_the_guide() {
    // 70 knots between 1 above and 9 below.
    near(
        &lowest(70.0, 1.0, 10),
        &[(9, -1.0), (0, 0.0), (1, 1.0), (2, 2.0)],
    );
    // 1,110 feet: 20 as far above the middle as 00 is below it, after 11.
    near(
        &lowest(1_110.0, 20.0, 5),
        &[(4, -1.5), (0, -0.5), (1, 0.5), (2, 1.5)],
    );
    near(
        &higher(1_110.0, 100.0, 20.0),
        &[(Some(1), 0.0), (Some(2), 1.0)],
    );
    // 1,620 meters between 30 above and 10 below, after 16. The hundreds turn from 1,690 on.
    near(
        &lowest(1_620.0, 10.0, 10),
        &[(1, -1.0), (2, 0.0), (3, 1.0), (4, 2.0)],
    );
    near(
        &higher(1_620.0, 100.0, 10.0),
        &[(Some(6), 0.0), (Some(7), 1.0)],
    );
    near(
        &higher(1_695.0, 100.0, 10.0),
        &[(Some(6), -0.5), (Some(7), 0.5)],
    );
}

#[test]
fn below_zero_the_lowest_wheel_counts_the_other_way() {
    let twenties = |value| lowest(value, 20.0, 5);
    near(&twenties(0.0), &[(1, -1.0), (0, 0.0), (1, 1.0), (2, 2.0)]);
    near(
        &twenties(-30.0),
        &[(3, -1.5), (2, -0.5), (1, 0.5), (0, 1.5)],
    );
}

#[test]
fn a_higher_wheel_turns_only_with_the_last_step_of_the_lowest() {
    let some = |[a, b]: [(u8, f64); 2]| [(Some(a.0), a.1), (Some(b.0), b.1)];
    near(&higher(247.9, 10.0, 1.0), &some([(4, 0.0), (5, 1.0)]));
    near(&higher(249.5, 10.0, 1.0), &some([(4, -0.5), (5, 0.5)]));
    near(&higher(250.0, 10.0, 1.0), &some([(5, 0.0), (6, 1.0)]));
    near(&higher(249.5, 100.0, 1.0), &some([(2, 0.0), (3, 1.0)]));
    near(&higher(299.5, 100.0, 1.0), &some([(2, -0.5), (3, 0.5)]));
    near(&higher(9_970.0, 100.0, 20.0), &some([(9, 0.0), (0, 1.0)]));
    near(&higher(9_990.0, 100.0, 20.0), &some([(9, -0.5), (0, 0.5)]));
}

#[test]
fn a_zero_before_the_number_is_left_out_and_one_in_it_stays() {
    near(&higher(99.5, 100.0, 1.0), &[(None, -0.5), (Some(1), 0.5)]);
    near(&higher(45.0, 100.0, 1.0), &[(None, 0.0), (Some(1), 1.0)]);
    near(
        &higher(1_045.0, 100.0, 20.0),
        &[(Some(0), 0.0), (Some(1), 1.0)],
    );
    // Zero stands as what is above it does: the next figure comes from above.
    near(&higher(0.0, 100.0, 1.0), &[(None, 0.0), (Some(1), 1.0)]);
}

#[test]
fn below_zero_a_higher_wheel_turns_the_other_way() {
    near(
        &higher(-190.0, 100.0, 20.0),
        &[(Some(1), 0.5), (Some(2), -0.5)],
    );
}

#[test]
fn a_counter_has_all_its_wheels() {
    let shown = Counter::<3>::of(1_110.0, 20.0, 5).unwrap();
    near(
        &Some(shown.lowest),
        &[(4, -1.5), (0, -0.5), (1, 0.5), (2, 1.5)],
    );
    let [hundreds, thousands, more] = shown.higher;
    near(&Some(hundreds), &[(Some(1), 0.0), (Some(2), 1.0)]);
    near(&Some(thousands), &[(Some(1), 0.0), (Some(2), 1.0)]);
    near(&Some(more), &[(None, 0.0), (Some(1), 1.0)]);
}

#[test]
fn a_value_that_needs_one_wheel_more_is_not_shown_without_its_first_figure() {
    let three = |value| Counter::<2>::of(value, 1.0, 10).is_some();
    // From 999 on a one would roll in before it.
    assert_eq!(
        [999.0, 999.5, 1_000.0, 1_234.0].map(three),
        [true, false, false, false]
    );
    assert_eq!([-999.0, -999.5, -1_234.0].map(three), [true, false, false]);
    let feet = |value| Counter::<3>::of(value, 20.0, 5).is_some();
    assert_eq!(
        [99_980.0, 99_990.0, 100_000.0].map(feet),
        [true, false, false]
    );
    let alone = |value| Counter::<0>::of(value, 1.0, 10).is_some();
    assert_eq!([9.0, 9.5, 10.0].map(alone), [true, false, false]);
}

#[test]
fn what_no_counter_shows_has_no_figures() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300] {
        assert_eq!(lowest(value, 20.0, 5), None, "{value}");
        assert_eq!(higher(value, 100.0, 20.0), None, "{value}");
        assert_eq!(Counter::<3>::of(value, 20.0, 5), None, "{value}");
    }
}

#[test]
fn a_wheel_without_figures_or_steps_shows_nothing() {
    assert_eq!(Counter::<2>::of(120.0, 1.0, 0), None);
    for odd in [0.0, f64::NAN] {
        assert_eq!(lowest(120.0, odd, 10), None);
        assert_eq!(higher(120.0, odd, 1.0), None);
        assert_eq!(higher(120.0, 100.0, odd), None);
    }
}
