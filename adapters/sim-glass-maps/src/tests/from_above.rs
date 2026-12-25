// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use sim_glass::{MapDetail, MapProjection, Point, Rect, pt};
use sim_render::HeadlessGpu;

use super::{
    Picture, above, frame_of, gpu, maps, settle,
    world::{Feature, HILL_M, Said, World},
};
use crate::{GlassMaps, palette};

pub(super) const RECT: Rect = Rect::new(520.0, 56.0, 560.0, 650.0);

/// Places of the marks in the map's own pixels: near every corner, and off the middle.
const PLACES: [[f32; 2]; 6] = [
    [48.0, 50.0],
    [510.0, 41.0],
    [60.0, 601.0],
    [505.0, 590.0],
    [301.0, 340.0],
    [180.0, 210.0],
];

/// Latitude, longitude, zoom and the bearing up.
const LOOKS: [[f64; 4]; 9] = [
    [39.68, -75.61, 11.08, 0.0],
    [39.68, -75.61, 9.34, 37.0],
    [39.68, -75.61, 7.34, 301.5],
    [0.0, 6.5, 5.4, 122.0],
    [68.4, 17.4, 8.7, 214.0],
    [-54.8, -68.3, 12.9, 77.7],
    [51.47, 179.95, 15.6, 349.0],
    [51.47, 17.95, 15.6, 349.0],
    [-16.8, 179.95, 9.2, 20.0],
];

pub(super) fn projection([lat_deg, lon_deg, zoom, up_true_deg]: [f64; 4]) -> MapProjection {
    MapProjection {
        lat_deg,
        lon_deg,
        zoom,
        up_true_deg,
        rect: RECT,
    }
}

pub(super) fn marks(map: &MapProjection) -> Vec<[f64; 2]> {
    PLACES
        .iter()
        .map(|[x, y]| map.unproject(pt(RECT.x + x, RECT.y + y)))
        .collect()
}

/// The farthest any mark is drawn from where the projection puts it, pixels.
pub(super) fn farthest(
    picture: &Picture,
    map: &MapProjection,
    marks: &[[f64; 2]],
    weight: impl Fn([f64; 3]) -> f64 + Copy,
) -> f64 {
    marks
        .iter()
        .map(|[lat, lon]| {
            let Point { x, y } = map.project(*lat, *lon);
            let about = [f64::from(x - RECT.x), f64::from(y - RECT.y)];
            let [cx, cy] = picture
                .centre_of(about, 38.0, weight)
                .unwrap_or([f64::INFINITY; 2]);
            (cx - about[0]).hypot(cy - about[1])
        })
        .fold(0.0, f64::max)
}

/// Draws the ground from farther off and then as `map` shows it, as a pilot zooms in.
pub(super) fn come_closer(
    gpu: &HeadlessGpu,
    maps: &mut GlassMaps,
    map: MapProjection,
    detail: MapDetail,
) {
    let from_afar = MapProjection {
        zoom: map.zoom - 4.0,
        ..map
    };
    for map in [from_afar, map] {
        settle(gpu, maps, &frame_of(vec![above(RECT, map, detail)]));
    }
}

pub(super) fn nothing_but(water: bool, topography: bool) -> MapDetail {
    MapDetail {
        topography,
        white: false,
        water,
        small_water: false,
        roads: false,
        places: false,
        borders: false,
        airport_surface: false,
        night: false,
        taxiway_names: false,
    }
}

/// Lakes, roads and runways are drawn where the panel's symbols for them go.
#[test]
fn vector_marks_lie_where_the_projection_puts_them() {
    let gpu = gpu();
    for (index, look) in LOOKS.into_iter().enumerate() {
        let map = projection(look);
        let marks = marks(&map);
        let world = World {
            name: ["v0", "v1", "v2", "v3", "v4", "v5", "v6", "v7", "v8"][index],
            zoom: map.zoom,
            ponds: marks.clone(),
            ..World::default()
        };
        let mut maps = maps(&gpu, world.loader(), world.sources());
        let detail = nothing_but(true, false);
        come_closer(&gpu, &mut maps, map, detail);
        let picture = Picture::of(&maps, "above", RECT);
        let ground = colour(palette::from_above(&detail).ground)[2];
        let blue = colour(palette::WATER)[2] - ground;
        let error = farthest(&picture, &map, &marks, |[_, _, b]| {
            ((b - ground) / blue).clamp(0.0, 1.0)
        });
        tracing::info!("{look:?}: {error:.2} px");
        assert!(error <= 1.5, "{look:?}: {error:.2} px");
    }
}

