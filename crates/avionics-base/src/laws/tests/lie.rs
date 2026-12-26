// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

/// The rotation of an aircraft that turned to `heading`, then pitched, then banked, degrees.
fn turned([heading, pitch, bank]: [f64; 3]) -> [f64; 4] {
    let half = |degrees: f64| {
        let half = degrees.to_radians() / 2.0;
        (libm::sin(half), libm::cos(half))
    };
    let ((sh, ch), (sp, cp), (sb, cb)) = (half(heading), half(pitch), half(bank));
    [
        ch * cp * cb + sh * sp * sb,
        ch * cp * sb - sh * sp * cb,
        ch * sp * cb + sh * cp * sb,
        sh * cp * cb - ch * sp * sb,
    ]
}

fn lie(angles: [f64; 3]) -> Lie {
    Lie::of(turned(angles)).expect("a rotation")
}

#[test]
fn a_rotation_about_one_axis_has_its_own_sense() {
    // Sine and cosine of 22.5 degrees, written out.
    let (part, whole) = (0.382_683_432, 0.923_879_533);
    let of = |rotation| Lie::of(rotation).expect("a rotation");
    close(of([whole, part, 0.0, 0.0]).bank().0, 45.0, 1e-6);
    close(of([whole, 0.0, part, 0.0]).pitch().0, 45.0, 1e-6);
    close(of([whole, 0.0, 0.0, part]).heading().0, 45.0, 1e-6);
    close(of([whole, 0.0, 0.0, -part]).heading().0, 315.0, 1e-6);
}

#[test]
fn the_angles_come_back_from_their_rotation() {
    for angles in [
        [90.0, 10.0, 25.0],
        [200.0, -15.0, -60.0],
        [350.0, 80.0, 170.0],
    ] {
        // The negative of a rotation is the same one.
        for sign in [1.0, -1.0] {
            let lie = Lie::of(turned(angles).map(|part| part * sign)).expect("a rotation");
            let [heading, pitch, bank] = angles;
            close(lie.heading().0, heading, 1e-6);
            close(lie.pitch().0, pitch, 1e-6);
            close(lie.bank().0, bank, 1e-6);
        }
    }
}

#[test]
fn a_level_turn_has_its_rate_at_every_bank() {
    // Three degrees a second about the vertical, as the gyroscopes feel it.
    for bank in [0.0_f64, 25.0, -60.0] {
        let (sine, cosine) = (libm::sin(bank.to_radians()), libm::cos(bank.to_radians()));
        let rates = [0.0, 3.0, 3.0].map(f64::to_radians);
        let [_, right, down] = rates;
        let turn = lie([90.0, 0.0, bank]).turn([0.0, right * sine, down * cosine]);
        close(turn.expect("far from the vertical").0, 3.0, 1e-9);
    }
}

#[test]
fn near_the_vertical_no_rate_of_turn_is_told() {
    let rates = [0.0, 0.0, 0.1];
    assert!(lie([0.0, 84.0, 0.0]).turn(rates).is_some());
    assert_eq!(lie([0.0, 85.0, 0.0]).turn(rates), None);
    for bad in [f64::NAN, f64::INFINITY, f64::MAX] {
        assert_eq!(lie([0.0; 3]).turn([0.0, 0.0, bad]), None, "{bad}");
    }
}

#[test]
fn at_rest_nothing_goes_upward_however_the_aircraft_lies() {
    // The rest of the world holds it up with one g, whatever axis that is along.
    let force = |[_, pitch, bank]: [f64; 3]| {
        let (pitch, bank) = (pitch.to_radians(), bank.to_radians());
        let level = -9.806_65 * libm::cos(pitch);
        [
            9.806_65 * libm::sin(pitch),
            level * libm::sin(bank),
            level * libm::cos(bank),
        ]
    };
    for angles in [[0.0; 3], [10.0, 20.0, 0.0], [70.0, -30.0, 50.0]] {
        let upward = lie(angles).upward_m_s2(force(angles));
        close(upward.expect("measured"), 0.0, 1e-9);
    }
    let lifted = lie([0.0; 3]).upward_m_s2([0.0, 0.0, -11.806_65]);
    close(lifted.expect("measured"), 2.0, 1e-9);
    assert_eq!(lie([0.0; 3]).upward_m_s2([f64::NAN, 0.0, 0.0]), None);
}

#[test]
fn slip_is_told_in_g() {
    close(side_force(0.980_665).expect("measured").0, 0.1, 1e-12);
    assert_eq!(side_force(f64::NAN), None);
}

#[test]
fn what_is_no_rotation_lies_nowhere() {
    for bad in [[0.0; 4], [2.0, 0.0, 0.0, 0.0], [f64::NAN, 0.0, 0.0, 0.0]] {
        assert_eq!(Lie::of(bad), None);
    }
}

#[test]
fn the_load_factor_is_one_in_level_flight_and_above_zero_into_the_seat() {
    for (down_m_s2, factor) in [
        (-9.806_65, 1.0),
        (-19.613_3, 2.0),
        (0.0, 0.0),
        (9.806_65, -1.0),
    ] {
        close(load_factor(down_m_s2).expect("measured").0, factor, 1e-12);
    }
    for wrong in [f64::NAN, f64::INFINITY] {
        assert_eq!(load_factor(wrong), None);
    }
}
