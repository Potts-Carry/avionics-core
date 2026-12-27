// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Copies a texture to the CPU: that of a [`UnitCamera`](crate::UnitCamera), or one that a host has
//! drawn itself.

use crate::{GlassViewError, camera::watched};

mod coming;

pub use coming::ComingPicture;

/// Copied behind the picture last of all. A buffer that the GPU has not written is zero.
const MARK: [u8; 4] = *b"done";

/// A display unit's picture on the CPU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitPicture {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn failed(why: impl std::fmt::Display) -> GlassViewError {
    GlassViewError::ReadBack {
        detail: why.to_string(),
    }
}

/// The rows of a picture, without the gaps between them, if the mark behind them says that
/// the GPU has written them.
fn rows(
    bytes: &[u8],
    picture: usize,
    padded: usize,
    row: usize,
) -> Result<Vec<u8>, GlassViewError> {
    match bytes.split_at_checked(picture) {
        // Whole rows are copied: byte by byte it takes milliseconds in every frame of a host.
        Some((lines, mark)) if mark == MARK => Ok(lines
            .chunks_exact(padded)
            .filter_map(|line| line.get(..row))
            .collect::<Vec<_>>()
            .concat()),
        _ => Err(GlassViewError::Unfinished),
    }
}

/// A buffer that holds the mark.
fn mark_buffer(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::Buffer {
    let mark = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("glass unit picture mark"),
        size: MARK.len() as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    queue.write_buffer(&mark, 0, &MARK);
    mark
}

/// What `draw` records.
fn recorded(
    device: &wgpu::Device,
    draw: impl FnOnce(&mut wgpu::CommandEncoder) -> Result<(), GlassViewError>,
) -> Result<wgpu::CommandEncoder, GlassViewError> {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("host's unit picture"),
    });
    draw(&mut encoder)?;
    Ok(encoder)
}

impl UnitPicture {
    /// Width, pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Height, pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Red, green, blue and alpha of every pixel, sRGB-encoded, one byte each. Rows follow
    /// one another without a gap, the top one first.
    #[must_use]
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// The bytes of [`Self::rgba`], without copying them.
    #[must_use]
    pub fn into_rgba(self) -> Vec<u8> {
        self.rgba
    }

    /// The picture that `draw` records into `film`, a texture of red, green, blue and alpha with
    /// one byte each that can be copied from, once the GPU has drawn it.
    ///
    /// Only for what may leave the screen: the crate's documentation says what never may.
    ///
    /// Errors of the device become this one's, and do not reach the host's own handler. A picture
    /// is given only if the GPU came to the end of its drawing.
    ///
    /// # Panics
    ///
    /// wgpu 30 panics in its own code if the wait for the GPU fails for another reason than
    /// time, as it may when a device is lost in the middle of it. A host that has to go on
    /// catches that.
    pub fn taken_blocking(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        film: &wgpu::Texture,
        draw: impl FnOnce(&mut wgpu::CommandEncoder) -> Result<(), GlassViewError>,
    ) -> Result<Self, GlassViewError> {
        watched((device, queue), || {
            let encoder = recorded(device, draw)?;
            Self::read(device, queue, encoder, film)
        })
    }

    /// The same picture, but without waiting for the GPU: [`ComingPicture::take`] gives it once it
    /// is there. `film` can be drawn anew at once.
    pub fn begun(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        film: &wgpu::Texture,
        draw: impl FnOnce(&mut wgpu::CommandEncoder) -> Result<(), GlassViewError>,
    ) -> Result<ComingPicture, GlassViewError> {
        watched((device, queue), || {
            let encoder = recorded(device, draw)?;
            ComingPicture::submitted(device, queue, encoder, film)
        })
    }

    /// Submits `encoder`, which draws `film`, and waits for a copy of it.
    pub(crate) fn read(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: wgpu::CommandEncoder,
        film: &wgpu::Texture,
    ) -> Result<Self, GlassViewError> {
        let coming = ComingPicture::submitted(device, queue, encoder, film)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(failed)?;
        coming.take().unwrap_or(Err(GlassViewError::Unfinished))
    }
}

#[cfg(test)]
mod tests;
