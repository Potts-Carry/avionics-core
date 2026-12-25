// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

const HERE: Place = [39.68, -75.61];
/// Between two pictures.
const FRAME: Duration = Duration::from_millis(50);

/// What a picture had.
#[derive(Clone, Copy, PartialEq)]
enum Had {
    Everything,
    /// The heights, with something else on its way.
    Heights,
    /// Not even them.
    Holes,
}
use Had::{Everything, Heights, Holes};

/// A map on which the ground was drawn from one place after the other.
struct Drawn {
    ground: Ground,
    now: Duration,
}

impl Drawn {
    fn new() -> Self {
        Self {
            ground: Ground::default(),
            now: Duration::from_secs(100),
        }
    }

    /// Draws `pictures` of them, `apart` one from the other.
    fn pictures(&mut self, pictures: u32, apart: Duration, place: Place, had: Had) {
        for _ in 0..pictures {
            self.now += apart;
            let awaits = had != Everything;
            let tiles = [tile_at(HERE); 6];
            self.ground = self
                .ground
                .seen((place, self.now), awaits, &tiles, |_| had != Holes);
        }
    }

    fn whole() -> Self {
        let mut drawn = Self::new();
        drawn.pictures(60, FRAME, HERE, Everything);
        assert!(drawn.ground.is_whole_from(HERE));
        drawn
    }
}

/// Neither many pictures in no time nor a few over a long one tell that nothing is missing.
#[test]
fn the_ground_is_whole_after_enough_pictures_over_enough_time() {
    let mut quick = Drawn::new();
    quick.pictures(100, Duration::from_millis(10), HERE, Everything);
    assert!(!quick.ground.is_whole_from(HERE));
    let mut few = Drawn::new();
    few.pictures(WHOLE_PICTURES - 1, Duration::from_secs(1), HERE, Everything);
    assert!(!few.ground.is_whole_from(HERE));
    few.pictures(1, Duration::from_secs(1), HERE, Everything);
    assert!(few.ground.is_whole_from(HERE));
}

#[test]
fn a_picture_that_awaits_something_starts_the_count_again() {
    let mut drawn = Drawn::new();
    for _ in 0..5 {
        drawn.pictures(30, FRAME, HERE, Everything);
        drawn.pictures(1, FRAME, HERE, Heights);
    }
    assert!(!drawn.ground.is_whole());
}

/// The engine may never stop waiting for something, but heights that were not there all the
/// time do not count.
#[test]
fn heights_alone_make_it_whole_after_a_longer_time() {
    let mut drawn = Drawn::new();
    drawn.pictures(390, FRAME, HERE, Heights);
    assert!(!drawn.ground.is_whole());
    drawn.pictures(12, FRAME, HERE, Heights);
    assert!(drawn.ground.is_whole());
    let mut holed = Drawn::new();
    for _ in 0..4 {
        holed.pictures(300, FRAME, HERE, Heights);
        holed.pictures(6, FRAME, HERE, Holes);
    }
    assert!(!holed.ground.is_whole());
}

/// In flight new tiles are always on their way.
#[test]
fn it_stays_whole_as_far_as_heights_are_there_and_is_lost_without_them() {
    let along = |nm: f64| moved(HERE, 70.0, nm * 1_852.0);
    let mut drawn = Drawn::whole();
    for step in 1..=400 {
        let place = along(f64::from(step) * 0.1);
        drawn.pictures(1, FRAME, place, Heights);
        assert!(drawn.ground.is_whole_from(place), "step {step}");
    }
    let place = along(40.0);
    drawn.pictures(30, FRAME, place, Holes);
    assert!(drawn.ground.is_whole_from(place));
    // They came in time.
    drawn.pictures(30, FRAME, place, Heights);
    drawn.pictures(30, FRAME, place, Holes);
    assert!(drawn.ground.is_whole_from(place));
    drawn.pictures(20, FRAME, place, Holes);
    assert!(!drawn.ground.is_whole());
}

