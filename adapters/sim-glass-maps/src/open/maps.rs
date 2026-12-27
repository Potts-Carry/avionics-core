// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Maps of open data on the display's own graphics device.

use std::time::{Duration, Instant};

use sim_glass::{MapContent, MapView, UnitFrame};
use sim_glass_view::MapPicture;
use sim_maplibre::{CockpitDeviceTier, HostGpu, SharedMapRuntime};

use super::{
    OpenMapError, OpenTiles,
    engine::{frame_of, lost, progress},
    painter::Progress,
    tiles::Supply,
};
use crate::{GlassMapError, GlassMaps, Pacing};

/// The most maps that there are at a time for a window, and as many for pictures. The memory that
/// one takes is limited by the engine, so this limits all of it.
pub(crate) const MOST: usize = 4;

/// What maps are drawn for. Each has its own finished maps, so that they can differ in size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawnFor {
    /// A window, whose user makes it as large as it pleases.
    Window,
    /// The pictures of an [`crate::OpenMapCamera`], which keep their size.
    Picture,
}

/// The maps of one display, all of open data, drawn on the display's own device.
///
/// It is for the ground ahead, which has to be of the very frame that lies over it: the ground
/// moves with each degree of pitch and bank. Maps from above are drawn too. A published chart is
/// not: it may not be copied from the device, and a window that shows one has [`GlassMaps`].
///
/// It makes its engine itself, takes tiles from [`OpenTiles`] alone and gives nobody the engine.
/// So whatever is in these maps may be in a picture, and [`crate::OpenMapCamera::begin`] takes no
/// others.
///
/// The device is shared: while the engine brings tiles to it, the display waits, and a device
/// that is lost is lost for both.
pub struct OpenMaps {
    gpu: HostGpu,
    supply: Supply,
    window: Drawn,
    picture: Drawn,
}

/// The maps drawn for one purpose, and what for.
struct Drawn {
    maps: GlassMaps,
    asked: Vec<MapView>,
    scale: f64,
    drawn_at: Option<Instant>,
}

impl Drawn {
    /// Gives up the maps if nobody has had them drawn for long: a window may be closed.
    fn give_up_if_left(&mut self) {
        if self
            .drawn_at
            .is_some_and(|at| at.elapsed() > self.maps.keeps_for())
        {
            self.maps.give_up();
            self.asked.clear();
            self.drawn_at = None;
        }
    }
}

impl OpenMaps {
    /// Maps from `tiles` on the device of `gpu`.
    ///
    /// It looks through the folder of the tiles, so it is for the time before a flight.
    pub fn new_blocking(gpu: HostGpu, tiles: OpenTiles) -> Result<Self, OpenMapError> {
        Self::over_blocking(gpu, tiles.supply())
    }

    pub(crate) fn over_blocking(gpu: HostGpu, mut supply: Supply) -> Result<Self, OpenMapError> {
        supply.tidy_blocking();
        let engine = |words: super::painter::Lost| OpenMapError::Engine(words.0);
        let runtime = SharedMapRuntime::new(
            gpu.clone(),
            CockpitDeviceTier::Desktop,
            wgpu::TextureFormat::Rgba8Unorm,
            Some(supply.loader.clone()),
        );
        // From here on it takes no configuration of imagery that may only be looked at.
        let runtime = runtime.map_err(|error| engine(lost(&error)))?;
        let runtime = runtime.for_open_tiles();
        // A map left for the next frame would lie wrong under the symbols of this one.
        let pacing = Pacing {
            budget: Duration::MAX,
            ..Pacing::default()
        };
        let drawn = || -> Result<Drawn, OpenMapError> {
            let maps = GlassMaps::new(runtime.clone(), supply.sources.clone());
            let maps = maps.map_err(|error| engine(lost(&error)))?;
            Ok(Drawn {
                maps: maps.with_pacing(pacing).watching(&gpu).at_most(MOST),
                asked: Vec::new(),
                scale: 0.0,
                drawn_at: None,
            })
        };
        Ok(Self {
            window: drawn()?,
            picture: drawn()?,
            gpu,
            supply,
        })
    }

