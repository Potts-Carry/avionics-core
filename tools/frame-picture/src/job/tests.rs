// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;

use sim_glass::{
    CanvasBuffers, ConformalView, Keep, MapContent, MapView, Rect, SceneSlot, Sheet, Theme,
};
use tempfile::TempDir;

use super::*;

const SIZE: [u32; 2] = [100, 60];

fn frame(colour: sim_glass::Rgba8) -> UnitFrame {
    let faces = Faces::load().expect("the faces read");
    let whole = Rect::new(0.0, 0.0, 100.0, 60.0);
    let scene = CanvasBuffers::new(faces)
        .scene(|c| {
            c.fill(whole, colour);
            c.fill(Rect::new(70.0, 0.0, 30.0, 20.0), Theme::RED);
        })
        .expect("the scene fits");
    let slot = SceneSlot {
        rect: whole,
        scene,
        keep: Keep::Always,
    };
    let sheet = Sheet {
        maps: Vec::new(),
        scenes: vec![slot],
    };
    UnitFrame {
        size: SIZE,
        brightness: 0.7,
        sheets: [sheet, Sheet::default()],
    }
}

fn bytes(frame: &UnitFrame) -> Vec<u8> {
    postcard::to_stdvec(frame).expect("a frame is written")
}

fn device() -> Result<HeadlessGpu, RenderError> {
    pollster::block_on(HeadlessGpu::new())
}

/// The file is refused before a device is needed.
fn no_device() -> Result<HeadlessGpu, RenderError> {
    panic!("no device is asked for")
}

/// A folder with frames `0`, `1` and so on, and the call that draws them.
struct Call {
    folder: TempDir,
    jobs: Vec<Job>,
}

impl Call {
    fn new(frames: &[(&[u8], [u32; 2])]) -> Self {
        let folder = tempfile::tempdir().expect("a folder");
        let job = |(at, (bytes, size)): (usize, &(&[u8], [u32; 2]))| {
            let path = |end: &str| folder.path().join(format!("{at}.{end}"));
            fs::write(path("frame"), bytes).expect("a frame is written");
            Job {
                size: *size,
                out: path("png"),
                frame: path("frame"),
            }
        };
        let jobs = frames.iter().enumerate().map(job).collect();
        Self { folder, jobs }
    }

    fn run(
        &self,
        gpu: impl FnOnce() -> Result<HeadlessGpu, RenderError>,
    ) -> (Result<(), Error>, String) {
        let mut said = Vec::new();
        let done = run_blocking(&self.jobs, gpu, &mut said);
        (done, String::from_utf8(said).expect("text"))
    }

    /// Everything in the folder but the frames.
    fn made(&self) -> Vec<PathBuf> {
        let all = fs::read_dir(self.folder.path()).expect("the folder reads");
        let mut made: Vec<_> = all.map(|entry| entry.expect("an entry").path()).collect();
        made.retain(|path| path.extension().is_none_or(|end| end != "frame"));
        made.sort();
        made
    }

    /// Fails with old pictures there, and leaves neither these nor new ones.
    fn refused(&self, gpu: impl FnOnce() -> Result<HeadlessGpu, RenderError>) -> Error {
        for job in &self.jobs {
            fs::write(&job.out, "of an earlier call").expect("an old picture");
        }
        let error = self.run(gpu).0.expect_err("it is refused");
        assert_eq!(self.made(), Vec::<PathBuf>::new());
        error
    }
}

/// The pixels of a PNG that says it is sRGB.
fn pixels(path: &Path) -> ([u32; 2], Vec<u8>) {
    let file = BufReader::new(File::open(path).expect("the picture is there"));
    let mut reader = png::Decoder::new(file).read_info().expect("a PNG");
    assert!(reader.info().srgb.is_some());
    let kind = (reader.info().color_type, reader.info().bit_depth);
    assert_eq!(kind, (png::ColorType::Rgba, png::BitDepth::Eight));
    let size = [reader.info().width, reader.info().height];
    let mut rgba = vec![0; reader.output_buffer_size().expect("a size")];
    reader.next_frame(&mut rgba).expect("the pixels read");
    (size, rgba)
}

