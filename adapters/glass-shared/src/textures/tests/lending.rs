// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Who has a texture, and what is left after a failure.

use super::*;

/// Commands that `wgpu` refuses, after a picture that is right.
fn faulty(gpu: &SharedGpu, painter: &Painter, view: &wgpu::TextureView) -> wgpu::CommandEncoder {
    let mut encoder = painter.paint(gpu, view, 6);
    let buffer = |usage| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 4,
            usage,
            mapped_at_creation: false,
        })
    };
    let (from, to) = (
        buffer(wgpu::BufferUsages::COPY_SRC),
        buffer(wgpu::BufferUsages::COPY_DST),
    );
    encoder.copy_buffer_to_buffer(&from, 0, &to, 0, 8);
    encoder
}

#[test]
fn a_lent_texture_is_not_drawn_into_until_it_is_returned() {
    let gpu = SharedGpu::open_blocking().unwrap();
    let mut textures = SharedTextures::new(&gpu, SIZE, 2).unwrap();
    let painter = Painter::new(&gpu.device);
    let other = Other::new();
    let opened = other.open(textures.lent()[0], SIZE);
    // It is not lent yet, so there is nothing to give back.
    textures.returned(0);
    let view = textures.view(0).unwrap().clone();
    textures
        .finish_blocking(0, painter.paint(&gpu, &view, 1))
        .unwrap();
    // It was waited for, so whoever has it next does not wait.
    let state = gpu.device.poll(wgpu::PollType::Poll).unwrap();
    assert!(state.is_queue_empty());
    assert!(textures.view(0).is_none());
    assert!(textures.view(1).is_some());
    let again = textures.finish_blocking(0, painter.paint(&gpu, &view, 2));
    assert!(matches!(again, Err(SharedError::Lent)), "{again:?}");
    // The refused one has neither changed the picture nor signalled anything.
    assert!(other.read(&opened, SIZE) == painter.through_memory(&gpu, 1));
    assert!(textures.view(0).is_none(), "nobody has given it back");
    textures.returned(1);
    assert!(textures.view(0).is_none(), "another one is back");

    textures.returned(0);
    let encoder = painter.paint(&gpu, textures.view(0).unwrap(), 3);
    textures.finish_blocking(0, encoder).unwrap();
    assert!(other.read(&opened, SIZE) == painter.through_memory(&gpu, 3));
    // There is no third.
    textures.returned(2);
    let none = gpu.device.create_command_encoder(&Default::default());
    let none = textures.finish_blocking(2, none);
    assert!(matches!(none, Err(SharedError::NoTexture)), "{none:?}");
}

#[test]
fn a_picture_that_is_refused_is_not_handed_over() {
    let gpu = SharedGpu::open_blocking().unwrap();
    let mut textures = SharedTextures::new(&gpu, SIZE, 1).unwrap();
    let painter = Painter::new(&gpu.device);
    let other = Other::new();
    let opened = other.open(textures.lent()[0], SIZE);
    let encoder = faulty(&gpu, &painter, textures.view(0).unwrap());
    let refused = textures.finish_blocking(0, encoder);
    assert!(
        matches!(refused, Err(SharedError::Picture(_))),
        "{refused:?}"
    );
    // Nothing was signalled, so the next one can be.
    let encoder = painter.paint(&gpu, textures.view(0).unwrap(), 4);
    textures.finish_blocking(0, encoder).unwrap();
    assert!(other.read(&opened, SIZE) == painter.through_memory(&gpu, 4));
}

#[test]
fn a_texture_whose_end_is_not_seen_does_not_come_back() {
    let gpu = SharedGpu::open_blocking().unwrap();
    let mut textures = SharedTextures::new(&gpu, SIZE, 2).unwrap();
    let painter = Painter::new(&gpu.device);
    let encoder = painter.paint(&gpu, textures.view(0).unwrap(), 1);
    let lost = textures.finish_with(0, encoder, |_| Err(SharedError::Lost("a test".to_owned())));
    assert!(matches!(lost, Err(SharedError::Lost(_))), "{lost:?}");
    textures.returned(0);
    assert!(textures.view(0).is_none());
    let encoder = gpu.device.create_command_encoder(&Default::default());
    let again = textures.finish_blocking(0, encoder);
    assert!(matches!(again, Err(SharedError::Spoilt)), "{again:?}");
    // The other one is as it was.
    let encoder = painter.paint(&gpu, textures.view(1).unwrap(), 2);
    textures.finish_blocking(1, encoder).unwrap();
}

#[test]
fn a_device_that_is_gone_finishes_nothing() {
    let gpu = SharedGpu::open_blocking().unwrap();
    let mut textures = SharedTextures::new(&gpu, SIZE, 2).unwrap();
    let painter = Painter::new(&gpu.device);
    let encoder = painter.paint(&gpu, textures.view(0).unwrap(), 1);
    let gone = textures.finish_with(0, encoder, |device| {
        device.destroy();
        // Whatever this says, the device is gone.
        device.poll(wgpu::PollType::wait_indefinitely()).ok();
        Ok(())
    });
    assert!(matches!(gone, Err(SharedError::Lost(_))), "{gone:?}");
    assert!(textures.view(1).is_none());
    let encoder = gpu.device.create_command_encoder(&Default::default());
    let gone = textures.finish_blocking(1, encoder);
    assert!(matches!(gone, Err(SharedError::Lost(_))), "{gone:?}");
}
