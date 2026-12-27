// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why there is no picture of a frame with open maps.

use sim_glass::GlassError;
use sim_glass_view::GlassViewError;

use super::GroundState;

/// Why there is no picture of a frame with open maps.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum OpenMapError {
    /// The frame has a map that this picture may not or cannot have: a published chart, or, over
    /// [`crate::OpenGround`], the ground ahead. No part of the frame is drawn then.
    #[error("no picture is made of a frame with map {id:?} in it, which is not of open data")]
    NotOpen {
        /// The name of the first such map.
        id: String,
    },
    /// The maps of the frame were not drawn for this very frame and for pictures of this size, or
    /// others have been drawn since.
    #[error("map {id:?} has not been drawn for this frame at the size of the picture")]
    NotDrawn {
        /// The name of the first such map.
        id: String,
    },
    /// There is no ground ahead to show. Without it the picture would pass for one with a sky
    /// down to the lower edge.
    #[error("the ground ahead of map {id:?} is not in the picture: {why:?}")]
    NoGroundAhead {
        /// The name of the map.
        id: String,
        /// Why: it could not be drawn, or its credit has no place.
        why: GroundState,
    },
    /// The maps are drawn by another graphics device than the camera's.
    #[error("the maps are drawn by another graphics device than the camera's")]
    OtherDevice,
    /// The map engine could not be made.
    #[error("the engine of the maps of open data could not be made: {0}")]
    Engine(String),
    /// The credit of the maps could not be lettered.
    #[error("the credit of the maps cannot be lettered")]
    Credit(#[source] GlassError),
    /// The frame could not be drawn.
    #[error("a frame with open maps could not be drawn")]
    View(#[from] GlassViewError),
}
