// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Copies a texture to the CPU. Only a [`UnitCamera`](crate::UnitCamera) asks for it.

use std::sync::mpsc;

use crate::GlassViewError;

const BYTES_PER_PIXEL: u32 = 4;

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
        let size = u64::from(padded) * u64::from(height);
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
        let rgba = bytes
            .chunks_exact(padded as usize)
            .flat_map(|line| line.iter().take(row as usize))
            .copied()
            .collect();
        Ok(Self {
            width,
            height,
            rgba,
        })
    }
}
