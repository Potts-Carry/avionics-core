// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A flight over 180 degrees of longitude.

use super::*;

/// One lake on either side of the line.
const LAKES: [[f64; 2]; 2] = [[39.70, 179.985], [39.66, -179.985]];

/// The map from the aircraft, `east` degrees past the line.
fn from(east: f64) -> MapProjection {
    let lon_deg = if east < 0.0 {
        180.0 + east
    } else {
        east - 180.0
    };
    MapProjection { lon_deg, ..looks() }
}

/// Which lakes are where `now` puts them, with land beside each.
fn lakes(picture: &OpenPicture, now: &MapProjection) -> [bool; 2] {
    let water = colour(palette::WATER);
    let is_water = |at: Point| {
        let start = (at.y as usize * SIZE[0] as usize + at.x as usize) * 4;
        let rgba = &picture.picture.rgba()[start..start + 3];
        let mut pairs = rgba.iter().zip(water);
        pairs.all(|(a, b)| (f64::from(*a) - b).abs() < 6.0)
    };
    LAKES.map(|[lat, lon]| {
        let there = now.project(lat, lon);
        assert!(RECT.inset(15.0).contains(there), "{there:?}");
        is_water(there) && !is_water(pt(there.x, there.y - 25.0))
    })
}

#[test]
fn the_ground_stays_on_both_sides_when_the_aircraft_crosses_the_date_line() {
    let world = World {
        name: "open11",
        zoom: looks().zoom,
        ponds: LAKES.to_vec(),
        ..World::default()
    };
    let supply = Supply::of(
        world.loader(),
        &["https://open11.test/"],
        world.sources(),
        None,
    );
    let [ground, _other] =
        OpenGround::drawn_by_blocking(move || Engine::new_blocking(supply.clone()));
    let gpu = gpu();
    let faces = Faces::load().expect("the faces read");
    let camera = OpenMapCamera::new(&gpu.device, faces, SIZE, ground);
    let mut camera = pollster::block_on(camera).expect("a camera");
    let mut take = |now: MapProjection| {
        let frame = frame_of(vec![above(RECT, now, nothing_but(true, false))]);
        let at = (&gpu.device, &gpu.queue);
        let picture = camera.picture_blocking(at, &frame, &[PLACE]);
        picture.expect("a picture")
    };
    let begun = Instant::now();
    let until_whole = |take: &mut dyn FnMut(MapProjection) -> OpenPicture, now| {
        loop {
            let picture = take(now);
            if picture.grounds[0].1 == GroundState::Whole {
                return picture;
            }
            assert!(begun.elapsed() < PATIENCE, "{:?}", picture.grounds);
            thread::sleep(Duration::from_millis(20));
        }
    };
    let [first, last] = [-0.03, 0.03].map(from);
    assert_eq!(lakes(&until_whole(&mut take, first), &first), [true; 2]);
    // Without a pause, so that ground of the one side lies under symbols of the other.
    for step in -29..=30 {
        let now = from(f64::from(step) / 1000.0);
        assert_eq!(lakes(&take(now), &now), [true; 2], "{now:?}");
    }
    assert_eq!(lakes(&until_whole(&mut take, last), &last), [true; 2]);
}
