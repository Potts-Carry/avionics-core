// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Pictures on the CPU: they are what the screen shows, and none has a map in it.

use sim_glass::{Chart, ChartFromAbove, MapDetail, MapProjection, TopDownView};

use super::*;

/// Its rows are no multiple of the 256 bytes the GPU copies by.
const SIZE: [u32; 2] = [100, 60];

fn through_the_windscreen() -> MapContent {
    MapContent::Conformal(ConformalView {
        lat_deg: 0.0,
        lon_deg: 0.0,
        height_msl_m: 0.0,
        heading_true_deg: 0.0,
        pitch_deg: 0.0,
        bank_deg: 0.0,
        pixels_per_degree: 1.0,
        boresight: [16.0, 32.0],
    })
}

fn from_above() -> [MapContent; 2] {
    let projection = MapProjection {
        lat_deg: 0.0,
        lon_deg: 0.0,
        zoom: 5.0,
        up_true_deg: 0.0,
        rect: Rect::new(0.0, 0.0, 50.0, 60.0),
    };
    [
        MapContent::TopDown(TopDownView {
            projection,
            detail: MapDetail::default(),
        }),
        MapContent::Chart(ChartFromAbove {
            projection,
            chart: Chart::Terminal,
            night: false,
        }),
    ]
}

fn frame(sheets: [Sheet; 2]) -> UnitFrame {
    UnitFrame {
        size: SIZE,
        brightness: 0.5,
        sheets,
    }
}

fn scenes() -> Sheet {
    Sheet {
        maps: Vec::new(),
        scenes: vec![slot(SIZE, |c| {
            c.fill(Rect::new(0.0, 0.0, 100.0, 60.0), Theme::GREEN);
            c.fill(Rect::new(70.0, 0.0, 30.0, 20.0), Theme::RED);
        })],
    }
}

fn gpu_and_camera() -> (HeadlessGpu, UnitCamera) {
    pollster::block_on(async {
        let gpu = HeadlessGpu::new().await.expect("a GPU");
        let faces = Faces::load().expect("the faces read");
        let camera = UnitCamera::new(&gpu.device, faces, SIZE).await;
        (gpu, camera.expect("a camera"))
    })
}

#[test]
fn a_picture_is_what_the_screen_shows() {
    let frame = frame([scenes(), Sheet::default()]);
    let (gpu, mut camera) = gpu_and_camera();
    let taken = camera
        .picture(&gpu.device, &gpu.queue, &frame)
        .expect("a picture");
    assert_eq!([taken.width(), taken.height()], SIZE);
    let faces = Faces::load().expect("the faces read");
    let view = pollster::block_on(UnitView::new(&gpu.device, faces, SIZE));
    let mut view = view.expect("a view");
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    view.encode(&gpu.device, &gpu.queue, &mut encoder, &frame, &[])
        .expect("the frame draws");
    gpu.queue.submit([encoder.finish()]);
    let shown = readback::rgba(&gpu, view.screen(), SIZE);
    assert_eq!(taken.rgba().len(), 100 * 60 * 4);
    let [green, red] = [[10, 40], [85, 10]].map(|[x, y]| pixel(taken.rgba(), 100, x, y));
    assert!(green[1] > 60 && green[0] < green[1], "{green:?}");
    assert!(red[0] > 60 && red[1] < red[0], "{red:?}");
    assert!(taken.rgba() == shown, "it is not what the screen shows");
    assert_eq!(taken.clone().into_rgba(), shown);
}

/// Every way a map comes into a frame: on either sheet, with each content, and where nothing
/// of it would be seen.
#[test]
fn a_frame_with_a_map_gives_no_picture() {
    let seen = Rect::new(0.0, 0.0, 50.0, 60.0);
    let beside = Rect::new(500.0, 0.0, 50.0, 60.0);
    let (gpu, mut camera) = gpu_and_camera();
    let [top_down, chart] = from_above();
    for content in [top_down, chart, through_the_windscreen()] {
        for (on, rect) in [(0, seen), (1, seen), (0, beside), (1, beside)] {
            let mut frame = frame([scenes(), scenes()]);
            frame.sheets[on].maps.push(MapView {
                id: "ground".to_owned(),
                rect,
                content,
            });
            for brightness in [1.0, 0.0] {
                frame.brightness = brightness;
                let refused = camera.picture(&gpu.device, &gpu.queue, &frame);
                assert!(
                    matches!(&refused, Err(GlassViewError::MapInPicture { id }) if id == "ground"),
                    "sheet {on}, {rect:?}, {content:?}"
                );
            }
        }
    }
}
