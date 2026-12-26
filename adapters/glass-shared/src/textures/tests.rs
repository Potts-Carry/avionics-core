// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
mod lending;
mod other;

use super::*;
use other::Other;

const SIZE: [u32; 2] = [200, 120];
/// The bytes of `RGBA8` with the curve of sRGB, whatever the crate says.
const CURVED: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// As many rounds as show that a semaphore is signalled and waited on again and again.
const ROUNDS: u32 = 7;

/// Draws a picture that is another in every pixel and in every round.
struct Painter {
    pipeline: wgpu::RenderPipeline,
}

const PAINT: &str = "
struct Round { number: u32 }
@group(0) @binding(0) var<uniform> round: Round;
@vertex fn corner(@builtin(vertex_index) at: u32) -> @builtin(position) vec4<f32> {
    return vec4(f32(at & 1) * 4.0 - 1.0, f32(at >> 1) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment fn paint(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let place = vec3(at.x / 200.0, at.y / 120.0, f32(round.number) / 7.0);
    return vec4(place, 1.0);
}
";

impl Painter {
    fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(PAINT.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: None,
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: None,
                compilation_options: Default::default(),
                targets: &[Some(CURVED.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline }
    }

    fn paint(&self, gpu: &SharedGpu, view: &wgpu::TextureView, round: u32) -> wgpu::CommandEncoder {
        let number = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 4,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&number, 0, &round.to_le_bytes());
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: number.as_entire_binding(),
            }],
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        encoder
    }

    /// The same picture on the way through main memory.
    fn through_memory(&self, gpu: &SharedGpu, round: u32) -> Vec<u8> {
        let [width, height] = SIZE;
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: CURVED,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let stride = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let read = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(stride * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.paint(gpu, &texture.create_view(&Default::default()), round);
        let into = wgpu::TexelCopyBufferInfo {
            buffer: &read,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
        };
        encoder.copy_texture_to_buffer(texture.as_image_copy(), into, texture.size());
        gpu.queue.submit([encoder.finish()]);
        read.map_async(wgpu::MapMode::Read, .., |mapped| mapped.unwrap());
        gpu.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let rows = read.get_mapped_range(..).unwrap();
        let rows = rows.chunks(stride as usize);
        rows.flat_map(|row| row[..width as usize * 4].to_vec())
            .collect()
    }
}

#[test]
fn another_device_finds_the_same_bytes_in_every_round() {
    let gpu = SharedGpu::open_blocking().unwrap();
    let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
    let mut textures = SharedTextures::new(&gpu, SIZE, 3).unwrap();
    let lent = textures.lent();
    assert!(lent.iter().all(|one| one.bytes >= 200 * 120 * 4));
    // A device of an instance of its own, which knows the handles and nothing else.
    let other = Other::new();
    assert_eq!(other.gpu.uuid(), gpu.uuid());
    let opened: Vec<_> = lent.iter().map(|one| other.open(*one, SIZE)).collect();
    let painter = Painter::new(&gpu.device);
    let mut before = Vec::new();
    for round in 0..ROUNDS {
        let place = round as usize % 3;
        let encoder = painter.paint(&gpu, textures.view(place).unwrap(), round);
        textures.finish_blocking(place, encoder).unwrap();
        let found = other.read(&opened[place], SIZE);
        textures.returned(place);
        assert!(
            found == painter.through_memory(&gpu, round),
            "round {round}"
        );
        assert!(found != before, "round {round} shows the one before");
        before = found;
    }
    assert!(pollster::block_on(scope.pop()).is_none());
}

#[test]
fn what_was_opened_outlives_the_textures() {
    let gpu = SharedGpu::open_blocking().unwrap();
    let mut textures = SharedTextures::new(&gpu, SIZE, 1).unwrap();
    let painter = Painter::new(&gpu.device);
    let other = Other::new();
    let opened = other.open(textures.lent()[0], SIZE);
    let encoder = painter.paint(&gpu, textures.view(0).unwrap(), 5);
    textures.finish_blocking(0, encoder).unwrap();
    let expected = painter.through_memory(&gpu, 5);
    drop(textures);
    drop(gpu);
    assert!(other.read(&opened, SIZE) == expected);
}

#[test]
fn no_handle_is_left_open() {
    let gpu = SharedGpu::open_blocking().unwrap();
    let textures = SharedTextures::new(&gpu, SIZE, 3).unwrap();
    assert_eq!(textures.view(3).map(|_| ()), None);
    let lent = textures.lent();
    assert!(lent.iter().all(|one| other::is_open(one.memory)));
    drop(textures);
    // The driver opens some for itself at first. Each of these leaves six if ours stay.
    let count = || (0..20).for_each(|_| drop(SharedTextures::new(&gpu, SIZE, 3).unwrap()));
    count();
    let before = other::open_handles();
    count();
    let more = other::open_handles().saturating_sub(before);
    assert!(more < 40, "{more} more handles are open");
}

#[test]
fn no_memory_is_left_taken() {
    let gpu = SharedGpu::open_blocking().unwrap();
    // Each is of 16 MB, so 640 MB are taken if they stay.
    let some = || {
        for _ in 0..20 {
            drop(SharedTextures::new(&gpu, [2_048, 2_048], 2).unwrap());
            gpu.device
                .poll(wgpu::PollType::wait_indefinitely())
                .unwrap();
        }
    };
    some();
    let before = other::taken_memory(&gpu);
    some();
    let more = other::taken_memory(&gpu).saturating_sub(before);
    assert!(more < 100_000_000, "{more} more bytes are taken");
}
