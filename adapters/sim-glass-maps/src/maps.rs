// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The maps of a display unit.

use std::time::Duration;

use sim_glass::{Chart, ChartFromAbove, MapContent, MapView, UnitFrame};
use sim_glass_view::MapPicture;
#[cfg(not(target_arch = "wasm32"))]
use sim_glass_view::watched;
#[cfg(not(target_arch = "wasm32"))]
use sim_maplibre::HostGpu;
use sim_maplibre::SharedMapRuntime;
use web_time::Instant;

use crate::{
    GlassMapError, MapSources, Pacing, attribution,
    clock::Clock,
    surface::{Common, Map},
    vectors::Vectors,
};

/// How long after a map failed on a watched device it is tried again.
#[cfg(not(target_arch = "wasm32"))]
const RESTS_FOR: Duration = Duration::from_secs(1);

/// Draws the maps that display units ask for, each into a texture of its own.
///
/// ```no_run
/// use std::time::Duration;
///
/// use sim_glass::UnitFrame;
/// use sim_glass_maps::{GlassMapError, GlassMaps, MapSources};
/// use sim_maplibre::{CockpitDeviceTier, HostGpu, HybridTileLoader, SharedMapRuntime};
///
/// fn maps(gpu: HostGpu) -> Result<GlassMaps, Box<dyn std::error::Error>> {
///     let sources = MapSources::real_world();
///     let loader = HybridTileLoader::new(None, Some("tile-cache".into()))
///         .with_ocean_drape(sources.endpoints.vector_tilejson.clone());
///     let engine = SharedMapRuntime::new(
///         gpu,
///         CockpitDeviceTier::Desktop,
///         wgpu::TextureFormat::Rgba8Unorm,
///         Some(loader.into_shared_loader()),
///     )?;
///     Ok(GlassMaps::new(engine, sources)?)
/// }
///
/// fn each_frame(maps: &mut GlassMaps, clock: Duration, frame: &UnitFrame) {
///     if let Err(error) = maps.draw(clock, frame, 1.0) {
///         tracing_or_log(error);
///     }
///     let pictures = maps.pictures();
///     // unit_view.encode(&device, &queue, &mut encoder, frame, &pictures)
///     # let _shown = pictures.len();
/// }
/// # fn tracing_or_log(_error: GlassMapError) {}
/// ```
pub struct GlassMaps {
    runtime: SharedMapRuntime,
    sources: MapSources,
    pacing: Pacing,
    vectors: Vectors,
    maps: Vec<(String, Map)>,
    clock: Clock,
    /// The maps the frame last drawn asks for that could not be drawn when they were last
    /// tried, and when that was.
    failed: Vec<(String, Duration)>,
    /// When a page of the terminal charts last failed to be drawn.
    page_failed_at: Option<Duration>,
    /// The device whose errors end only the map that they are of.
    #[cfg(not(target_arch = "wasm32"))]
    watched: Option<(wgpu::Device, wgpu::Queue)>,
    /// The most maps there are at a time.
    most: usize,
}

impl GlassMaps {
    /// Maps drawn by `runtime`'s engine from `sources`, which the runtime's loader must be
    /// able to fetch. The runtime must draw into a plain `unorm` format.
    pub fn new(runtime: SharedMapRuntime, sources: MapSources) -> Result<Self, GlassMapError> {
        let format = runtime.color_format();
        if format.is_srgb() {
            return Err(GlassMapError::ColourFormat { format });
        }
        let vectors = Vectors::new(sources.endpoints.vector_tilejson.clone());
        Ok(Self {
            runtime,
            sources,
            pacing: Pacing::default(),
            vectors,
            maps: Vec::new(),
            clock: Clock::default(),
            failed: Vec::new(),
            page_failed_at: None,
            #[cfg(not(target_arch = "wasm32"))]
            watched: None,
            most: usize::MAX,
        })
    }

    /// The same maps, drawn as often as `pacing` says.
    #[must_use]
    pub const fn with_pacing(mut self, pacing: Pacing) -> Self {
        self.pacing = pacing;
        self
    }

