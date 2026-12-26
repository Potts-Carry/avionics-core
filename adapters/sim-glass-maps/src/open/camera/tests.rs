// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Pictures with open ground: what they show, what they refuse, and that they never wait.

use std::{sync::mpsc, thread};

use sim_glass::{
    Chart, ChartFromAbove, ConformalView, Keep, LayerId, MapDetail, MapProjection, Point, Rect,
    Rgba8, SceneSlot, Sheet, TopDownView, pt,
};
use sim_glass_view::UnitCamera;
use sim_render::HeadlessGpu;

use super::*;
use crate::open::{
    Corner,
    painter::{
        Drawn, Lost,
        tests::{Fake, until},
    },
};

const SIZE: [u32; 2] = [400, 300];
/// The map, with room round it.
const RECT: Rect = Rect::new(20.0, 20.0, 360.0, 260.0);
const LAND: [u8; 3] = [0, 120, 0];
const LAKE: [u8; 3] = [0, 0, 200];
const RED: [u8; 3] = [255, 0, 0];
const BLACK: [u8; 3] = [0; 3];
/// Side of the lake, pixels.
const LAKE_PX: f32 = 30.0;
const PLACE: CreditPlace<'_> = CreditPlace {
    id: "map",
    seen: RECT,
    corner: Corner::LowerLeft,
};
/// Where a symbol is in no one's way.
const ASIDE: Point = Point { x: 60.0, y: 60.0 };

fn looks(lat_deg: f64, lon_deg: f64, up_true_deg: f64) -> MapProjection {
    MapProjection {
        lat_deg,
        lon_deg,
        zoom: 9.0,
        up_true_deg,
        rect: RECT,
    }
}

fn from_above(projection: MapProjection) -> MapView {
    MapView {
        id: "map".to_owned(),
        rect: RECT,
        content: MapContent::TopDown(TopDownView {
            projection,
            detail: MapDetail::default(),
        }),
    }
}

/// A frame with `maps` and a red symbol about `symbol`.
fn frame(maps: Vec<MapView>, symbol: Point) -> UnitFrame {
    let faces = Faces::load().expect("the faces read");
    let scene = CanvasBuffers::new(faces).scene(|canvas| {
        canvas.layer(LayerId::Background);
        let red = Rgba8::rgb(255, 0, 0);
        canvas.fill(Rect::centred(symbol, 6.0, 6.0), red);
    });
    let [w, h] = SIZE.map(|side| side as f32);
    let symbols = SceneSlot {
        rect: Rect::new(0.0, 0.0, w, h),
        scene: scene.expect("the scene fits"),
        keep: Keep::Always,
    };
    let sheet = Sheet {
        maps,
        scenes: vec![symbols],
    };
    UnitFrame {
        size: SIZE,
        brightness: 1.0,
        sheets: [sheet, Sheet::default()],
    }
}

/// Land all over what `view` shows and 24 pixels round it, with a lake about its middle.
fn ground(view: &MapView) -> Ground {
    let MapContent::TopDown(content) = view.content else {
        panic!("a map from above");
    };
    let rect = view.rect.inset(-24.0);
    let size = [rect.w as u32, rect.h as u32];
    let lake = Rect::centred(view.rect.centre(), LAKE_PX, LAKE_PX);
    let pixels = (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| [x, y]));
    let rgba = pixels.flat_map(|[x, y]| {
        let at = pt(rect.x + x as f32 + 0.5, rect.y + y as f32 + 0.5);
        let [r, g, b] = if lake.contains(at) { LAKE } else { LAND };
        [r, g, b, 255]
    });
    Ground {
        id: view.id.clone(),
        view: content,
        rect,
        size,
        rgba: rgba.collect(),
    }
}

