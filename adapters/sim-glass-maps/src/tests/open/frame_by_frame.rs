// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Pictures over maps that are drawn for the very frame, with the ground ahead.

use sim_glass::{Chart, ChartFromAbove, ConformalView, MapContent};
use sim_glass_view::UnitPicture;

use super::*;
use crate::{
    Begun, CollectedPicture, DrawnFor, OpenMapError, OpenMaps,
    tests::{ahead, host},
};

/// Half of the frame's 1280 pixels across: a picture is smaller than its frame here.
const FILM: [u32; 2] = [640, 400];
const PLACES: [CreditPlace<'_>; 2] = [
    CreditPlace {
        id: "ahead",
        seen: RECT,
        corner: Corner::LowerLeft,
    },
    PLACE,
];

pub(super) fn from_the_cockpit(pitch_deg: f64) -> MapView {
    let view = ConformalView {
        lat_deg: 39.68,
        lon_deg: -75.61,
        height_msl_m: 500.0,
        heading_true_deg: 20.0,
        pitch_deg,
        bank_deg: 0.0,
        pixels_per_degree: 10.0,
        boresight: [200.0, 150.0],
    };
    ahead(RECT, view)
}

/// A display with maps on its own device.
pub(super) struct Cockpit {
    pub(super) gpu: HeadlessGpu,
    pub(super) maps: OpenMaps,
    pub(super) camera: OpenMapCamera,
    now: Duration,
}

impl Cockpit {
    /// Over the server named `name`, and the line to it.
    pub(super) fn new(
        name: &'static str,
        servers: &'static [&'static str],
        is_cut: bool,
    ) -> (Self, Line) {
        let (world, line) = lake_world(name, is_cut);
        let gpu = gpu();
        let supply = Supply::of(line.clone(), servers, world.sources(), None);
        let maps = OpenMaps::over_blocking(host(&gpu), supply).expect("maps");
        let faces = Faces::load().expect("the faces read");
        let camera = OpenMapCamera::new(&gpu.device, faces, FILM, OpenGround::none());
        let camera = pollster::block_on(camera).expect("a camera");
        let now = Duration::ZERO;
        let cockpit = Self {
            gpu,
            maps,
            camera,
            now,
        };
        (cockpit, line)
    }

    /// Draws the maps of `frame` for pictures, a quarter of a second after the last time.
    pub(super) fn draw(&mut self, frame: &UnitFrame) {
        self.now += Duration::from_millis(250);
        let scale = self.camera.scale(frame).expect("an area");
        let drawn = self.maps.draw(DrawnFor::Picture, self.now, frame, scale);
        drawn.expect("the maps are drawn");
        finish_frame(&self.gpu, self.maps.drawn(DrawnFor::Picture));
    }

    fn draw_until_whole(&mut self, frame: &UnitFrame) {
        let begun = Instant::now();
        while !self
            .maps
            .shows_ground_from(DrawnFor::Picture, 39.68, -75.61)
            || !self.maps.settled(DrawnFor::Picture)
        {
            assert!(begun.elapsed() < PATIENCE, "the ground does not come");
            self.draw(frame);
        }
    }

    pub(super) fn begin(&mut self, number: u64, frame: &UnitFrame) -> Result<Begun, OpenMapError> {
        let at = (&self.gpu.device, &self.gpu.queue);
        self.camera.begin(at, number, frame, &self.maps, &PLACES)
    }

    pub(super) fn collect(&mut self) -> CollectedPicture {
        let begun = Instant::now();
        loop {
            if let Some(collected) = self.camera.collect() {
                return collected;
            }
            assert!(begun.elapsed() < PATIENCE, "the picture does not come");
            thread::sleep(Duration::from_millis(1));
        }
    }

    /// The picture of `frame` over the maps that are drawn.
    fn picture(&mut self, frame: &UnitFrame) -> UnitPicture {
        let begun = self.begin(0, frame).expect("a picture");
        assert_eq!(begun, Begun::Coming);
        self.collect().picture.expect("it is there")
    }
}

