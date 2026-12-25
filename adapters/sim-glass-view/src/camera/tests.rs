// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A device that fails gives an error, never the bytes it left.

use sim_render::HeadlessGpu;

use super::*;

const SIZE: [u32; 2] = [100, 60];

fn gpu_and_camera() -> (HeadlessGpu, UnitCamera) {
    pollster::block_on(async {
        let gpu = HeadlessGpu::new().await.expect("a GPU");
        let faces = Faces::load().expect("the faces read");
        let camera = UnitCamera::new(&gpu.device, faces, SIZE).await;
        (gpu, camera.expect("a camera"))
    })
}

fn frame() -> UnitFrame {
    UnitFrame {
        size: SIZE,
        brightness: 1.0,
        sheets: Default::default(),
    }
}

#[test]
fn an_error_of_the_device_is_the_cameras_and_gives_no_picture() {
    let (gpu, mut camera) = gpu_and_camera();
    let sound = camera.picture(&gpu.device, &gpu.queue, &frame());
    assert!(sound.is_ok(), "{sound:?}");
    // The GPU refuses to draw into it from now on.
    camera.film.destroy();
    let refused = camera.picture(&gpu.device, &gpu.queue, &frame());
    assert!(
        matches!(
            refused,
            Err(GlassViewError::Device(wgpu::Error::Validation { .. }))
        ),
        "{:?}",
        refused.map(|picture| picture.rgba().len())
    );
    gpu.check_device()
        .expect("the camera has told of it, and the host hears nothing");
    // The next camera of the same device is not held to it.
    let faces = Faces::load().expect("the faces read");
    let next = pollster::block_on(UnitCamera::new(&gpu.device, faces, SIZE));
    let sound = next
        .expect("a camera")
        .picture(&gpu.device, &gpu.queue, &frame());
    assert!(sound.is_ok(), "{sound:?}");
}

#[test]
fn a_lost_device_gives_no_picture() {
    let (gpu, mut camera) = gpu_and_camera();
    gpu.device.destroy();
    let refused = camera.picture(&gpu.device, &gpu.queue, &frame());
    assert!(refused.is_err(), "a lost device gave a picture");
}