/// Ground that is drawn once for each message, and those messages.
fn held() -> (OpenGround, mpsc::Sender<()>) {
    let over = || Lost("the test is over".to_owned());
    let (go_on, held) = mpsc::channel::<()>();
    let mut held = Some(held);
    let [display, _other] = OpenGround::drawn_by_blocking(move || {
        let held = held.take().ok_or_else(over)?;
        Ok(Fake(move |_, views: &[MapView]| {
            held.recv().map_err(|_| over())?;
            Ok(Drawn {
                grounds: views.iter().map(ground).collect(),
                failed: Vec::new(),
                progress: Progress::Whole,
            })
        }))
    });
    (display, go_on)
}

struct Cockpit {
    gpu: HeadlessGpu,
    camera: OpenMapCamera,
}

impl Cockpit {
    fn new(ground: OpenGround) -> Self {
        let gpu = pollster::block_on(HeadlessGpu::new()).expect("a GPU");
        let faces = Faces::load().expect("the faces read");
        let camera = OpenMapCamera::new(&gpu.device, faces, SIZE, ground);
        let camera = pollster::block_on(camera).expect("a camera");
        Self { gpu, camera }
    }

    fn try_picture(
        &mut self,
        frame: &UnitFrame,
        places: &[CreditPlace<'_>],
    ) -> Result<OpenPicture, OpenMapError> {
        let at = (&self.gpu.device, &self.gpu.queue);
        self.camera.picture_blocking(at, frame, places)
    }

    fn picture(&mut self, frame: &UnitFrame) -> OpenPicture {
        self.try_picture(frame, &[PLACE]).expect("a picture")
    }

    /// Takes pictures of `frame` until the map shows ground.
    fn on_ground(&mut self, frame: &UnitFrame) -> OpenPicture {
        let mut last = None;
        until("ground", || {
            let picture = self.picture(frame);
            let there = picture.grounds[0].1 != GroundState::Absent;
            last = Some(picture);
            there
        });
        last.expect("a picture")
    }
}

fn at(picture: &OpenPicture, point: Point) -> [u8; 3] {
    let start = (point.y as usize * SIZE[0] as usize + point.x as usize) * 4;
    let rgba = picture.picture.rgba();
    [rgba[start], rgba[start + 1], rgba[start + 2]]
}

fn is(colour: [u8; 3], wanted: [u8; 3]) -> bool {
    let mut pairs = colour.into_iter().zip(wanted);
    pairs.all(|(a, b)| a.abs_diff(b) <= 3)
}

#[test]
fn symbols_go_on_while_a_map_is_held_up() {
    let (ground, _go_on) = held();
    let mut cockpit = Cockpit::new(ground);
    for step in 0..10_u8 {
        // The aircraft flies on, and its symbols with it.
        let symbol = pt(60.0 + 20.0 * f32::from(step), 100.0);
        let map = from_above(looks(39.0 + f64::from(step) / 100.0, -75.0, 0.0));
        let picture = cockpit.picture(&frame(vec![map], symbol));
        assert!(is(at(&picture, symbol), RED), "step {step}");
        assert_eq!(picture.grounds[0].1, GroundState::Absent);
        assert!(is(at(&picture, pt(200.0, 200.0)), BLACK), "no ground yet");
        assert!(picture.again_after.is_some());
    }
}

#[test]
fn old_ground_lies_under_the_symbols_of_now() {
    let (ground, go_on) = held();
    let mut cockpit = Cockpit::new(ground);
    let lake = [39.0, -75.0];
    let then = looks(lake[0], lake[1], 0.0);
    go_on.send(()).expect("the engine waits");
    let first = cockpit.on_ground(&frame(vec![from_above(then)], ASIDE));
    assert!(is(at(&first, RECT.centre()), LAKE));
    // The next picture of the ground is held up, while the aircraft flies on and turns.
    for now in [
        looks(39.03, -75.02, 0.0),
        looks(39.03, -75.02, 30.0),
        looks(39.05, -74.95, 200.0),
    ] {
        let there = now.project(lake[0], lake[1]);
        let picture = cockpit.picture(&frame(vec![from_above(now)], there));
        assert!(is(at(&picture, there), RED), "the symbol is there");
        let (sin, cos) = 0.4_f32.sin_cos();
        let beside = |away: f32| at(&picture, pt(there.x + away * cos, there.y + away * sin));
        for away in [-10.0, 10.0] {
            assert!(is(beside(away), LAKE), "{now:?}: {:?}", beside(away));
        }
        for away in [-30.0, 30.0] {
            assert!(is(beside(away), LAND), "{now:?}: {:?}", beside(away));
        }
        assert_eq!(picture.grounds[0].1, GroundState::Coming);
    }
}

#[test]
fn what_old_ground_does_not_show_is_black() {
    let (ground, go_on) = held();
    let mut cockpit = Cockpit::new(ground);
    go_on.send(()).expect("the engine waits");
    let here = from_above(looks(39.0, -75.0, 0.0));
    cockpit.on_ground(&frame(vec![here.clone()], ASIDE));
    // On the other side of the world.
    let far = from_above(looks(-20.0, 130.0, 0.0));
    let picture = cockpit.picture(&frame(vec![far], ASIDE));
    assert!(is(at(&picture, ASIDE), RED));
    assert!(is(at(&picture, RECT.centre()), BLACK));
    // Ground that shows other things than the deck asks for is no ground either.
    let mut other = here;
    if let MapContent::TopDown(view) = &mut other.content {
        view.detail.topography = !view.detail.topography;
    }
    let picture = cockpit.picture(&frame(vec![other], ASIDE));
    assert_eq!(picture.grounds[0].1, GroundState::Absent);
    assert!(is(at(&picture, RECT.centre()), BLACK));
}

#[test]
fn ground_has_its_credit_over_the_symbols_or_is_not_shown() {
    let (ground, go_on) = held();
    let mut cockpit = Cockpit::new(ground);
    go_on.send(()).expect("the engine waits");
    // A symbol in the corner of the credit.
    let corner = pt(RECT.x + 3.5, RECT.bottom() - 3.5);
    let frame = frame(vec![from_above(looks(39.0, -75.0, 0.0))], corner);
    let picture = cockpit.on_ground(&frame);
    let below = at(&picture, corner);
    assert!(!is(below, RED), "the plate covers the symbol: {below:?}");
    let bright = |picture: &OpenPicture| {
        let low = (RECT.bottom() - 40.0) as usize * SIZE[0] as usize * 4;
        let pixels = picture.picture.rgba()[low..].chunks(4);
        let white = pixels.filter(|pixel| pixel[..3].iter().all(|part| *part > 180));
        white.count()
    };
    assert!(bright(&picture) > 100, "{} white pixels", bright(&picture));
    let narrow = CreditPlace {
        seen: Rect::new(RECT.x, RECT.y, 60.0, RECT.h),
        ..PLACE
    };
    for places in [&[][..], &[narrow]] {
        let picture = cockpit.try_picture(&frame, places).expect("a picture");
        assert_eq!(picture.grounds[0].1, GroundState::NoCredit);
        assert!(is(at(&picture, RECT.centre()), BLACK));
        assert!(is(at(&picture, corner), RED), "the symbols are there");
        assert_eq!(bright(&picture), 0, "nobody is credited for nothing");
    }
}

/// Takes pictures of a parked aircraft's `frame` until its map says `wanted`. Whatever becomes of
/// the ground, every one of them has the symbols.
fn parked_until(cockpit: &mut Cockpit, frame: &UnitFrame, wanted: GroundState) -> OpenPicture {
    let begun = Instant::now();
    loop {
        let picture = cockpit.picture(frame);
        assert!(is(at(&picture, ASIDE), RED), "{:?}", picture.grounds);
        if picture.grounds[0].1 == wanted {
            return picture;
        }
        assert!(begun.elapsed() < Duration::from_secs(20), "{wanted:?}");
        let again = picture.again_after.expect("there is more to come");
        thread::sleep(again.min(Duration::from_millis(100)));
    }
}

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
    let picture = cockpit.picture(&frame);
    assert!(is(at(&picture, ASIDE), RED));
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

#[test]
fn a_projection_that_is_not_a_number_shows_no_ground() {
    let (ground, go_on) = held();
    let mut cockpit = Cockpit::new(ground);
    go_on.send(()).expect("the engine waits");
    let here = looks(39.0, -75.0, 0.0);
    parked_until(
        &mut cockpit,
        &frame(vec![from_above(here)], ASIDE),
        GroundState::Whole,
    );
    for nowhere in [
        looks(f64::NAN, -75.0, 0.0),
        looks(39.0, f64::NAN, 0.0),
        looks(39.0, -75.0, f64::NAN),
        MapProjection {
            zoom: f64::NAN,
            ..here
        },
    ] {
        let picture = cockpit.picture(&frame(vec![from_above(nowhere)], ASIDE));
        assert_eq!(picture.grounds[0].1, GroundState::Absent, "{nowhere:?}");
        assert!(is(at(&picture, RECT.centre()), BLACK), "{nowhere:?}");
        assert!(is(at(&picture, ASIDE), RED));
    }
}

/// A published chart, and the ground ahead.
fn not_open() -> [MapView; 2] {
    let chart = MapContent::Chart(ChartFromAbove {
        projection: looks(39.0, -75.0, 0.0),
        chart: Chart::Terminal,
        night: false,
    });
    let ahead = MapContent::Conformal(ConformalView {
        lat_deg: 0.0,
        lon_deg: 0.0,
        height_msl_m: 0.0,
        heading_true_deg: 0.0,
        pitch_deg: 0.0,
        bank_deg: 0.0,
        pixels_per_degree: 1.0,
        boresight: [16.0, 32.0],
    });
    [chart, ahead].map(|content| MapView {
        id: "other".to_owned(),
        rect: RECT,
        content,
    })
}

#[test]
fn a_frame_with_any_other_map_is_refused_by_both_cameras() {
    let mut cockpit = Cockpit::new(OpenGround::none());
    let faces = Faces::load().expect("the faces read");
    let old = pollster::block_on(UnitCamera::new(&cockpit.gpu.device, faces, SIZE));
    let mut old = old.expect("a camera");
    let open = from_above(looks(39.0, -75.0, 0.0));
    for other in not_open() {
        let mut above = frame(vec![open.clone()], ASIDE);
        above.sheets[1].maps.push(other.clone());
        for refused in [
            frame(vec![other.clone()], ASIDE),
            frame(vec![open.clone(), other], ASIDE),
            above,
        ] {
            let answer = cockpit.try_picture(&refused, &[PLACE]);
            assert!(
                matches!(&answer, Err(OpenMapError::NotOpen { id }) if id == "other"),
                "{answer:?}"
            );
            let (device, queue) = (&cockpit.gpu.device, &cockpit.gpu.queue);
            assert!(old.picture(device, queue, &refused).is_err());
        }
    }
    // The old one goes on refusing open ground too.
    let (device, queue) = (&cockpit.gpu.device, &cockpit.gpu.queue);
    let open = frame(vec![open], ASIDE);
    assert!(old.picture(device, queue, &open).is_err());
}

#[test]
fn a_program_without_ground_has_its_symbols() {
    let mut cockpit = Cockpit::new(OpenGround::none());
    let map = from_above(looks(39.0, -75.0, 0.0));
    let picture = cockpit.picture(&frame(vec![map], ASIDE));
    assert_eq!(picture.grounds, [("map".to_owned(), GroundState::Absent)]);
    assert_eq!(picture.again_after, None);
    assert!(is(at(&picture, ASIDE), RED));
    assert!(is(at(&picture, RECT.centre()), BLACK));
}
