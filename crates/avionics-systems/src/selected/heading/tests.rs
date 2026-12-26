// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

#[test]
fn it_turns_round_and_round_and_north_is_360() {
    let from = |degrees: f64, clicks| {
        let heading = SelectedHeading::next_to(Bearing(degrees)).unwrap();
        heading.turned(clicks).degrees()
    };
    assert_eq!(SelectedHeading::default().degrees(), 360);
    assert_eq!(from(359.0, 1), 360);
    assert_eq!(from(0.0, 1), 1);
    assert_eq!(from(1.0, -1), 360);
    assert_eq!(from(0.0, -1), 359);
    assert_eq!(from(100.0, 0), 100);
    assert_eq!(from(10.0, i8::MIN), 242);
    assert_eq!(from(300.0, i8::MAX), 67);
}

#[test]
fn it_is_the_whole_degree_next_to_a_heading() {
    let next_to = |heading| SelectedHeading::next_to(Bearing(heading)).map(|one| one.degrees());
    for (heading, wanted) in [
        (0.0, 360),
        (0.49, 360),
        (0.5, 1),
        (89.4, 89),
        (359.4, 359),
        (359.6, 360),
    ] {
        assert_eq!(next_to(heading), Some(wanted), "{heading}");
    }
    for none in [-1.0, 360.0, f64::NAN, f64::INFINITY] {
        assert_eq!(next_to(none), None, "{none}");
    }
}
