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
///
/// They are for one opener. When it goes away, nobody knows whether it has still waited on the
/// semaphores, so whoever comes next is given new ones.
pub struct SharedTextures {
    gpu: SharedGpu,
    textures: Vec<One>,
}

/// Who has a texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hand {
    /// It can be drawn into.
    Here,
    /// The other program waits on its semaphore, or reads it.
    Lent,
    /// Its semaphore may be signalled or not, so it is of no use any more.
    Spoilt,
}

struct One {
    hand: Hand,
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
    /// then. There is none while the other program has the texture, after a failure of
    /// [`finish_blocking`](Self::finish_blocking) that has spoilt it, or if the device is gone.
    ///
    /// It is for one picture. One that is kept and drawn into later changes the picture that the
    /// other program shows.
    #[must_use]
    pub fn view(&self, place: usize) -> Option<&wgpu::TextureView> {
        let one = self.textures.get(place)?;
        (one.hand == Hand::Here && !self.gpu.is_lost()).then_some(&one.view)
    }

    /// Submits `encoder`, which draws all of a picture into the texture at `place`, and hands
    /// the texture over once the graphics processor has finished. The other program then waits
    /// on the semaphore once, which never lasts. The texture is lent until it is
    /// [returned](Self::returned).
    ///
    /// # Errors
    ///
    /// - [`SharedError::NoTexture`] and [`SharedError::Lent`]: nothing was done.
    /// - [`SharedError::Picture`]: the picture was not drawn. The texture was not handed over and
    ///   can be drawn into again.
    /// - All others: the way through this texture is over. It has no [view](Self::view) any more,
    ///   and giving it back changes nothing. The other program must not be told of a picture in it.
    pub fn finish_blocking(
        &mut self,
        place: usize,
        encoder: wgpu::CommandEncoder,
    ) -> Result<(), SharedError> {
        self.finish_with(place, encoder, |device| {
            let done = device.poll(wgpu::PollType::wait_indefinitely());
            done.map_err(|error| SharedError::Lost(error.to_string()))?;
            Ok(())
        })
    }

    /// The other program has waited on the semaphore of the texture at `place`, and nothing of it
    /// reads the texture any more. This changes nothing for one that is not lent.
    ///
    /// Nobody here can check that. If the other program has not waited, the semaphore is signalled a
    /// second time, and Vulkan does not say what happens then: the device may be lost, or the other
    /// program may wait for a signal that never comes. If it still reads, it shows parts of two
    /// pictures.
    pub fn returned(&mut self, place: usize) {
        if let Some(one) = self.textures.get_mut(place)
            && one.hand == Hand::Lent
        {
            one.hand = Hand::Here;
        }
    }

    /// Does what [`finish_blocking`](Self::finish_blocking) says, with `wait` for the graphics
    /// processor to finish.
    fn finish_with(
        &mut self,
        place: usize,
        mut encoder: wgpu::CommandEncoder,
        wait: impl FnOnce(&wgpu::Device) -> Result<(), SharedError>,
    ) -> Result<(), SharedError> {
        let one = self.textures.get_mut(place).ok_or(SharedError::NoTexture)?;
        match one.hand {
            Hand::Here => {}
            Hand::Lent => return Err(SharedError::Lent),
            Hand::Spoilt => return Err(SharedError::Spoilt),
        }
        let gone = || SharedError::Lost("the device is gone".to_owned());
        if self.gpu.is_lost() {
            return Err(gone());
        }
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
        // Whatever fails from here on, nobody can tell whether the other program has it.
        one.hand = Hand::Spoilt;
        let submitted = checked(device, || {
            queue.submit([here, encoder.finish(), there]);
        });
        if matches!(submitted, Err(SharedError::Picture(_))) {
            // `wgpu` submits none of the three if there is a fault in one.
            one.hand = Hand::Here;
        }
        submitted?;
        // With a submission of its own, or with one of another thread that comes between: either
        // way it is signalled after the picture.
        raw::signal(queue, one.signal)?;
        checked(device, || {
            queue.submit([]);
        })?;
        wait(device)?;
        if self.gpu.is_lost() {
            return Err(gone());
        }
        one.hand = Hand::Lent;
        Ok(())
    }
}

/// Does what `submit` says, and gives the error that `wgpu` would report elsewhere.
fn checked(device: &wgpu::Device, submit: impl FnOnce()) -> Result<(), SharedError> {
    let faults = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let room = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let others = device.push_error_scope(wgpu::ErrorFilter::Internal);
    submit();
    // The one that was begun last ends first.
    let others = pollster::block_on(others.pop());
    let room = pollster::block_on(room.pop());
    let faults = pollster::block_on(faults.pop());
    if let Some(error) = others.or(room) {
        return Err(SharedError::Lost(error.to_string()));
    }
    faults.map_or(Ok(()), |error| Err(SharedError::Picture(error.to_string())))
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
            hand: Hand::Here,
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
