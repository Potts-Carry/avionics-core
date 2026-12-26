// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

/// Of the test values that were published with the model those for this date: kilometres above the
/// ellipsoid, latitude, longitude, and how far north lies to the east. Four are of places so near a
/// pole that there is to be none.
const PUBLISHED: [[f64; 4]; 10] = [
    [74.0, -57.0, 3.0, -22.51],
    [46.0, -24.0, -122.0, 14.01],
    [69.0, 23.0, 63.0, 1.17],
    [33.0, -3.0, -147.0, 9.71],
    [47.0, -72.0, -22.0, f64::NAN],
    [62.0, -14.0, 99.0, -1.43],
    [83.0, 86.0, -46.0, f64::NAN],
    [82.0, -64.0, 87.0, f64::NAN],
    [34.0, -19.0, 43.0, -14.98],
    [56.0, -81.0, 40.0, f64::NAN],
];

#[test]
fn it_is_what_was_published_with_the_model() {
    for [km, lat_deg, lon_deg, published] in PUBLISHED {
        let east = east_deg(LatLon::new(lat_deg, lon_deg), km * 1_000.0);
        match east {
            Some(east) => assert!((east - published).abs() <= 0.0051, "{lat_deg}: {east}"),
            None => assert!(published.is_nan(), "{lat_deg} {lon_deg}"),
        }
    }
}

#[test]
fn around_the_poles_there_is_none() {
    let is_there = |lat_deg, lon_deg| east_deg(LatLon::new(lat_deg, lon_deg), 0.0).is_some();
    // Beside the southern limit the field is strong enough here.
    assert_eq!([-60.0, -60.1].map(|lat| is_there(lat, 0.0)), [true, false]);
    // In the north the field along the ground is weak before the limit is reached.
    assert_eq!([80.0, 82.0].map(|lat| is_there(lat, 0.0)), [true, false]);
    assert!(!is_there(81.0, 139.0));
    assert!(!is_there(-59.9, 136.0));
}

#[test]
fn what_is_no_place_has_none() {
    for at in [
        LatLon::new(f64::NAN, 0.0),
        LatLon::new(0.0, f64::NAN),
        LatLon::new(91.0, 0.0),
    ] {
        assert_eq!(east_deg(at, 0.0), None, "{at:?}");
    }
    assert_eq!(east_deg(LatLon::new(0.0, 0.0), f64::NAN), None);
}
