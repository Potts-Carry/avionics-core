// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Why textures cannot be shared.

/// Why there is no device that can lend its textures. Pictures then go through main memory.
#[derive(Debug, thiserror::Error)]
pub enum SharedError {
    /// No graphics processor can be used with Vulkan.
    #[error("no graphics processor can be used with Vulkan: {0}")]
    NoAdapter(#[from] wgpu::RequestAdapterError),
    /// The driver cannot lend textures.
    #[error("the graphics driver lacks {0}")]
    Lacks(&'static str),
    /// The device cannot be opened.
    #[error("the graphics processor cannot be opened: {0}")]
    Open(String),
    /// A texture cannot be made or lent.
    #[error("a texture cannot be shared: {0}")]
    Texture(String),
    /// There is no such texture.
    #[error("there is no such texture")]
    NoTexture,
    /// The graphics processor does not finish.
    #[error("the graphics processor does not finish a picture: {0}")]
    Lost(String),
}
