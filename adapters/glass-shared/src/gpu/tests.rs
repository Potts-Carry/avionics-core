// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use super::*;

/// The same number out of another structure of Vulkan, which has that of the driver beside it.
fn uuid_as_vulkan_1_2_tells(gpu: &SharedGpu) -> [u8; 16] {
    // SAFETY: nothing of it is destroyed here.
    let raw = unsafe { gpu.adapter.as_hal::<Api>() }.unwrap();
    let mut all = vk::PhysicalDeviceVulkan11Properties::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut all);
    // SAFETY: the instance made this physical device. A driver that does not know the structure
    // leaves it as it is.
    unsafe {
        raw.shared_instance()
            .raw_instance()
            .get_physical_device_properties2(raw.raw_physical_device(), &mut properties);
    }
    assert_ne!(all.device_uuid, all.driver_uuid);
    all.device_uuid
}

#[test]
fn it_opens_with_all_it_takes_and_draws() {
    let gpu = SharedGpu::open_blocking().unwrap();
    assert_ne!(gpu.uuid(), [0; 16]);
    assert_eq!(gpu.uuid(), uuid_as_vulkan_1_2_tells(&gpu));
    assert_eq!(gpu.uuid(), SharedGpu::open_blocking().unwrap().uuid());
    {
        // SAFETY: nothing of it is destroyed here.
        let raw = unsafe { gpu.device.as_hal::<Api>() }.unwrap();
        let enabled = raw.enabled_device_extensions();
        assert!(EXTENSIONS.iter().all(|name| enabled.contains(name)));
    }
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 64,
            height: 1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let read = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &texture.create_view(&Default::default()),
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::GREEN),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    let into = wgpu::TexelCopyBufferInfo {
        buffer: &read,
        layout: wgpu::TexelCopyBufferLayout::default(),
    };
    encoder.copy_texture_to_buffer(texture.as_image_copy(), into, texture.size());
    gpu.queue.submit([encoder.finish()]);
    read.map_async(wgpu::MapMode::Read, .., |mapped| mapped.unwrap());
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    assert!(pollster::block_on(scope.pop()).is_none());
    let rows = read.get_mapped_range(..).unwrap();
    assert!(rows.chunks(4).all(|pixel| pixel == [0, 255, 0, 255]));
}