/// Into how many pieces the borders of a state and of a nation are drawn, on a map with
/// topography or without, and the colour of the ground beside them.
fn borders(name: &'static str, topography: bool) -> ([usize; 2], [f64; 3]) {
    let gpu = gpu();
    let map = projection(LOOKS[2].map(|part| if part == 301.5 { 0.0 } else { part }));
    let [first, second, ..] = marks(&map)[..] else {
        return ([0; 2], [0.0; 3]);
    };
    let border = |at, level| Feature {
        part: "boundary",
        at,
        is_line: true,
        says: vec![("admin_level", Said::Number(level))],
    };
    let world = World {
        name,
        zoom: map.zoom,
        plain_m: 100.0,
        features: vec![border(first, 4), border(second, 2)],
        ..World::default()
    };
    let mut maps = maps(&gpu, world.loader(), world.sources());
    let detail = MapDetail {
        borders: true,
        ..nothing_but(false, topography)
    };
    come_closer(&gpu, &mut maps, map, detail);
    let picture = Picture::of(&maps, "above", RECT);
    let beside = picture.at(200, 100);
    let pieces = [first, second].map(|[lat, lon]| {
        let at = map.project(lat, lon);
        let [x, y] = [at.x - RECT.x, at.y - RECT.y].map(|v| v.round() as usize);
        // A thin line may lie across two rows of pixels.
        let drawn = |x: usize| {
            let rows = (y - 2..=y + 2).map(|y| (picture.at(x, y)[1] - beside[1]).abs());
            rows.sum::<f64>() > 40.0
        };
        let starts = (x - 17..=x + 17).filter(|x| drawn(*x) && !drawn(x - 1));
        starts.count() + usize::from(drawn(x - 18))
    });
    (pieces, beside)
}

/// Without topography the ground is black, and a state's border is told from a nation's by
/// its dashes. Over coloured land both are whole.
#[test]
fn on_black_ground_the_borders_of_states_are_dashed() {
    let ([state, nation], ground) = borders("bare", false);
    assert_eq!(ground, [0.0; 3]);
    assert!(state >= 3, "{state} pieces");
    assert_eq!(nation, 1);
    let (whole, land) = borders("coloured", true);
    assert_eq!(whole, [1, 1]);
    assert!(land[1] > 80.0, "{land:?}");
}

/// On a white ground the lakes are pale, and the black letters over both can be read.
#[test]
fn a_white_ground_has_pale_water_on_it() {
    let gpu = gpu();
    let map = projection(LOOKS[0]);
    let marks = marks(&map);
    let world = World {
        name: "white",
        zoom: map.zoom,
        ponds: marks.clone(),
        ..World::default()
    };
    let mut maps = maps(&gpu, world.loader(), world.sources());
    let detail = MapDetail {
        white: true,
        ..nothing_but(true, false)
    };
    come_closer(&gpu, &mut maps, map, detail);
    let picture = Picture::of(&maps, "above", RECT);
    let paint = palette::from_above(&detail);
    let [ground, water] = [paint.ground, paint.water].map(colour);
    let pale = |rgb: [f64; 3]| ((ground[0] - rgb[0]) / (ground[0] - water[0])).clamp(0.0, 1.0);
    let error = farthest(&picture, &map, &marks, pale);
    assert!(error <= 1.5, "{error:.2} px");
    for rgb in [ground, water] {
        assert!(rgb.iter().all(|part| *part > 180.0), "{rgb:?}");
    }
}

/// A hill is drawn at its own place however high it is: the map is flat.
#[test]
fn hills_lie_where_the_projection_puts_them() {
    let gpu = gpu();
    let (_, top) = palette::FROM_ABOVE
        .into_iter()
        .find(|(height, _)| *height == HILL_M)
        .expect("a colour of its own for the hills");
    let top = colour(top);
    for (index, mut look) in LOOKS.into_iter().enumerate() {
        // Closer in, one height sample covers more pixels than the error allowed.
        look[2] = look[2].min(14.0);
        let map = projection(look);
        let marks = marks(&map);
        let world = World {
            name: ["h0", "h1", "h2", "h3", "h4", "h5", "h6", "h7", "h8"][index],
            zoom: map.zoom,
            plain_m: 40.0,
            hills: marks.clone(),
            no_vectors: true,
            ..World::default()
        };
        let mut maps = maps(&gpu, world.loader(), world.sources());
        come_closer(&gpu, &mut maps, map, nothing_but(false, true));
        let picture = Picture::of(&maps, "above", RECT);
        // The top is flat, so no shading changes the colour of its height.
        let error = farthest(&picture, &map, &marks, |rgb| {
            let off: f64 = rgb.iter().zip(top).map(|(c, t)| (c - t).abs()).sum();
            (1.0 - off / 24.0).max(0.0)
        });
        tracing::info!("{look:?}: {error:.2} px");
        assert!(error <= 1.5, "{look:?}: {error:.2} px");
    }
}

pub(super) fn colour(hex: &str) -> [f64; 3] {
    let value = u32::from_str_radix(&hex[1..], 16).expect("a colour");
    let [_, r, g, b] = value.to_be_bytes();
    [r, g, b].map(f64::from)
}
