// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A picture that the GPU has been told to draw, and that nobody waits for.

use std::sync::mpsc;

use super::{MARK, UnitPicture, failed, mark_buffer, rows};
use crate::GlassViewError;

pub(super) const BYTES_PER_PIXEL: u32 = 4;

/// A picture on its way from the GPU. Whoever drops it gives it up.
#[derive(Debug)]
pub struct ComingPicture {
    device: wgpu::Device,
    buffer: wgpu::Buffer,
    /// What came of the copy, once the GPU is done with it.
    copied: mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
    /// Pixels across and down.
    size: [u32; 2],
    /// Bytes of a row, without and with the gap behind it.
    row: u32,
    padded: u32,
}

impl ComingPicture {
    /// Submits `encoder`, which draws `film`, with a copy of it.
    pub(super) fn submitted(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut encoder: wgpu::CommandEncoder,
        film: &wgpu::Texture,
    ) -> Result<Self, GlassViewError> {
        let size = [film.width(), film.height()];
        let [width, height] = size;
        let row = width.saturating_mul(BYTES_PER_PIXEL);
        let padded = row
            .checked_next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            .ok_or_else(|| failed(format!("rows of {width} pixels are too long")))?;
        let picture = u64::from(padded) * u64::from(height);
        let bytes = picture + MARK.len() as u64;
        let most = device.limits().max_buffer_size;
        if bytes > most {
            return Err(failed(format!(
                "it takes {bytes} bytes, and the device has {most} for a buffer"
            )));
        }
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("glass unit picture"),
            size: bytes,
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
        let (sender, copied) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // Nobody listens any more if the picture has been given up.
            sender.send(result).ok();
        });
        Ok(Self {
            device: device.clone(),
            buffer,
            copied,
            size,
            row,
            padded,
        })
    }

    /// The picture, or why there is none, if the GPU is done with it. It gives it once, and never
    /// waits for it.
    #[must_use]
    pub fn take(&self) -> Option<Result<UnitPicture, GlassViewError>> {
        if let Err(error) = self.device.poll(wgpu::PollType::Poll) {
            return Some(Err(failed(error)));
        }
        match self.copied.try_recv() {
            Err(mpsc::TryRecvError::Empty) => None,
            Err(error @ mpsc::TryRecvError::Disconnected) => Some(Err(failed(error))),
            Ok(Err(error)) => Some(Err(failed(error))),
            Ok(Ok(())) => Some(self.read()),
        }
    }

    fn read(&self) -> Result<UnitPicture, GlassViewError> {
        let [width, height] = self.size;
        let picture = u64::from(self.padded) * u64::from(height);
        let bytes = self.buffer.get_mapped_range(..).map_err(failed)?;
        let rgba = rows(
            &bytes,
            picture as usize,
            self.padded as usize,
            self.row as usize,
        )?;
        Ok(UnitPicture {
            width,
            height,
            rgba,
        })
    }
}
