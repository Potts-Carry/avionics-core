// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A frame without maps as a picture on the CPU.
//!
//! A map may be for the screen alone, so nothing that has had one in it is ever copied:
//! [`UnitView`] offers no copy of its picture, and a [`UnitCamera`] refuses every frame that
//! asks for a map. It is also never handed one, unlike a view, which gets the host's maps
//! with each frame.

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
    pub fn picture(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &UnitFrame,
    ) -> Result<UnitPicture, GlassViewError> {
        if let Some(id) = a_map_of(frame) {
            return Err(GlassViewError::MapInPicture { id: id.to_owned() });
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("glass unit picture"),
        });
        self.view
            .draw(device, queue, &mut encoder, frame, &[], &self.film_view)?;
        UnitPicture::read(device, queue, encoder, &self.film)
    }
}