    const fn of(&self, which: DrawnFor) -> &Drawn {
        match which {
            DrawnFor::Window => &self.window,
            DrawnFor::Picture => &self.picture,
        }
    }

    /// Draws every map of `frame` that is not a published chart, at `scale` pixels for each of the
    /// frame. For pictures that is [`crate::OpenMapCamera::scale`]. If the window shows the same
    /// frame at the same size, a camera takes its maps, and no others have to be drawn.
    ///
    /// `now` is any clock. It never waits for a tile. A map that fails has no picture and is tried
    /// again after a second, by that clock; the others are drawn, and the first failure is
    /// returned.
    ///
    /// There are at most four maps at a time for each purpose. One that no frame asks for keeps its
    /// tiles for half a minute, unless another needs its place. A fifth of one frame is refused
    /// with [`GlassMapError::TooMany`].
    pub fn draw(
        &mut self,
        which: DrawnFor,
        now: Duration,
        frame: &UnitFrame,
        scale: f64,
    ) -> Result<(), GlassMapError> {
        self.supply.tidy_beside();
        let (drawn, other) = match which {
            DrawnFor::Window => (&mut self.window, &mut self.picture),
            DrawnFor::Picture => (&mut self.picture, &mut self.window),
        };
        other.give_up_if_left();
        drawn.drawn_at = Some(Instant::now());
        let is_open = |view: &&MapView| !matches!(view.content, MapContent::Chart(_));
        drawn.asked = frame.maps().filter(is_open).cloned().collect();
        drawn.scale = scale;
        drawn.maps.draw(now, &frame_of(drawn.asked.clone()), scale)
    }

    /// The pictures of the maps, for [`sim_glass_view::UnitView::encode`].
    #[must_use]
    pub fn pictures(&self, which: DrawnFor) -> Vec<MapPicture<'_>> {
        self.of(which).maps.pictures()
    }

    /// The names of the maps that cannot be drawn. They have no picture until they can.
    pub fn failed(&self, which: DrawnFor) -> impl Iterator<Item = &str> {
        self.of(which).maps.failed()
    }

    /// Whether every map shows all it is going to for the frame last drawn, as
    /// [`GlassMaps::settled`] says.
    #[must_use]
    pub fn settled(&self, which: DrawnFor) -> bool {
        self.of(which).maps.settled()
    }

    /// Whether the ground ahead of the frame last drawn is whole, as seen from latitude `lat_deg`
    /// and longitude `lon_deg`: [`GlassMaps::shows_ground_from`] says more. It can be asked before
    /// a frame is made. Ground whose tiles cannot be had, for want of a network, is not whole.
    #[must_use]
    pub fn shows_ground_from(&self, which: DrawnFor, lat_deg: f64, lon_deg: f64) -> bool {
        self.of(which).maps.shows_ground_from(lat_deg, lon_deg)
    }

    /// The credits to show wherever a window shows the maps. A camera draws its own.
    #[must_use]
    pub fn attribution(&self) -> Vec<&'static str> {
        self.window.maps.attribution()
    }

    pub(super) const fn device(&self) -> &wgpu::Device {
        &self.gpu.device
    }

    /// The maps that were drawn for `asked` at `scale`, and how far they are.
    pub(super) fn drawn_for(
        &self,
        asked: &[MapView],
        scale: f64,
    ) -> Option<(&GlassMaps, Progress)> {
        let mut both = [&self.picture, &self.window].into_iter();
        let drawn = both.find(|drawn| drawn.scale == scale && drawn.asked == asked)?;
        let description_failed = self.supply.news.description_failed();
        Some((&drawn.maps, progress(&drawn.maps, description_failed)))
    }
}

#[cfg(test)]
impl OpenMaps {
    /// The maps drawn for `which`, for what only the tests ask.
    pub(crate) const fn drawn(&self, which: DrawnFor) -> &GlassMaps {
        &self.of(which).maps
    }
}
