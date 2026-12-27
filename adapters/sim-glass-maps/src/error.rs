// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why a map could not be drawn, or a chart not be had.

use std::path::PathBuf;

#[cfg(not(target_arch = "wasm32"))]
use sim_glass_view::GlassViewError;
use sim_maplibre::MapAdapterError;

/// Why a map could not be drawn.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum GlassMapError {
    /// The engine draws into a format that would have its colours encoded twice.
    #[error(
        "maps drawn as {format:?} cannot be laid on a display unit, which reads plain unorm \
         textures"
    )]
    ColourFormat {
        /// The engine's colour format.
        format: wgpu::TextureFormat,
    },
    /// The view has no area, or looks from nowhere.
    #[error("map {id} cannot look where it is asked to: {detail}")]
    View {
        /// The map's name.
        id: String,
        /// What is wrong with it.
        detail: &'static str,
    },
    /// The map engine refused.
    #[error("the map engine could not draw map {id}")]
    Engine {
        /// The map's name.
        id: String,
        /// The engine's reason.
        #[source]
        source: MapAdapterError,
    },
    /// The frame asks for more maps than are drawn at a time.
    #[error("map {id} is one too many: only {most} are drawn at a time")]
    TooMany {
        /// The map's name.
        id: String,
        /// How many there can be.
        most: usize,
    },
    /// The graphics device reported an error while the map was drawn.
    #[cfg(not(target_arch = "wasm32"))]
    #[error("the graphics device failed at map {id}")]
    Device {
        /// The map's name.
        id: String,
        /// The device's reason.
        #[source]
        source: GlassViewError,
    },
}

/// Why a chart is not at hand.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ChartError {
    /// There is no such file.
    #[error("there is no chart archive at {}", path.display())]
    Missing {
        /// Where it should be.
        path: PathBuf,
    },
    /// The file is there and cannot be read.
    #[error("the chart archive at {} cannot be read", path.display())]
    Unreadable {
        /// The archive.
        path: PathBuf,
        /// The system's reason.
        #[source]
        source: std::io::Error,
    },
    /// The file is not an archive a chart can be drawn from.
    #[error("no chart can be drawn from {}: {detail}", path.display())]
    Unsuitable {
        /// The archive.
        path: PathBuf,
        /// What is wrong with it.
        detail: &'static str,
    },
}
