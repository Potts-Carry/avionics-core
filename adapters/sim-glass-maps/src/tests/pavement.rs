// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use sim_glass::MapDetail;

use super::{
    Picture,
    from_above::{RECT, colour, come_closer, farthest, marks, nothing_but, projection},
    gpu, maps,
    world::{BUILDING, World},
};
use crate::palette;

/// What the squares of the test's airport are, one for every mark on the map.
const CLASSES: [&str; 6] = ["runway", "taxiway", "apron", "runway", "taxiway", "apron"];

/// How much brighter than the bare ground each square is, and how far the runways lie from
/// where the projection puts them, on a map at `zoom`.
fn drawn(name: &'static str, zoom: f64, airport_surface: bool) -> ([f64; 6], f64) {
    squares(name, zoom, airport_surface, CLASSES)
}

/// The same for squares of these classes.
fn squares(
    name: &'static str,
    zoom: f64,
    airport_surface: bool,
    classes: [&'static str; 6],
) -> ([f64; 6], f64) {
    let gpu = gpu();
    let map = projection([39.68, -75.61, zoom, 37.0]);
    let places = marks(&map);
    let world = World {
        name,
        zoom,
        pavement: places.iter().copied().zip(classes).collect(),
        ..World::default()
    };
    let mut maps = maps(&gpu, world.loader(), world.sources());
    let detail = MapDetail {
        airport_surface,
        ..nothing_but(false, false)
    };
    come_closer(&gpu, &mut maps, map, detail);
    let picture = Picture::of(&maps, "above", RECT);
    let bare = colour(palette::from_above(&detail).ground)[1];
    let brighter = |[lat, lon]: [f64; 2]| {
        let at = map.project(lat, lon);
        picture.at((at.x - RECT.x) as usize, (at.y - RECT.y) as usize)[1] - bare
    };
    let runways: Vec<_> = places.iter().copied().step_by(3).collect();
    let off = farthest(&picture, &map, &runways, |[_, green, _]| {
        ((green - bare) / 150.0).clamp(0.0, 1.0)
    });
    ([0, 1, 2, 3, 4, 5].map(|index| brighter(places[index])), off)
}

/// Close to an airport its runways, taxiways and aprons are drawn where they are, and each
/// stands out from the next.
#[test]
fn a_close_map_shows_the_pavement_of_an_airport() {
    let (squares, off) = drawn("p0", 14.0, true);
    for square in squares.chunks(3) {
        let [runway, taxiway, apron] = [square[0], square[1], square[2]];
        assert!(apron > 30.0, "{squares:?}");
        assert!(taxiway > apron + 15.0, "{squares:?}");
        assert!(runway > taxiway + 50.0, "{squares:?}");
    }
    assert!(off <= 1.5, "{off:.2} px");
}

/// Closer still the buildings stand beside the pavement, apart from it and from the ground.
#[test]
fn the_buildings_of_an_airport_are_drawn_from_near() {
    let classes = [BUILDING, "apron", BUILDING, BUILDING, "apron", BUILDING];
    let ([first, apron, second, ..], _) = squares("p3", 14.0, true, classes);
    assert!((first - second).abs() < 3.0, "{first} {second}");
    assert!(first.abs() > 10.0, "{first} is as bright as the ground");
    assert!((first - apron).abs() > 10.0, "{first} {apron}");
    for (name, zoom, wanted) in [("p4", 12.5, true), ("p5", 14.0, false)] {
        let ([building, ..], _) = squares(name, zoom, wanted, classes);
        assert!(building.abs() < 3.0, "{name}: {building}");
    }
}

/// The pavement is left out from far off, and when the crew has switched it off.
#[test]
fn the_pavement_is_drawn_only_near_and_only_when_wanted() {
    for (name, zoom, wanted) in [("p1", 9.0, true), ("p2", 14.0, false)] {
        let (squares, _) = drawn(name, zoom, wanted);
        assert!(squares.iter().all(|more| more.abs() < 3.0), "{squares:?}");
    }
}
