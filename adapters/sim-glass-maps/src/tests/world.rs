// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A tile server in memory whose ground is told by a few numbers.

use std::sync::Arc;

use sim_maplibre::SceneryEndpoints;
use sim_maplibre::maplibre::io::{
    resource_loader::SharedLoader,
    source_client::{ByteRange, HttpClient, SourceFetchError},
};

use crate::{Charts, MapSources};

/// Units a vector tile is divided in.
const EXTENT: f64 = 4096.0;
/// Height of a hill's top, metres.
pub(super) const HILL_M: f64 = 2800.0;
/// Last zoom there are tiles for.
const DEEPEST: u8 = 14;
/// Side of a height tile, pixels.
const SIDE: u32 = 256;
/// Half the side of a pond, pixels.
const POND_PX: f64 = 7.0;
/// Radius of a hill, pixels.
const HILL_PX: f64 = 14.0;

/// A point, or a short line from west to east about it, with what the tiles say of
/// it.
#[derive(Clone, Debug)]
pub(super) struct Feature {
    /// The part of the tiles it is in.
    pub(super) part: &'static str,
    pub(super) at: [f64; 2],
    pub(super) is_line: bool,
    pub(super) says: Vec<(&'static str, Said)>,
}

/// A value the tiles hold.
#[derive(Clone, Copy, Debug)]
pub(super) enum Said {
    Word(&'static str),
    Number(u64),
}

/// What a square is that is a building and no pavement.
pub(super) const BUILDING: &str = "building";

/// The ground a test draws: flat at one height, with marks at known places.
#[derive(Clone, Debug, Default)]
pub(super) struct World {
    /// Names this world's tiles apart from another's.
    pub(super) name: &'static str,
    /// Height of the plain, metres.
    pub(super) plain_m: f64,
    /// Latitudes and longitudes of round hills with a flat top.
    pub(super) hills: Vec<[f64; 2]>,
    /// Latitudes and longitudes of square ponds.
    pub(super) ponds: Vec<[f64; 2]>,
    /// Latitudes and longitudes of squares of an airport's pavement, and what each is: a
    /// class of it, or [`BUILDING`].
    pub(super) pavement: Vec<([f64; 2], &'static str)>,
    /// Borders, roads, towns and whatever else is lettered.
    pub(super) features: Vec<Feature>,
    /// Zoom of the map the marks are a few pixels large on.
    pub(super) zoom: f64,
    /// The server knows of no vector tiles.
    pub(super) no_vectors: bool,
}

/// Fractions of the world east and south of its corner, by the Web Mercator formula.
pub(super) fn mercator([lat, lon]: [f64; 2]) -> [f64; 2] {
    let s = lat.to_radians().sin();
    let y = 0.5 - ((1.0 + s) / (1.0 - s)).ln() / (4.0 * std::f64::consts::PI);
    [(lon + 180.0) / 360.0, y]
}

/// The way from `from` to `to` round the world, whichever is shorter.
fn east(from: f64, to: f64) -> f64 {
    (to - from + 0.5).rem_euclid(1.0) - 0.5
}

impl World {
    pub(super) fn loader(&self) -> SharedLoader {
        SharedLoader::new(Server(Arc::new(self.clone())))
    }

    pub(super) fn sources(&self) -> MapSources {
        MapSources {
            endpoints: SceneryEndpoints {
                dem_tiles: format!("https://{}.test/heights/{{z}}/{{x}}/{{y}}.png", self.name),
                dem_maxzoom: DEEPEST,
                ortho_tiles: String::new(),
                ortho_maxzoom: 0,
                vector_tilejson: (!self.no_vectors)
                    .then(|| format!("https://{}.test/plan", self.name)),
                nasr_airspace: None,
            },
            glyphs: Some(format!(
                "https://{}.test/letters/{{fontstack}}/{{range}}.pbf",
                self.name
            )),
            charts: Charts::default(),
        }
    }

    fn tile_json(&self) -> Vec<u8> {
        format!(
            r#"{{"tilejson":"3.0.0","minzoom":0,"maxzoom":{DEEPEST},
                "tiles":["https://{}.test/plan/{{z}}/{{x}}/{{y}}.pbf"]}}"#,
            self.name
        )
        .into_bytes()
    }

    /// Where `place` falls in the tile, as fractions of its side.
    pub(super) fn within([z, x, y]: [u32; 3], place: [f64; 2]) -> [f64; 2] {
        let tiles = f64::from(z).exp2();
        let [px, py] = mercator(place);
        let middle = (f64::from(x) + 0.5) / tiles;
        [east(middle, px) * tiles + 0.5, py * tiles - f64::from(y)]
    }

