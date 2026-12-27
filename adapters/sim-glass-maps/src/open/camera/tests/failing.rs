// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What becomes of a picture when the device cannot do its part.

use super::*;

/// Ground that this device can never take: a picture larger than any texture of it.
#[test]
fn ground_that_cannot_be_drawn_never_takes_the_symbols_away() {
    let [ground, _other] = OpenGround::drawn_by_blocking(|| {
        Ok(Fake(|_, views: &[MapView]| {
            let mut grounds: Vec<Ground> = views.iter().map(ground).collect();
            for ground in &mut grounds {
                ground.size = [1 << 20, 1];
                ground.rgba = vec![200; 4 << 20];
            }
            Ok(Drawn {
                grounds,
                failed: Vec::new(),
                progress: Progress::Whole,
            })
        }))
    });
    let mut cockpit = Cockpit::new(ground);
    let frame = frame(vec![from_above(looks(39.0, -75.0, 0.0))], ASIDE);
    parked_until(&mut cockpit, &frame, GroundState::Failed);
    let begun = Instant::now();
    // Past the time after which the camera tries it again.
    while begun.elapsed() < REST * 2 {
        let picture = cockpit.picture(&frame);
        assert_eq!(picture.grounds[0].1, GroundState::Failed);
        assert!(picture.again_after.is_some_and(|again| again <= REST));
        assert!(is(at(&picture, ASIDE), RED), "the symbols are there");
        assert!(is(at(&picture, RECT.centre()), BLACK), "and no ground");
        thread::sleep(Duration::from_millis(50));
    }
}

/// A texture that failed once is not kept: the same ground comes back with another.
#[test]
fn ground_comes_back_after_its_texture_failed() {
    let (ground, go_on) = held();
    let mut cockpit = Cockpit::new(ground);
    let frame = frame(vec![from_above(looks(39.0, -75.0, 0.0))], ASIDE);
    go_on.send(()).expect("the engine waits");
    parked_until(&mut cockpit, &frame, GroundState::Whole);
    // The device had no room for it, and what it gave is no texture.
    let scope = cockpit
        .gpu
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let none = texture(&cockpit.gpu.device, "none", [1 << 20, 1]);
    assert!(pollster::block_on(scope.pop()).is_some(), "it is too large");
    for (_, view) in &mut cockpit.camera.brought {
        *view = none.clone();
    }
    let picture = cockpit.picture(&frame);
    assert_eq!(picture.grounds[0].1, GroundState::Failed);
    assert!(is(at(&picture, ASIDE), RED));
    let picture = parked_until(&mut cockpit, &frame, GroundState::Whole);
    assert!(is(at(&picture, RECT.centre()), LAKE));
}

/// What a view keeps can be spoilt as well, as by a buffer that there was no memory for.
#[test]
fn symbols_come_back_after_the_view_was_spoilt() {
    let mut cockpit = Cockpit::new(OpenGround::none());
    let frame = frame(vec![from_above(looks(39.0, -75.0, 0.0))], ASIDE);
    let other = wgpu::DeviceDescriptor::default();
    let other = cockpit.gpu.adapter.request_device(&other);
    let (other, _queue) = pollster::block_on(other).expect("another device");
    let faces = Faces::load().expect("the faces read");
    // None of what belongs to another device can be used with this one.
    let spoilt = pollster::block_on(UnitView::new(&other, faces, SIZE));
    cockpit.camera.view = spoilt.expect("a view");
    // The second is taken too soon for another view, so the first has left a good one.
    for _ in 0..2 {
        let picture = cockpit.picture(&frame);
        assert!(is(at(&picture, ASIDE), RED));
    }
}

fn texture(device: &wgpu::Device, label: &str, [width, height]: [u32; 2]) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Puts a film into the camera that is wider than any texture of its device, so that no view of its
/// size can be had.
fn with_a_film_too_wide(cockpit: &mut Cockpit) {
    let device = &cockpit.gpu.device;
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    cockpit.camera.film = film(device, [1 << 20, 1]);
    assert!(pollster::block_on(scope.pop()).is_some(), "it is too wide");
}

#[test]
fn a_view_that_cannot_be_made_is_an_error_and_no_panic() {
    let mut cockpit = Cockpit::new(OpenGround::none());
    let frame = frame(vec![from_above(looks(39.0, -75.0, 0.0))], ASIDE);
    // As wgpu's own handler does, which a host has that names no other.
    let handler = |error| panic!("the host hears of {error}");
    cockpit.gpu.device.on_uncaptured_error(Arc::new(handler));
    let good = cockpit.camera.film.clone();
    with_a_film_too_wide(&mut cockpit);
    let refused = cockpit.try_picture(&frame, &[PLACE]);
    assert!(cockpit.camera.renewed_at.is_some(), "a view was tried");
    assert!(
        matches!(refused, Err(OpenMapError::View(GlassViewError::Device(_)))),
        "{refused:?}"
    );
    // The view that it had is still there, and good.
    cockpit.camera.film = good;
    let picture = cockpit.picture(&frame);
    assert!(is(at(&picture, ASIDE), RED));
}

#[test]
fn a_hundred_failed_pictures_make_only_a_few_views() {
    let mut cockpit = Cockpit::new(OpenGround::none());
    let frame = frame(vec![from_above(looks(39.0, -75.0, 0.0))], ASIDE);
    // Nothing can be drawn into it any more.
    cockpit.camera.film.destroy();
    let view = cockpit.camera.view.screen().clone();
    let begun = Instant::now();
    let mut renewed = Vec::new();
    for _ in 0..100 {
        assert!(cockpit.try_picture(&frame, &[PLACE]).is_err());
        renewed.extend(cockpit.camera.renewed_at);
    }
    let took = begun.elapsed();
    // Another view did not help, so the old one stays.
    assert_eq!(cockpit.camera.view.screen(), &view);
    renewed.dedup();
    let most = took.as_secs() as usize + 1;
    assert!(most < 50, "{took:?} is too long to tell");
    assert!((1..=most).contains(&renewed.len()), "{}", renewed.len());
    thread::sleep(REST);
    assert!(cockpit.try_picture(&frame, &[PLACE]).is_err());
    assert_ne!(cockpit.camera.renewed_at.as_ref(), renewed.last());
}
