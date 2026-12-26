// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;
use crate::earth::wrap_180;
use crate::legs::Wind;

fn of([heading, airspeed, track, ground_speed]: [f64; 4]) -> Option<(f64, f64)> {
    let its = wind(
        Bearing(heading),
        Knots(airspeed),
        Bearing(track),
        Knots(ground_speed),
    );
    its.map(|(from, speed)| (from.0, speed.0))
}

#[test]
fn it_comes_from_where_it_carries_the_aircraft_away() {
    for (moves, from, speed) in [
        // Against the nose, and from behind.
        ([90.0, 100.0, 90.0, 80.0], 90.0, 20.0),
        ([90.0, 100.0, 90.0, 130.0], 270.0, 30.0),
        // To the north through the air, and to the north-east over the ground.
        ([0.0, 100.0, 45.0, 141.421_356], 270.0, 100.0),
        // Three, four and five, across the north.
        ([350.0, 40.0, 350.0 + 36.869_898, 50.0], 260.0, 30.0),
        // It carries an aircraft that stands in the air.
        ([10.0, 0.0, 200.0, 15.0], 20.0, 15.0),
    ] {
        let (its_from, its_speed) = of(moves).expect("a wind");
        close(wrap_180(its_from - from), 0.0, 1e-4);
        close(its_speed, speed, 1e-4);
    }
    let (_, none) = of([123.0, 100.0, 123.0, 100.0]).expect("no wind is one too");
    close(none, 0.0, 1e-9);
}

#[test]
fn it_is_the_wind_that_a_flown_line_goes_by() {
    let blows = Wind {
        from_deg: 74.0,
        kt: 28.0,
    };
    let (heading, airspeed) = (60.0_f64, 129.0);
    let [ahead, aside] = wind_parts(Bearing(blows.from_deg), Knots(blows.kt), Bearing(heading));
    let ground_speed = libm::hypot(airspeed + ahead.0, aside.0);
    let track = heading + libm::atan2(aside.0, airspeed + ahead.0).to_degrees();
    let (from, speed) = of([heading, airspeed, track, ground_speed]).expect("a wind");
    close(from, 74.0, 1e-9);
    close(speed, 28.0, 1e-9);
}

#[test]
fn its_parts_are_ahead_and_to_the_right() {
    for (from, heading, ahead, right) in [
        (90.0, 90.0, -10.0, 0.0),
        (270.0, 90.0, 10.0, 0.0),
        (0.0, 90.0, 0.0, 10.0),
        (180.0, 90.0, 0.0, -10.0),
        (10.0, 340.0, -8.660_254, -5.0),
    ] {
        let [its_ahead, its_right] = wind_parts(Bearing(from), Knots(10.0), Bearing(heading));
        close(its_ahead.0, ahead, 1e-6);
        close(its_right.0, right, 1e-6);
    }
}

#[test]
fn without_a_number_there_is_none() {
    let moves = [90.0, 100.0, 95.0, 80.0];
    for place in 0..moves.len() {
        for wrong in [f64::NAN, f64::INFINITY] {
            let mut moves = moves;
            moves[place] = wrong;
            assert_eq!(of(moves), None, "{place} {wrong}");
        }
    }
    assert_eq!(of([90.0, -1.0, 95.0, 80.0]), None);
    assert_eq!(of([90.0, 100.0, 95.0, -1.0]), None);
}