    /// Size of what is `pixels` large on a map at `zoom`, as a fraction of the side of a tile at zoom `z`.
    pub(super) fn mark(pixels: f64, z: u32, zoom: f64) -> f64 {
        pixels / 512.0 * (f64::from(z) - zoom).exp2()
    }

    fn heights(&self, tile: [u32; 3]) -> Vec<u8> {
        let radius = Self::mark(HILL_PX, tile[0], self.zoom);
        let hills: Vec<_> = self.hills.iter().map(|p| Self::within(tile, *p)).collect();
        let picture = image::RgbImage::from_fn(SIDE, SIDE, |column, row| {
            let at = [column, row].map(|n| (f64::from(n) + 0.5) / f64::from(SIDE));
            // A flank two samples wide keeps the hill's middle where it is between them.
            let rise: f64 = hills
                .iter()
                .map(|hill| {
                    let away = (at[0] - hill[0]).hypot(at[1] - hill[1]);
                    ((radius - away) * f64::from(SIDE) / 2.0 + 0.5).clamp(0.0, 1.0)
                })
                .fold(0.0, f64::max);
            let packed =
                ((self.plain_m + rise * (HILL_M - self.plain_m) + 32_768.0) * 256.0) as u32;
            let [_, r, g, b] = packed.to_be_bytes();
            image::Rgb([r, g, b])
        });
        let mut png = std::io::Cursor::new(Vec::new());
        picture
            .write_to(&mut png, image::ImageFormat::Png)
            .expect("a PNG");
        png.into_inner()
    }

    fn plan(&self, tile: [u32; 3]) -> Vec<u8> {
        let half = Self::mark(POND_PX, tile[0], self.zoom);
        let square = |place: [f64; 2]| {
            let [x, y] = Self::within(tile, place);
            let near = |v: f64| v > -half && v < 1.0 + half;
            (near(x) && near(y)).then(|| {
                [x - half, y - half, x + half, y + half].map(|v| (v * EXTENT).round() as i32)
            })
        };
        let ponds = self.ponds.iter();
        let ponds = ponds.filter_map(|pond| Some((square(*pond)?, "lake")));
        let squares = |of: fn(&str) -> bool| {
            let wanted = self.pavement.iter().filter(move |(_, class)| of(class));
            wanted.filter_map(|(place, class)| Some((square(*place)?, *class)))
        };
        let pavement = squares(|class| class != BUILDING);
        let buildings = squares(|class| class == BUILDING);
        let mut out = Vec::new();
        bytes(&mut out, 3, &layer("water", ponds));
        bytes(&mut out, 3, &layer("aeroway", pavement));
        bytes(&mut out, 3, &layer(BUILDING, buildings));
        for part in ["boundary", "transportation_name", "place"] {
            let of_it = self.features.iter().filter(|feature| feature.part == part);
            let on_tile = of_it.filter_map(|feature| Some((feature, self.path(tile, feature)?)));
            bytes(&mut out, 3, &said(part, &on_tile.collect::<Vec<_>>()));
        }
        out
    }

    /// The path of `feature` on the tile, if it is on it.
    fn path(&self, tile: [u32; 3], feature: &Feature) -> Option<Vec<u64>> {
        // So short that a sign on it can only stand in its middle.
        const HALF_PX: f64 = 20.0;
        let [x, y] = Self::within(tile, feature.at);
        let half = if feature.is_line {
            Self::mark(HALF_PX, tile[0], self.zoom)
        } else {
            0.0
        };
        let on_tile = x > -half && x < 1.0 + half && (0.0..1.0).contains(&y);
        on_tile.then(|| {
            let [left, right, y] = [x - half, x + half, y].map(|v| (v * EXTENT).round() as i32);
            let mut path = vec![1 << 3 | 1, zigzag(left), zigzag(y)];
            if feature.is_line {
                path.extend([1 << 3 | 2, zigzag(right - left), 0]);
            }
            path
        })
    }

    fn answer(&self, url: &str) -> Option<Vec<u8>> {
        let path = url.strip_prefix(&format!("https://{}.test/", self.name))?;
        if path == "plan" {
            return (!self.no_vectors).then(|| self.tile_json());
        }
        if path.starts_with("letters/") {
            return Some(invisible_letters());
        }
        let mut parts = path.split(['/', '.']);
        let kind = parts.next()?;
        let mut number = || parts.next()?.parse().ok();
        let tile = [number()?, number()?, number()?];
        match kind {
            "heights" => Some(self.heights(tile)),
            "plan" => Some(self.plan(tile)),
            _ => None,
        }
    }
}

struct Server(Arc<World>);

impl Clone for Server {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

#[async_trait::async_trait]
impl HttpClient for Server {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SourceFetchError> {
        self.0
            .answer(url)
            .ok_or_else(|| SourceFetchError::not_found(url))
    }

