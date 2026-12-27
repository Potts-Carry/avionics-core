// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Every place lies where the projection of now puts it.

use sim_glass::pt;

use super::*;

const RECT: Rect = Rect::new(152.0, 56.0, 871.0, 682.0);

fn map(lat_deg: f64, lon_deg: f64, zoom: f64, up_true_deg: f64) -> MapProjection {
    // The aircraft stands below the middle of what is drawn.
    let rect = Rect::new(152.0, 256.0, 871.0, 682.0);
    MapProjection {
        lat_deg,
        lon_deg,
        zoom,
        up_true_deg,
        rect,
    }
}

/// The farthest that a place of the ground lies from where `drawn` has it, pixels.
fn farthest(now: &MapProjection, drawn: &MapProjection) -> f32 {
    let ground = RECT.inset(-24.0);
    let laid = Laid::new((now, RECT), (drawn, ground));
    let Laid(rows) = laid.expect("every number is finite");
    let mut most = 0.0_f32;
    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.3, 0.6)] {
        let at = pt(RECT.x + x * RECT.w, RECT.y + y * RECT.h);
        let [lat, lon] = now.unproject(at);
        let wanted = drawn.project(lat, lon);
        let [u, v] = rows.map(|[across, down, one]| across * x + down * y + one);
        let got = pt(ground.x + u * ground.w, ground.y + v * ground.h);
        most = most.max((got.x - wanted.x).hypot(got.y - wanted.y));
    }
    most
}

#[test]
fn the_ground_of_a_moment_ago_lies_under_the_places_of_now() {
    let drawn = map(39.68, -75.61, 9.34, 37.0);
    for now in [
        drawn,
        map(39.682, -75.607, 9.34, 37.0),
        map(39.68, -75.61, 9.34, 40.5),
        map(39.68, -75.61, 10.34, 37.0),
        map(39.75, -75.5, 8.1, 301.0),
    ] {
        let off = farthest(&now, &drawn);
        assert!(off < 0.1, "{now:?}: {off} px");
    }
}

#[test]
fn a_projection_that_is_not_a_number_has_no_ground() {
    let drawn = map(39.68, -75.61, 9.34, 37.0);
    for no_number in [f64::NAN, f64::INFINITY] {
        for now in [
            map(no_number, -75.61, 9.34, 37.0),
            map(39.68, no_number, 9.34, 37.0),
            map(39.68, -75.61, no_number, 37.0),
            map(39.68, -75.61, 9.34, no_number),
        ] {
            let laid = Laid::new((&now, RECT), (&drawn, RECT));
            assert_eq!(laid, None, "{now:?}");
        }
    }
}

#[test]
fn it_goes_the_short_way_over_the_date_line() {
    let drawn = map(51.47, 179.999, 9.2, 349.0);
    let off = farthest(&map(51.47, -179.998, 9.2, 349.0), &drawn);
    assert!(off < 0.1, "{off} px");
}
