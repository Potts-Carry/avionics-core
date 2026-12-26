// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Textures for the frames of a display unit, that another program can open.

mod raw;
#[cfg(test)]
mod tests;

use std::os::windows::io::{AsRawHandle, OwnedHandle};

use crate::{SharedError, SharedGpu};
use raw::Way;

/// What is in the memory: the bytes OpenGL knows as `RGBA8`.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// What is drawn into: the same bytes, with the curve of sRGB.
const DRAWN: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// What the other program opens one texture with: handles of this process, which are closed
/// when the textures are dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lent {
    /// The size of its memory, bytes.
    pub bytes: u64,
    /// The handle of its memory.
    pub memory: u64,
    /// The handle of the semaphore that is signalled with each picture in it.
    pub semaphore: u64,
}

/// Textures of one size. They stay usable by whoever has opened them, also when these are
/// dropped.
pub struct SharedTextures {
    gpu: SharedGpu,
    textures: Vec<One>,
}

struct One {
    // The other fields are dropped with it, so none of them is used later than it.
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    image: ash::vk::Image,
    signal: ash::vk::Semaphore,
    bytes: u64,
    memory: OwnedHandle,
    semaphore: OwnedHandle,
}

impl std::fmt::Debug for SharedTextures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedTextures")
            .field("lent", &self.lent())
            .finish_non_exhaustive()
    }
}

impl SharedTextures {
    /// The format of the [views](Self::view).
    pub const FORMAT: wgpu::TextureFormat = DRAWN;

    /// Makes `count` textures of `size` pixels.
    ///
    /// # Errors
    ///
    /// When the driver cannot lend such textures or has no room for them.
    pub fn new(gpu: &SharedGpu, size: [u32; 2], count: usize) -> Result<Self, SharedError> {
        let textures = (0..count).map(|_| One::new(gpu, size));
        Ok(Self {
            textures: textures.collect::<Result<_, _>>()?,
            gpu: gpu.clone(),
        })
    }

    /// What another program opens them with, in their order.
    #[must_use]
    pub fn lent(&self) -> Vec<Lent> {
        let number = |handle: &OwnedHandle| handle.as_raw_handle().addr() as u64;
        let lent = self.textures.iter().map(|one| Lent {
            bytes: one.bytes,
            memory: number(&one.memory),
            semaphore: number(&one.semaphore),
        });
        lent.collect()
    }

    /// What the next picture of the texture at `place` is drawn into. What was in it is gone
    /// then.
    #[must_use]
    pub fn view(&self, place: usize) -> Option<&wgpu::TextureView> {
        self.textures.get(place).map(|one| &one.view)
    }

    /// Submits `encoder`, which draws all of a picture into the texture at `place`, and hands
    /// the texture over once the graphics processor has finished. The other program then waits
    /// on the semaphore once, which never lasts. Until it has done that and says that nothing
    /// reads the texture any more, the texture must not be drawn into again.
    ///
    /// # Errors
    ///
    /// When there is no such texture, or the graphics processor is gone.
    pub fn finish_blocking(
        &self,
        place: usize,
        mut encoder: wgpu::CommandEncoder,
    ) -> Result<(), SharedError> {
        let one = self.textures.get(place).ok_or(SharedError::NoTexture)?;
        let SharedGpu { device, queue, .. } = &self.gpu;
        let read = wgpu::TextureTransition {
            texture: &one.texture,
            selector: None,
            state: wgpu::TextureUses::RESOURCE,
        };
        encoder.transition_resources(std::iter::empty(), std::iter::once(read));
        let hand = |way| {
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("shared texture changes hands"),
            });
            raw::hand(device, &mut encoder, one.image, way)?;
            Ok::<_, SharedError>(encoder.finish())
        };
        let (here, there) = (hand(Way::Here)?, hand(Way::There)?);
        queue.submit([here, encoder.finish(), there]);
        // With a submission of its own, or with one of another thread that comes between: either
        // way it is signalled after the picture.
        raw::signal(queue, one.signal)?;
        queue.submit([]);
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| SharedError::Lost(error.to_string()))?;
        Ok(())
    }
}

impl One {
    fn new(gpu: &SharedGpu, [width, height]: [u32; 2]) -> Result<Self, SharedError> {
        let (raw, handles) = raw::make(&gpu.device, [width, height])?;
        let (image, signal) = (raw.image, raw.semaphore);
        let wanted = wgpu::TextureDescriptor {
            label: Some("shared texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[DRAWN],
        };
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let texture = raw::wrap(&gpu.device, raw, &wanted)?;
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(DRAWN),
            ..wgpu::TextureViewDescriptor::default()
        });
        if let Some(error) = pollster::block_on(scope.pop()) {
            return Err(SharedError::Texture(error.to_string()));
        }
        Ok(Self {
            texture,
            view,
            image,
            signal,
            bytes: handles.bytes,
            memory: handles.memory,
            semaphore: handles.semaphore,
        })
    }
}
