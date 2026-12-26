// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The wind, from how an aircraft moves through the air and over the ground.

use libm::{atan2, cos, hypot, sin};

use crate::earth::wrap_360;
use crate::readings::{Bearing, Knots};

/// The two parts, ahead and to the right, of a speed in the direction `off_deg` from there.
fn parts(off_deg: f64, speed: f64) -> [f64; 2] {
    let off = off_deg.to_radians();
    [speed * cos(off), speed * sin(off)]
}

/// Where the wind comes from and how fast it is, when an aircraft with its nose to `heading`
/// moves at `airspeed` through the air, and at `ground_speed` on `track` over the ground. The
/// direction is against the north that both angles are against. What slips to a side is taken
/// for wind. None when a value is no number, or a speed is below zero.
#[must_use]
pub fn wind(
    heading: Bearing,
    airspeed: Knots,
    track: Bearing,
    ground_speed: Knots,
) -> Option<(Bearing, Knots)> {
    if airspeed.0 < 0.0 || ground_speed.0 < 0.0 {
        return None;
    }
    // Against the nose, so that a small wind is not the difference of two large northings.
    let [ahead, aside] = parts(track.0 - heading.0, ground_speed.0);
    let ahead = ahead - airspeed.0;
    let speed = hypot(ahead, aside);
    let from = wrap_360(heading.0 + atan2(-aside, -ahead).to_degrees());
    (speed.is_finite() && from.is_finite()).then_some((Bearing(from), Knots(speed)))
}

/// How fast a wind of `speed` that comes from `from` carries an aircraft with its nose to
/// `heading` ahead, and to its right. Both are below zero the other way.
#[must_use]
pub fn wind_parts(from: Bearing, speed: Knots, heading: Bearing) -> [Knots; 2] {
    parts(from.0 + 180.0 - heading.0, speed.0).map(Knots)
}