    /// Draws the maps `frame` asks for, at `scale` physical pixels for each pixel of the
    /// frame, and submits them to the GPU. `now` is any clock: while it stands, and when it is
    /// set back, the maps go on from the time they had.
    ///
    /// It never waits for a tile: a map shows what has arrived. When the time allowed in
    /// [`Pacing::budget`] runs out, the maps left over keep their last picture and go first the
    /// next time. A map that fails has no picture, because its last one would pass for the
    /// present: [`Self::failed`] names it, the others are drawn, and the first failure is
    /// returned.
    pub fn draw(
        &mut self,
        now: Duration,
        frame: &UnitFrame,
        scale: f64,
    ) -> Result<(), GlassMapError> {
        self.clock.begin_frame(now);
        let now = self.clock.now();
        self.vectors.poll(&self.runtime, now);
        let keep = self.pacing.keep;
        self.maps
            .retain(|(_, map)| now.saturating_sub(map.asked_at()) <= keep);
        self.failed
            .retain(|(id, _)| frame.maps().any(|view| view.id == *id));
        let started = Instant::now();
        let mut failure = None;
        for (turn, view) in self.stalest_first(frame).into_iter().enumerate() {
            if turn > 0 && started.elapsed() >= self.pacing.budget {
                break;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if self.rests(&view.id, now) {
                continue;
            }
            #[cfg(not(target_arch = "wasm32"))]
            let drawn = self.draw_watched(view, scale);
            #[cfg(target_arch = "wasm32")]
            let drawn = self.draw_one(view, scale);
            self.failed.retain(|(id, _)| *id != view.id);
            if let Err(error) = drawn {
                if shows_page(view) {
                    self.page_failed_at = Some(now);
                }
                self.failed.push((view.id.clone(), now));
                failure.get_or_insert(error);
            }
        }
        failure.map_or(Ok(()), Err)
    }

    /// The names of the maps the frame last drawn asks for that cannot be drawn. They have no
    /// picture until they can.
    pub fn failed(&self) -> impl Iterator<Item = &str> {
        self.failed.iter().map(|(id, _)| id.as_str())
    }

    /// Whether a page of the terminal charts can be drawn. It cannot without the archive they
    /// are in. After one has failed they are tried again when a map would be given up, as
    /// [`Pacing::keep`] says.
    #[must_use]
    pub fn draws_terminal_charts(&self) -> bool {
        let failed_lately = self
            .page_failed_at
            .is_some_and(|at| self.clock.now().saturating_sub(at) <= self.pacing.keep);
        self.sources.charts.get(Chart::Terminal).is_some() && !failed_lately
    }

    /// The pictures of every map drawn so far, for [`sim_glass_view::UnitView::encode`].
    #[must_use]
    pub fn pictures(&self) -> Vec<MapPicture<'_>> {
        self.maps
            .iter()
            .filter(|(_, map)| map.drawn_at().is_some())
            .filter_map(|(id, map)| {
                let view = map.surface().color_view()?;
                Some(MapPicture { id, view })
            })
            .collect()
    }

    /// Whether every map shows all it is going to for the frame last drawn. While it does
    /// not, tiles are on their way and drawing the same frame again improves it.
    #[must_use]
    pub fn settled(&self) -> bool {
        !self.vectors.awaited() && self.shown().all(Map::settled)
    }

    /// Whether the ground ahead that the frame last drawn asks for is whole in its picture, as
    /// seen from latitude `lat_deg` and longitude `lon_deg`. A picture lacks some of it at
    /// first, after a jump to another place and where the heights cannot be had, and does not
    /// show that it does: a host must cover it until this is so.
    #[must_use]
    pub fn shows_ground_from(&self, lat_deg: f64, lon_deg: f64) -> bool {
        let mut whole = self
            .shown()
            .filter_map(Map::ground)
            .map(|ground| ground.is_whole_from([lat_deg, lon_deg]))
            .peekable();
        whole.peek().is_some() && whole.all(|whole| whole)
    }

    /// The maps the frame last drawn asks for.
    pub(crate) fn shown(&self) -> impl Iterator<Item = &Map> {
        let maps = self.maps.iter().map(|(_, map)| map);
        maps.filter(|map| map.asked_in() == self.clock.frame())
    }

    /// The credits to show wherever the maps are shown. That of the published charts is
    /// among them while the frame last drawn shows one, so ask again after each frame.
    #[must_use]
    pub fn attribution(&self) -> Vec<&'static str> {
        let chart_shown = self
            .shown()
            .filter_map(Map::chart)
            .any(|chart| self.sources.charts.get(chart).is_some());
        attribution::credits(&self.sources, chart_shown)
    }

    /// Whether a map waits for tiles, and drawing brings none of them nearer until one comes.
    #[cfg(test)]
    pub(crate) fn awaits_an_answer(&self) -> bool {
        self.shown().any(Map::awaits_an_answer)
    }

    /// Notes the maps `frame` asks for and returns their views, those that were longest not
    /// tried first. One that fails waits for its turn like the others, or it would keep them
    /// from being drawn whenever time is short.
    fn stalest_first<'a>(&mut self, frame: &'a UnitFrame) -> Vec<&'a MapView> {
        let mut views: Vec<_> = frame
            .maps()
            .map(|view| {
                let failed = self.failed.iter().find(|(id, _)| *id == view.id);
                let failed_at = failed.map(|(_, at)| *at);
                let held = self.maps.iter().position(|(id, _)| *id == view.id);
                let drawn_at = held.and_then(|index| {
                    let (_, map) = self.maps.get_mut(index)?;
                    if map.asked(view, &self.clock) {
                        return map.drawn_at();
                    }
                    // The name now stands for a map of another kind.
                    self.maps.remove(index);
                    None
                });
                (drawn_at.or(failed_at), view)
            })
            .collect();
        views.sort_by_key(|(tried_at, _)| *tried_at);
        views.into_iter().map(|(_, view)| view).collect()
    }

    fn draw_one(&mut self, view: &MapView, scale: f64) -> Result<(), GlassMapError> {
        let common = Common {
            runtime: &self.runtime,
            sources: &self.sources,
            pacing: &self.pacing,
            scale,
            vectors: self.vectors.ready(),
            clock: &self.clock,
        };
        if let Some((_, map)) = self.maps.iter_mut().find(|(id, _)| *id == view.id) {
            return map.draw(view, common);
        }
        if self.maps.len() >= self.most {
            // The one that was longest not asked for gives way, if this frame does not ask for it.
            let frame = self.clock.frame();
            let left = self.maps.iter().enumerate();
            let left = left.filter(|(_, (_, map))| map.asked_in() != frame);
            let Some((index, _)) = left.min_by_key(|(_, (_, map))| map.asked_in()) else {
                return Err(GlassMapError::TooMany {
                    id: view.id.clone(),
                    most: self.most,
                });
            };
            self.maps.remove(index);
        }
        let mut map = Map::new(view, common)?;
        map.draw(view, common)?;
        self.maps.push((view.id.clone(), map));
        Ok(())
    }
}

