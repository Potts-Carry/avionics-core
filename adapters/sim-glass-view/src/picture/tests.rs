// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A picture counts only with the mark behind it.

use sim_render::HeadlessGpu;

use super::{coming::BYTES_PER_PIXEL, *};

/// Two rows of one pixel, each with a gap of four bytes.
const LINES: [u8; 16] = [1, 2, 3, 4, 0, 0, 0, 0, 5, 6, 7, 8, 0, 0, 0, 0];

#[test]
fn rows_with_the_mark_behind_them_are_the_picture() {
    let whole = [&LINES[..], &MARK].concat();
    let rgba = rows(&whole, 16, 8, 4).expect("a picture");
    assert_eq!(rgba, [1, 2, 3, 4, 5, 6, 7, 8]);
}

/// The gaps are as long as the GPU asks for, and are not empty here: none of their bytes may
/// come into the picture.
#[test]
fn rows_of_any_width_come_without_their_gaps() {
    for width in [1, 3, 63, 64, 65, 127, 1024, 1151] {
        let row = width * BYTES_PER_PIXEL as usize;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        for height in [1, 2, 5] {
            // Of 251 values in turn, so that no row is like the one above it.
            let picture: Vec<u8> = (0..row * height).map(|at| (at % 251) as u8).collect();
            let mut bytes = Vec::new();
            for line in picture.chunks_exact(row) {
                bytes.extend(line);
                bytes.resize(bytes.len() + padded - row, 0xFF);
            }
            bytes.extend(MARK);
            let rgba = rows(&bytes, padded * height, padded, row).expect("a picture");
            assert!(rgba == picture, "{width} by {height} pixels");
        }
    }
}

#[test]
fn rows_that_the_gpu_did_not_finish_are_no_picture() {
    let unwritten = [&LINES[..], &[0; 4]].concat();
    for bytes in [&unwritten[..], &LINES, &LINES[..8], &[]] {
        let refused = rows(bytes, 16, 8, 4);
        assert!(
            matches!(refused, Err(GlassViewError::Unfinished)),
            "{refused:?}"
        );
    }
}

/// wgpu holds what is written until something is submitted, and a drawing that fails submits
/// nothing.
#[test]
fn what_failed_drawings_wrote_does_not_pile_up() {
    const PART: u64 = 1 << 20;
    let gpu = pollster::block_on(HeadlessGpu::new()).expect("a GPU");
    let (device, queue) = (&gpu.device, &gpu.queue);
    let film = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 4,
            height: 4,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let buffer = |size: u64, usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let target = buffer(PART, wgpu::BufferUsages::COPY_DST);
    // The GPU gives back what it is through with. What waits for a submission it never had.
    let in_use = || {
        let through = device.poll(wgpu::PollType::wait_indefinitely());
        through.expect("the GPU comes to an end");
        let report = device.generate_allocator_report();
        report.expect("this device counts").total_allocated_bytes
    };
    let bytes = vec![7; PART as usize];
    let fail = |at_submit: bool| {
        let refused = UnitPicture::taken_blocking(device, queue, &film, |encoder| {
            queue.write_buffer(&target, 0, &bytes);
            if !at_submit {
                return Err(GlassViewError::Unfinished);
            }
            // A copy from a buffer that must not be copied from: the submission is refused.
            encoder.copy_buffer_to_buffer(&target, 0, &target, 0, 4);
            Ok(())
        });
        assert!(refused.is_err());
    };
    for at_submit in [false, true] {
        fail(at_submit);
        let before = in_use();
        for _ in 0..60 {
            fail(at_submit);
        }
        let more = in_use().saturating_sub(before);
        assert!(more < 20 * PART, "{more} bytes more, at_submit {at_submit}");
    }
}

/// The film of a picture that was begun can be drawn anew at once.
#[test]
fn begun_pictures_are_those_of_their_time() {
    let gpu = pollster::block_on(HeadlessGpu::new()).expect("a GPU");
    let (device, queue) = (&gpu.device, &gpu.queue);
    let film = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: 3,
            height: 2,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = film.create_view(&wgpu::TextureViewDescriptor::default());
    let begun = |colour| {
        let begun = UnitPicture::begun(device, queue, &film, |encoder| {
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(colour),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            Ok(())
        });
        begun.expect("it is begun")
    };
    let pictures = [wgpu::Color::RED, wgpu::Color::BLUE].map(begun);
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("the GPU comes to an end");
    for (coming, pixel) in pictures.iter().zip([[255, 0, 0, 255], [0, 0, 255, 255]]) {
        let picture = coming.take().expect("it is there").expect("it is whole");
        assert_eq!([picture.width(), picture.height()], [3, 2]);
        assert_eq!(picture.rgba(), pixel.repeat(6));
        assert!(!matches!(coming.take(), Some(Ok(_))), "it comes once");
    }
}
