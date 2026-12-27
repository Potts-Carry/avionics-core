// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A frame without maps as a picture on the CPU.
//!
//! A map may be for the screen alone. [`UnitView`] offers no copy of its picture, and a
//! [`UnitCamera`] refuses every frame that asks for a map. It is also never handed one, unlike a
//! view, which gets the host's maps with each frame.

use std::pin::pin;
use std::task::{Context, Poll, Waker};

use sim_glass::{Faces, Sheet, UnitFrame};

use crate::view::{UnitView, unit_texture};
use crate::{GlassViewError, UnitPicture};

/// Draws frames without maps into pictures that a program can read, for tests and documents.
/// It draws as a [`UnitView`] does, with passes and a texture of its own.
pub struct UnitCamera {
    view: UnitView,
    film: wgpu::Texture,
    film_view: wgpu::TextureView,
}

/// The name of a map that `frame` asks for. A part that a frame or a sheet gets later does
/// not compile here until it is said whether a map can be in it.
fn a_map_of(frame: &UnitFrame) -> Option<&str> {
    let UnitFrame {
        size: _,
        brightness: _,
        sheets,
    } = frame;
    let mut maps = sheets.iter().flat_map(|sheet| {
        let Sheet { maps, scenes: _ } = sheet;
        maps
    });
    maps.next().map(|map| map.id.as_str())
}

/// Whether `scope` has caught nothing. Outside a browser it is known at once.
fn quiet(scope: wgpu::ErrorScopeGuard) -> Result<(), GlassViewError> {
    match pin!(scope.pop()).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(None) => Ok(()),
        Poll::Ready(Some(error)) => Err(GlassViewError::Device(error)),
        Poll::Pending => Err(GlassViewError::Unfinished),
    }
}

/// Does `work`, and fails with the first error that `device` reports meanwhile on this thread. It
/// says more than what `work` makes of it, which may even be a picture. Such errors do not reach
/// the host's own handler, and that of wgpu panics.
///
/// After a failure it submits an empty list. wgpu keeps what was written to buffers and textures
/// until the next submission, and refuses one of commands that are not valid before it takes any
/// of that. So failure after failure would use up the memory.
pub fn watched<T>(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    work: impl FnOnce() -> Result<T, GlassViewError>,
) -> Result<T, GlassViewError> {
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let done = work();
    if done.is_err() {
        queue.submit([]);
    }
    // The last one begun has to end first.
    let [validation, internal, memory] = [validation, internal, memory].map(quiet);
    // A lack of memory makes the uses of what could not be had invalid as well.
    memory.and(internal).and(validation).and(done)
}

impl UnitCamera {
    /// A camera whose pictures are `size` pixels large, lettered in `faces`.
    pub async fn new(
        device: &wgpu::Device,
        faces: Faces,
        size: [u32; 2],
    ) -> Result<Self, GlassViewError> {
        let view = UnitView::new(device, faces, size).await?;
        let film = unit_texture(
            device,
            "glass unit picture",
            size,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        Ok(Self {
            view,
            film_view: film.create_view(&wgpu::TextureViewDescriptor::default()),
            film,
        })
    }

    /// The picture of `frame`, once the GPU has drawn it. A frame that asks for a map is
    /// refused before anything is drawn, whether or not the map would be seen.
    ///
    /// Errors of the device become this one's, and do not reach the host's own handler. A
    /// picture is given only if the GPU came to the end of its drawing.
    ///
    /// # Panics
    ///
    /// wgpu 30 panics in its own code if the wait for the GPU fails for another reason than
    /// time, as it may when a device is lost in the middle of it. A host that has to go on
    /// catches that.
    pub fn picture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &UnitFrame,
    ) -> Result<UnitPicture, GlassViewError> {
        if let Some(id) = a_map_of(frame) {
            return Err(GlassViewError::MapInPicture { id: id.to_owned() });
        }
        watched((device, queue), || self.take(device, queue, frame))
    }

    fn take(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &UnitFrame,
    ) -> Result<UnitPicture, GlassViewError> {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("glass unit picture"),
        });
        self.view
            .draw(device, queue, &mut encoder, frame, &[], &self.film_view)?;
        UnitPicture::read(device, queue, encoder, &self.film)
    }
}

#[cfg(test)]
mod tests;
