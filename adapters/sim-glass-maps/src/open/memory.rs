// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Open tiles that a program has at hand, so that it needs no server.

use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use sim_maplibre::SceneryEndpoints;
use sim_maplibre::maplibre::io::source_client::{HttpClient, SourceFetchError};

use crate::{Charts, MapSources};

/// The beginning of the names that the engine knows these tiles by. No server can have it.
pub(super) const NAMES: [&str; 1] = ["https://tiles-in-memory.invalid/"];

/// A tile's zoom, and its columns and rows from the west and the north.
type Place = [u32; 3];
type Tiles = BTreeMap<Place, Arc<[u8]>>;

/// Open tiles in memory, for the tests of a deck and for a computer without a network.
///
/// It holds pictures of heights and vector tiles, and nothing else. There is no way to give it a
/// server, a loader or tiles of another kind. Whoever fills it answers for it that the data is
/// open.
///
/// The deepest tiles of each kind are drawn for all deeper zooms as well, so a single tile of the
/// whole world, `[0, 0, 0]`, will do. Where there is no tile, there is nothing to draw, and the map
/// is whole without it. No names are lettered.
#[derive(Debug, Clone, Default)]
pub struct TilesInMemory {
    heights: Tiles,
    plan: Tiles,
}

impl TilesInMemory {
    /// No tiles.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            heights: BTreeMap::new(),
            plan: BTreeMap::new(),
        }
    }

    /// The same with the heights of the tile `[zoom, column, row]`: a picture in PNG whose colours
    /// are heights in the Terrarium encoding.
    #[must_use]
    pub fn with_heights(mut self, place: [u32; 3], png: Vec<u8>) -> Self {
        self.heights.insert(place, png.into());
        self
    }

    /// The same with the water, roads, borders and airports of the tile `[zoom, column, row]`: a
    /// Mapbox vector tile in the OpenMapTiles schema.
    #[must_use]
    pub fn with_plan(mut self, place: [u32; 3], pbf: Vec<u8>) -> Self {
        self.plan.insert(place, pbf.into());
        self
    }

    /// The loader that has these tiles, and the names that it has them by.
    pub(super) fn loader(self) -> (Memory, MapSources) {
        static NUMBER: AtomicU64 = AtomicU64::new(0);
        // The engine keeps the description of a plan for the whole program, by its name.
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let [names] = NAMES;
        let names = format!("{names}{number}/");
        let deepest = |tiles: &Tiles| {
            let zoom = tiles.keys().map(|[zoom, ..]| *zoom).max();
            zoom.and_then(|zoom| u8::try_from(zoom).ok()).unwrap_or(0)
        };
        let sources = MapSources {
            endpoints: SceneryEndpoints {
                dem_tiles: format!("{names}heights/{{z}}/{{x}}/{{y}}"),
                dem_maxzoom: deepest(&self.heights),
                ortho_tiles: String::new(),
                ortho_maxzoom: 0,
                vector_tilejson: Some(format!("{names}plan")),
                nasr_airspace: None,
            },
            glyphs: None,
            charts: Charts::default(),
        };
        let deepest = deepest(&self.plan);
        let description = format!(
            r#"{{"tilejson":"3.0.0","minzoom":0,"maxzoom":{deepest},"tiles":["{names}plan/{{z}}/{{x}}/{{y}}"]}}"#
        );
        let memory = Memory {
            names,
            description: description.into_bytes().into(),
            tiles: Arc::new(self),
        };
        (memory, sources)
    }
}

/// Answers the engine out of memory.
#[derive(Debug, Clone)]
pub(super) struct Memory {
    names: String,
    description: Arc<[u8]>,
    tiles: Arc<TilesInMemory>,
}

impl Memory {
    fn answer(&self, url: &str) -> Option<&Arc<[u8]>> {
        let name = url.strip_prefix(&self.names)?;
        let Some((kind, place)) = name.split_once('/') else {
            return (name == "plan").then_some(&self.description);
        };
        let place: Option<Vec<u32>> = place.split('/').map(|part| part.parse().ok()).collect();
        let place = Place::try_from(place?).ok()?;
        match kind {
            "heights" => self.tiles.heights.get(&place),
            "plan" => self.tiles.plan.get(&place),
            _ => None,
        }
    }
}

#[async_trait::async_trait]
impl HttpClient for Memory {
    async fn fetch(&self, url: &str) -> Result<Vec<u8>, SourceFetchError> {
        let answer = self.answer(url).map(|bytes| bytes.to_vec());
        answer.ok_or_else(|| SourceFetchError::not_found(url))
    }
}