/// What the maps of open data ask.
#[cfg(not(target_arch = "wasm32"))]
impl GlassMaps {
    /// The same maps. An error that `gpu` reports while one of them is drawn ends that map alone,
    /// and it is tried again after a while; elsewhere such errors go to the host's handler.
    #[must_use]
    pub(crate) fn watching(mut self, gpu: &HostGpu) -> Self {
        self.watched = Some((gpu.device.clone(), gpu.queue.clone()));
        self
    }

    /// The same maps, of which there are never more than `most`.
    #[must_use]
    pub(crate) const fn at_most(mut self, most: usize) -> Self {
        self.most = most;
        self
    }

    /// How long a map that no frame asks for is kept.
    pub(crate) const fn keeps_for(&self) -> Duration {
        self.pacing.keep
    }

    /// Gives up every map.
    pub(crate) fn give_up(&mut self) {
        self.maps.clear();
        self.failed.clear();
    }

    /// Whether the map named `id` failed so lately that it is not tried yet. If the device has no
    /// memory left, making the map anew in every frame would only make it worse.
    fn rests(&self, id: &str, now: Duration) -> bool {
        let failed = self.failed.iter().find(|(known, _)| known == id);
        self.watched.is_some() && failed.is_some_and(|(_, at)| now.saturating_sub(*at) < RESTS_FOR)
    }

    fn draw_watched(&mut self, view: &MapView, scale: f64) -> Result<(), GlassMapError> {
        let Some((device, queue)) = self.watched.clone() else {
            return self.draw_one(view, scale);
        };
        let drawn = watched((&device, &queue), || Ok(self.draw_one(view, scale)));
        drawn.unwrap_or_else(|source| {
            // What it got from a device in trouble may be good for nothing.
            self.maps.retain(|(id, _)| *id != view.id);
            Err(GlassMapError::Device {
                id: view.id.clone(),
                source,
            })
        })
    }

    /// Whether the maps have all the tiles that they do not wait out a pause for, and have had
    /// them long enough that nothing coarse is left of the time before.
    pub(crate) fn is_fine(&self) -> bool {
        self.shown().all(Map::settled)
    }

    /// Whether tiles of a map are on their way.
    #[cfg(test)]
    pub(crate) fn awaits_tiles(&self) -> bool {
        self.shown().any(|map| map.surface().awaits_tiles())
    }

    /// Whether the description of the vector tiles may yet come.
    pub(crate) const fn awaits_vectors(&self) -> bool {
        self.vectors.awaited()
    }

    /// How long until the engine asks again for something that it was refused, if it was. It asks
    /// only when it draws.
    pub(crate) fn asks_again_in(&self) -> Option<Duration> {
        let now = self.clock.now();
        let tiles = self
            .shown()
            .filter_map(|map| map.surface().next_retry_delay(now));
        tiles.chain(self.vectors.asks_in(now)).min()
    }

    /// When the engine last drew the map named `id`.
    pub(crate) fn engine_drew_at(&self, id: &str) -> Option<Duration> {
        let (_, map) = self.maps.iter().find(|(name, _)| name == id)?;
        map.drawn_at().and(map.engine_drew_at())
    }

    /// The last picture of the map named `id`, as tightly packed RGBA rows, top first. Besides
    /// the tests, only the maps of open data may ask for it.
    pub(crate) fn read_rgba_blocking(&self, id: &str) -> Option<Result<Vec<u8>, GlassMapError>> {
        let (_, map) = self.maps.iter().find(|(name, _)| name == id)?;
        Some(
            map.surface()
                .read_rgba()
                .map_err(|source| GlassMapError::Engine {
                    id: id.to_owned(),
                    source,
                }),
        )
    }
}

/// Whether `view` is a page of the terminal charts.
const fn shows_page(view: &MapView) -> bool {
    matches!(
        view.content,
        MapContent::Chart(ChartFromAbove {
            chart: Chart::Terminal,
            ..
        })
    )
}