#[test]
fn a_written_frame_becomes_the_picture_that_the_camera_gives() {
    let frames = [Theme::GREEN, Theme::WHITE, Theme::GREEN].map(frame);
    let sizes = [SIZE, SIZE, [50, 30]];
    let written = frames.each_ref().map(bytes);
    let call = Call::new(&[0, 1, 2].map(|at| (&*written[at], sizes[at])));
    let (done, said) = call.run(device);
    done.expect("three pictures");
    let outs: Vec<_> = call.jobs.iter().map(|job| job.out.clone()).collect();
    assert_eq!(call.made(), outs, "nothing unfinished is left");

    let gpu = device().expect("a GPU");
    let info = gpu.adapter.get_info();
    assert!(said.contains(&info.name), "{said}");
    assert!(said.contains(&format!("{:?}", info.backend)), "{said}");
    let faces = Faces::load().expect("the faces read");
    for ((frame, size), out) in frames.iter().zip(sizes).zip(&outs) {
        let camera = pollster::block_on(UnitCamera::new(&gpu.device, faces, size));
        let direct = camera
            .expect("a camera")
            .picture(&gpu.device, &gpu.queue, frame)
            .expect("a picture");
        let (written, rgba) = pixels(out);
        assert_eq!(written, size);
        assert!(rgba == direct.rgba(), "{} differs", out.display());
        assert!(rgba.iter().any(|&value| value != 0));
    }
}

#[test]
fn a_frame_with_a_map_is_refused_by_its_name_and_the_others_with_it() {
    let good = frame(Theme::GREEN);
    let mut with_map = good.clone();
    with_map.sheets[1].maps.push(MapView {
        id: "inset".to_owned(),
        rect: Rect::new(0.0, 0.0, 50.0, 60.0),
        content: MapContent::Conformal(ConformalView {
            lat_deg: 0.0,
            lon_deg: 0.0,
            height_msl_m: 0.0,
            heading_true_deg: 0.0,
            pitch_deg: 0.0,
            bank_deg: 0.0,
            pixels_per_degree: 1.0,
            boresight: [25.0, 30.0],
        }),
    });
    let call = Call::new(&[(&bytes(&good), SIZE), (&bytes(&with_map), SIZE)]);
    let error = call.refused(device);
    assert!(
        matches!(&error, Error::Draw { path, source } if *path == call.jobs[1].frame
            && matches!(&**source, GlassViewError::MapInPicture { id } if id == "inset")),
        "{error:?}"
    );
}

#[test]
fn a_file_that_goes_on_after_its_frame_is_refused() {
    let mut long = bytes(&frame(Theme::GREEN));
    long.extend([0, 0]);
    let error = Call::new(&[(&long, SIZE)]).refused(no_device);
    assert!(
        matches!(error, Error::Leftover { count: 2, .. }),
        "{error:?}"
    );
}

#[test]
fn a_file_that_is_cut_off_is_refused() {
    let whole = bytes(&frame(Theme::GREEN));
    for cut in [0, 1, whole.len() / 2, whole.len() - 1] {
        let error = Call::new(&[(&whole[..cut], SIZE)]).refused(no_device);
        assert!(matches!(error, Error::NoFrame { .. }), "{cut}: {error:?}");
    }
}

#[test]
fn without_a_graphics_device_it_fails_and_says_so() {
    let call = Call::new(&[(&bytes(&frame(Theme::GREEN)), SIZE)]);
    let none = || {
        Err(RenderError::Device {
            message: "none here".to_owned(),
        })
    };
    let error = call.refused(none);
    assert!(matches!(error, Error::NoDevice(_)), "{error:?}");
    assert_eq!(error.to_string(), "no graphics device to draw with");
}