fn pixel(rgba: &[u8], width: usize, [x, y]: [usize; 2]) -> [u8; 3] {
    let start = (y * width + x) * 4;
    [rgba[start], rgba[start + 1], rgba[start + 2]]
}

/// The first row from above in which the middle column of `picture` is land.
fn horizon(picture: &UnitPicture) -> usize {
    let rows = 0..RECT.h as usize / 2;
    let is_land = |y: &usize| {
        let [_, g, b] = pixel(picture.rgba(), FILM[0] as usize, [100, *y]);
        g > b
    };
    rows.into_iter().find(is_land).expect("there is land")
}

#[test]
fn the_ground_ahead_is_in_the_picture_as_it_was_drawn_for_the_frame() {
    let (mut cockpit, _) = Cockpit::new("ahead0", &["https://ahead0.test/"], false);
    let level = frame_of(vec![from_the_cockpit(0.0)]);
    cockpit.draw_until_whole(&level);
    let begun = cockpit.begin(7, &level).expect("a picture");
    assert_eq!(begun, Begun::Coming);
    let collected = cockpit.collect();
    assert_eq!(collected.number, 7);
    assert_eq!(
        collected.grounds,
        [("ahead".to_owned(), GroundState::Whole)]
    );
    let picture = collected.picture.expect("it is there");
    let drawn = cockpit.maps.drawn(DrawnFor::Picture);
    let map = drawn.read_rgba_blocking("ahead").expect("it is drawn");
    let map = map.expect("it can be read");
    // The credit is in the lower left corner.
    for at in [[20, 20], [100, 70], [180, 20], [100, 100], [180, 140]] {
        let (shown, asked) = (
            pixel(picture.rgba(), 640, at),
            pixel(&map, RECT.w as usize / 2, at),
        );
        let alike = shown.iter().zip(asked).all(|(a, b)| a.abs_diff(b) < 4);
        assert!(alike, "{shown:?} for {asked:?} at {at:?}");
    }
    // Nose up by five degrees, of ten pixels each, half as many in the picture.
    let up = frame_of(vec![from_the_cockpit(5.0)]);
    let refused = cockpit.begin(8, &up);
    let is_named = |id: &str| id == "ahead";
    assert!(matches!(refused, Err(OpenMapError::NotDrawn { id }) if is_named(&id)));
    cockpit.draw(&up);
    let lower = horizon(&cockpit.picture(&up)) - horizon(&picture);
    assert!((22..=28).contains(&lower), "{lower} pixels lower");
}

#[test]
fn the_ground_ahead_without_a_network_is_known_not_to_be_whole() {
    let (mut cockpit, line) = Cockpit::new("ahead1", &["https://ahead1.test/"], true);
    let whole = |cockpit: &Cockpit| {
        let maps = &cockpit.maps;
        maps.shows_ground_from(DrawnFor::Picture, 39.68, -75.61)
    };
    assert!(!whole(&cockpit), "before anything is drawn");
    let frame = frame_of(vec![from_the_cockpit(0.0)]);
    // Longer than any patience with tiles that are late.
    for _ in 0..200 {
        cockpit.draw(&frame);
        assert!(!whole(&cockpit), "after {:?}", cockpit.now);
    }
    assert!(!line.asked.lock().expect("no panic").is_empty());
    let begun = cockpit.begin(1, &frame).expect("a picture");
    assert_eq!(begun, Begun::Coming);
    let [(_, state)] = &cockpit.collect().grounds[..] else {
        panic!("one map");
    };
    assert_ne!(*state, GroundState::Whole);
}