/// Looking takes time, so each picture looks at a few tiles, but slow ones at all. One hole
/// anywhere counts, and all are looked at again after it.
#[test]
fn all_tiles_are_looked_at_by_turns() {
    let tiles = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5].map(|east| tile_at([HERE[0], HERE[1] + east]));
    let looks = std::cell::RefCell::new(Vec::new());
    let look = |ground: Ground, place, now, hole: Option<usize>| {
        looks.borrow_mut().clear();
        let ground = ground.seen((place, Duration::from_millis(now)), true, &tiles, |tile| {
            let index = tiles.iter().position(|one| *one == tile).unwrap();
            looks.borrow_mut().push(index);
            Some(index) != hole
        });
        (ground, looks.borrow().clone())
    };
    let (ground, looked) = look(Ground::default(), HERE, 0, None);
    assert_eq!(looked, [0, 1, 2, 3, 4, 5]);
    let mut ground = ground;
    let mut next = |now, hole| {
        let looked;
        (ground, looked) = look(ground, HERE, now, hole);
        (looked, ground.state != State::Unknown)
    };
    assert_eq!(next(20, None), (vec![0, 1], true));
    assert_eq!(next(40, None), (vec![2, 3], true));
    assert_eq!(next(60, Some(5)), (vec![4, 5], false));
    assert_eq!(next(80, None), (vec![0, 1], false));
    assert_eq!(next(100, None), (vec![2, 3], false));
    assert_eq!(next(120, None), (vec![4, 5], true));
    // After a jump, and where a second goes by between two pictures.
    for now in [140, 1_140] {
        let looked;
        (ground, looked) = look(ground, [HERE[0] + 1.0, HERE[1]], now, None);
        assert_eq!(looked, [0, 1, 2, 3, 4, 5]);
    }
}

#[test]
fn a_jump_takes_it_back_before_anything_is_drawn_there() {
    let there = [HERE[0] + 1.0, HERE[1]];
    let mut drawn = Drawn::whole();
    assert!(!drawn.ground.is_whole_from(there));
    drawn.pictures(1, FRAME, there, Everything);
    assert!(!drawn.ground.is_whole());
    // A jump during the count starts it again as well.
    drawn.pictures(30, FRAME, there, Everything);
    drawn.pictures(20, FRAME, HERE, Everything);
    assert!(!drawn.ground.is_whole());
    drawn.pictures(30, FRAME, HERE, Everything);
    assert!(drawn.ground.is_whole_from(HERE));
}

#[test]
fn places_are_as_far_apart_as_they_were_moved_on_either_side_of_the_date_line() {
    for from in [HERE, [51.0, 179.99], [-62.0, -179.99]] {
        for deg in [0.0, 90.0, 215.0] {
            let to = moved(from, deg, 5_000.0);
            let wrapped = [to[0], (to[1] + 180.0).rem_euclid(360.0) - 180.0];
            let found = apart_m(from, wrapped);
            assert!((found - 5_000.0).abs() < 1.0, "{from:?} {deg}: {found}");
        }
    }
}

/// The tile of a place holds it, and one of the whole world holds nothing that was looked up.
#[test]
fn heights_are_asked_for_by_the_tiles_of_the_places_and_the_world_has_none() {
    let view = ConformalView {
        lat_deg: HERE[0],
        lon_deg: HERE[1],
        height_msl_m: 900.0,
        heading_true_deg: 90.0,
        pitch_deg: 0.0,
        bank_deg: 0.0,
        pixels_per_degree: 14.6,
        boresight: [100.0, 100.0],
    };
    // The nose is in the middle, and either edge as far from it as the picture is wide there.
    let tiles = looked_at(&view, 200.0);
    let degrees = (100.0 / view.pixels_per_degree.to_degrees())
        .atan()
        .to_degrees();
    let edge = moved(HERE, 90.0 + degrees, LOOKS_M[3]);
    assert!(tiles.contains(&tile_at(edge)));
    // By the usual formula, with 2^15 tiles across the world.
    assert_eq!((tiles[0].x, tiles[0].y), (9_501, 12_443));
    let farthest = tiles.iter().map(|tile| tile.x - tiles[0].x).max().unwrap();
    // A tile is 941 m wide here, and the farthest look goes 11 km.
    assert_eq!(farthest, 12);
    assert!(tiles.iter().all(|tile| is_ground(*tile, 14)));
    let world = WorldTileCoords::default();
    assert!(!is_ground(world, 14));
    let of_zoom = |zoom: u8| WorldTileCoords {
        z: ZoomLevel::from(zoom),
        ..world
    };
    assert!(is_ground(of_zoom(9), 14) && !is_ground(of_zoom(8), 14));
    // Nothing finer is to be had there.
    assert!(is_ground(of_zoom(8), 8) && !is_ground(of_zoom(7), 8));
}