    async fn fetch_range(&self, url: &str, _: ByteRange) -> Result<Vec<u8>, SourceFetchError> {
        Err(SourceFetchError::not_found(url))
    }
}

/// A font whose letters take room but leave no ink, so that what stands behind the words can
/// be seen.
fn invisible_letters() -> Vec<u8> {
    let mut stack = Vec::new();
    bytes(&mut stack, 1, b"none");
    bytes(&mut stack, 2, b"0-255");
    for letter in 32..127 {
        let mut glyph = Vec::new();
        number(&mut glyph, 1, letter);
        // One pixel with the margin of three that every letter has.
        bytes(&mut glyph, 2, &[0; 49]);
        for (field, value) in [(3, 1), (4, 1), (5, 0), (6, 0), (7, 12)] {
            number(&mut glyph, field, value);
        }
        bytes(&mut stack, 3, &glyph);
    }
    let mut font = Vec::new();
    bytes(&mut font, 1, &stack);
    font
}

fn varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn bytes(out: &mut Vec<u8>, field: u64, content: &[u8]) {
    varint(out, field << 3 | 2);
    varint(out, content.len() as u64);
    out.extend_from_slice(content);
}

fn number(out: &mut Vec<u8>, field: u64, value: u64) {
    varint(out, field << 3);
    varint(out, value);
}

fn zigzag(v: i32) -> u64 {
    u64::from(((v << 1) ^ (v >> 31)) as u32)
}

/// The layer `part` of a vector tile that holds `features`, each with its path.
fn said(part: &str, features: &[(&Feature, Vec<u64>)]) -> Vec<u8> {
    let packed = |values: &[u64]| {
        let mut out = Vec::new();
        for value in values {
            varint(&mut out, *value);
        }
        out
    };
    let mut layer = Vec::new();
    bytes(&mut layer, 1, part.as_bytes());
    let mut first = 0;
    for (feature, path) in features {
        // Every feature has keys and values of its own, one for the other.
        let last = first + feature.says.len() as u64;
        let tags: Vec<u64> = (first..last).flat_map(|n| [n, n]).collect();
        first = last;
        let mut drawn = Vec::new();
        bytes(&mut drawn, 2, &packed(&tags));
        number(&mut drawn, 3, if feature.is_line { 2 } else { 1 });
        bytes(&mut drawn, 4, &packed(path));
        bytes(&mut layer, 2, &drawn);
    }
    let says = || features.iter().flat_map(|(feature, _)| &feature.says);
    for (key, _) in says() {
        bytes(&mut layer, 3, key.as_bytes());
    }
    for (_, value) in says() {
        let mut held = Vec::new();
        match value {
            Said::Word(word) => bytes(&mut held, 1, word.as_bytes()),
            Said::Number(value) => number(&mut held, 5, *value),
        }
        bytes(&mut layer, 4, &held);
    }
    number(&mut layer, 5, EXTENT as u64);
    number(&mut layer, 15, 2);
    layer
}

/// A layer of a vector tile that holds the squares `[left, top, right, bottom]`, each with
/// its class.
fn layer<'a>(name: &str, squares: impl Iterator<Item = ([i32; 4], &'a str)>) -> Vec<u8> {
    let mut layer = Vec::new();
    let mut classes = Vec::new();
    bytes(&mut layer, 1, name.as_bytes());
    for (index, ([left, top, right, bottom], class)) in squares.enumerate() {
        let mut value = Vec::new();
        bytes(&mut value, 1, class.as_bytes());
        classes.push(value);
        let mut path = Vec::new();
        // Move to the top left, then three lines clockwise, then close.
        for command in [
            1 << 3 | 1,
            zigzag(left),
            zigzag(top),
            3 << 3 | 2,
            zigzag(right - left),
            0,
            0,
            zigzag(bottom - top),
            zigzag(left - right),
            0,
            1 << 3 | 7,
        ] {
            varint(&mut path, command);
        }
        // The first key with the value of the same number as the square.
        let mut tags = Vec::new();
        varint(&mut tags, 0);
        varint(&mut tags, index as u64);
        let mut feature = Vec::new();
        bytes(&mut feature, 2, &tags);
        number(&mut feature, 3, 3);
        bytes(&mut feature, 4, &path);
        bytes(&mut layer, 2, &feature);
    }
    bytes(&mut layer, 3, b"class");
    for value in &classes {
        bytes(&mut layer, 4, value);
    }
    number(&mut layer, 5, EXTENT as u64);
    number(&mut layer, 15, 2);
    layer
}
