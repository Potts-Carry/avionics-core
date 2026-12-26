// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Copies a texture to the CPU: that of a [`UnitCamera`](crate::UnitCamera), or one that a host has
//! drawn itself.

use std::sync::mpsc;

use crate::{GlassViewError, camera::watched};

const BYTES_PER_PIXEL: u32 = 4;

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
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("host's unit picture"),
            });
            draw(&mut encoder)?;
            Self::read(device, queue, encoder, film)
        })
    }

    /// Submits `encoder`, which draws `film`, and waits for a copy of it.
    pub(crate) fn read(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut encoder: wgpu::CommandEncoder,
        film: &wgpu::Texture,
    ) -> Result<Self, GlassViewError> {
        let (width, height) = (film.width(), film.height());
        let row = width.saturating_mul(BYTES_PER_PIXEL);
        let padded = row
            .checked_next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            .ok_or_else(|| failed(format!("rows of {width} pixels are too long")))?;
        let picture = u64::from(padded) * u64::from(height);
        let size = picture + MARK.len() as u64;
        let most = device.limits().max_buffer_size;
        if size > most {
            return Err(failed(format!(
                "it takes {size} bytes, and the device has {most} for a buffer"
            )));
        }
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glass unit picture"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            film.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            film.size(),
        );
        let mark = mark_buffer(device, queue);
        encoder.copy_buffer_to_buffer(&mark, 0, &buffer, picture, MARK.len() as u64);
        queue.submit([encoder.finish()]);
        let (sender, receiver) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // Nobody listens any more only if waiting has failed already.
            sender.send(result).ok();
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(failed)?;
        receiver.recv().map_err(failed)?.map_err(failed)?;
        let bytes = buffer.get_mapped_range(..).map_err(failed)?;
        let rgba = rows(&bytes, picture as usize, padded as usize, row as usize)?;
        Ok(Self {
            width,
            height,
            rgba,
        })
    }
}

#[cfg(test)]
mod tests;