#[test]
fn three_pictures_are_on_their_way_at_most_and_keep_their_numbers() {
    let (mut cockpit, _) = Cockpit::new("ahead2", &["https://ahead2.test/"], false);
    let frame = frame_of(vec![above(RECT, looks(), nothing_but(true, false))]);
    cockpit.draw(&frame);
    for number in [40, 7, 1_000] {
        let begun = cockpit.begin(number, &frame).expect("a picture");
        assert_eq!(begun, Begun::Coming);
    }
    assert_eq!(cockpit.begin(9, &frame).expect("no error"), Begun::Full);
    let numbers = [(); 3].map(|()| cockpit.collect().number);
    assert_eq!(numbers, [40, 7, 1_000]);
    assert!(cockpit.camera.collect().is_none());
    for number in 0..3 {
        let begun = cockpit.begin(number, &frame).expect("a picture");
        assert_eq!(begun, Begun::Coming);
    }
    cockpit.camera.discard();
    let through = cockpit.gpu.device.poll(wgpu::PollType::wait_indefinitely());
    through.expect("the GPU comes to an end");
    assert!(cockpit.camera.collect().is_none(), "they are given up");
    let begun = cockpit.begin(12, &frame).expect("a picture");
    assert_eq!(begun, Begun::Coming);
    assert_eq!(cockpit.collect().number, 12);
}

/// A camera takes the window's maps if they are the same, and no others have to be drawn.
#[test]
fn a_window_and_a_picture_of_one_size_have_one_set_of_maps() {
    let (mut cockpit, _) = Cockpit::new("ahead3", &["https://ahead3.test/"], false);
    let frame = frame_of(vec![above(RECT, looks(), nothing_but(true, false))]);
    let now = Duration::from_secs(1);
    let mut draw = |scale| {
        let drawn = cockpit.maps.draw(DrawnFor::Window, now, &frame, scale);
        drawn.expect("the maps are drawn");
        let at = (&cockpit.gpu.device, &cockpit.gpu.queue);
        cockpit.camera.begin(at, 1, &frame, &cockpit.maps, &PLACES)
    };
    let refused = draw(1.0);
    assert!(
        matches!(refused, Err(OpenMapError::NotDrawn { .. })),
        "{refused:?}"
    );
    assert_eq!(draw(0.5).expect("a picture"), Begun::Coming);
    assert!(cockpit.maps.pictures(DrawnFor::Picture).is_empty());
}

#[test]
fn a_chart_another_device_and_a_missing_credit_are_refused_by_name() {
    let (mut cockpit, _) = Cockpit::new("ahead4", &["https://ahead4.test/"], false);
    let chart = MapView {
        id: "chart".to_owned(),
        rect: RECT,
        content: MapContent::Chart(ChartFromAbove {
            projection: looks(),
            chart: Chart::Terminal,
            night: false,
        }),
    };
    let with_chart = frame_of(vec![from_the_cockpit(0.0), chart]);
    cockpit.draw(&with_chart);
    let refused = cockpit.begin(1, &with_chart);
    assert!(matches!(refused, Err(OpenMapError::NotOpen { id }) if id == "chart"));
    let frame = frame_of(vec![
        from_the_cockpit(0.0),
        above(RECT, looks(), nothing_but(true, false)),
    ]);
    cockpit.draw(&frame);
    let other = gpu();
    let at = (&other.device, &other.queue);
    let refused = cockpit.camera.begin(at, 1, &frame, &cockpit.maps, &PLACES);
    assert!(matches!(refused, Err(OpenMapError::OtherDevice)));
    let at = (&cockpit.gpu.device, &cockpit.gpu.queue);
    let [ahead_only, _] = PLACES.map(|place| [place]);
    let begun = cockpit
        .camera
        .begin(at, 2, &frame, &cockpit.maps, &ahead_only);
    assert_eq!(begun.expect("a picture"), Begun::Coming);
    let refused = cockpit.camera.begin(at, 3, &frame, &cockpit.maps, &[PLACE]);
    let no_credit = |id: &str, why| id == "ahead" && why == GroundState::NoCredit;
    assert!(matches!(refused, Err(OpenMapError::NoGroundAhead { id, why }) if no_credit(&id, why)));
    let collected = cockpit.collect();
    assert_eq!(collected.number, 2);
    let above = collected.grounds.iter().find(|(id, _)| id == "above");
    assert_eq!(above.expect("it is told").1, GroundState::NoCredit);
}
