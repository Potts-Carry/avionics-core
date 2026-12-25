// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use sim_glass::Theme;

use super::*;
use crate::seen::{areas, lines, seen};

/// Over most values: 02537-03a#s1-3-annunciations.
const RED: CrossedOut = CrossedOut {
    tint: Rgba8::rgb(64, 0, 0),
    cross: Rgba8::rgb(255, 0, 0),
    width: 2.0,
};
/// Over the vertical speed: 02537-03a#fig-2-62.
const AMBER: CrossedOut = CrossedOut {
    tint: Rgba8::rgb(64, 64, 0),
    cross: Rgba8::rgb(255, 255, 0),
    width: 2.0,
};

#[test]
fn half_of_a_colour_stays_under_the_tint() {
    assert_eq!(RED.over(Theme::BLACK), Rgba8::rgb(64, 0, 0));
    assert_eq!(RED.over(Theme::WHITE), Rgba8::rgb(191, 127, 127));
    assert_eq!(AMBER.over(Theme::WHITE), Rgba8::rgb(191, 191, 127));
    let bright = CrossedOut {
        tint: Theme::WHITE,
        ..RED
    };
    assert_eq!(bright.over(Theme::WHITE), Theme::WHITE);
}

#[test]
fn the_cross_goes_from_corner_to_corner_on_its_ground() {
    let field = Rect::new(10.0, 20.0, 130.0, 505.0);
    for look in [RED, AMBER] {
        let seen = seen(|canvas| {
            look.field(canvas, field);
            look.cross(canvas, field);
        });
        let corners = [[10.0, 20.0], [140.0, 20.0], [140.0, 525.0], [10.0, 525.0]];
        assert_eq!(areas(&seen, look.over(Theme::BLACK)), [corners]);
        assert_eq!(
            lines(&seen, look.cross, 2.0),
            [[corners[0], corners[2]], [corners[1], corners[3]]]
        );
    }
}
