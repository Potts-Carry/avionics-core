// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why a display unit's frame could not be drawn.

use sim_indicate::PanelError;
use sim_render::RenderError;

/// Why a display unit's frame could not be drawn.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum GlassViewError {
    /// A scene could not be turned into triangles.
    #[error("a display unit's scene could not be tessellated")]
    Scene(#[source] PanelError),
    /// The GPU refused a pipeline, a texture or a buffer.
    #[error("the GPU refused a display unit's frame")]
    Render(#[from] RenderError),
    /// The frame has no area.
    #[error("a display unit's frame is {width}x{height} pixels")]
    EmptyFrame {
        /// Width, pixels.
        width: u32,
        /// Height, pixels.
        height: u32,
    },
    /// The frame has a map, which may be for the screen alone, so no copy is made of it.
    #[error("no picture is made of a frame with a map in it, here {id:?}")]
    MapInPicture {
        /// The name of the first map.
        id: String,
    },
    /// The device reported an error while the picture was drawn or copied, so what came of it
    /// is not the frame.
    #[error("the graphics device failed at a display unit's picture")]
    Device(#[source] wgpu::Error),
    /// The GPU did not come to the end of the drawing. A device that is lost says so to its
    /// host alone, and what it leaves can pass for a black picture.
    #[error("the graphics device did not finish a display unit's picture")]
    Unfinished,
    /// The picture did not come back from the GPU.
    #[error("a display unit's picture could not be read back: {detail}")]
    ReadBack {
        /// What the GPU said.
        detail: String,
    },
}
