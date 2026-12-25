// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! One whole call: every frame drawn, or no picture.
use std::fs;
use std::io::Write;
use std::path::Path;

use sim_glass::{Faces, UnitFrame};
use sim_glass_view::{GlassViewError, UnitCamera};
use sim_render::{HeadlessGpu, RenderError};

use crate::args::Job;
use crate::error::Error;
use crate::picture::{remove_blocking, unfinished, write_blocking};

/// Reads a frame that is the whole of the file at `path`.
fn frame_blocking(path: &Path) -> Result<UnitFrame, Error> {
    let bytes = fs::read(path).map_err(Error::io(path))?;
    let (frame, rest) = postcard::take_from_bytes(&bytes).map_err(|source| Error::NoFrame {
        path: path.to_owned(),
        source,
    })?;
    if rest.is_empty() {
        Ok(frame)
    } else {
        Err(Error::Leftover {
            path: path.to_owned(),
            count: rest.len(),
        })
    }
}

/// Draws every frame on the device that `gpu` gives, and says to `said` which one it is. What
/// has the name of a picture is deleted first, and the pictures get their names when all of
/// them are drawn, so after a failure none is there, not even an old one.
pub fn run_blocking(
    jobs: &[Job],
    gpu: impl FnOnce() -> Result<HeadlessGpu, RenderError>,
    said: &mut impl Write,
) -> Result<(), Error> {
    clear_blocking(jobs)?;
    let done = draw_blocking(jobs, gpu, said).and_then(|()| {
        jobs.iter().try_for_each(|job| {
            fs::rename(unfinished(&job.out), &job.out).map_err(Error::io(&job.out))
        })
    });
    if done.is_err() {
        // What stopped the call is what has to be told.
        clear_blocking(jobs).ok();
    }
    done
}

fn clear_blocking(jobs: &[Job]) -> Result<(), Error> {
    jobs.iter().try_for_each(|job| {
        remove_blocking(&job.out)?;
        remove_blocking(&unfinished(&job.out))
    })
}

fn draw_blocking(
    jobs: &[Job],
    gpu: impl FnOnce() -> Result<HeadlessGpu, RenderError>,
    said: &mut impl Write,
) -> Result<(), Error> {
    // Files that are no frames are told of without a device too.
    let frames = jobs.iter().map(|job| frame_blocking(&job.frame));
    let frames = frames.collect::<Result<Vec<_>, _>>()?;
    let gpu = gpu().map_err(|source| Error::NoDevice(source.into()))?;
    let name = gpu.adapter.get_info().name;
    writeln!(said, "frame-picture: {name} ({:?})", gpu.backend)
        .map_err(Error::io("standard output"))?;
    let faces = Faces::load().map_err(|error| Error::Faces(error.to_string()))?;
    let mut camera: Option<([u32; 2], UnitCamera)> = None;
    for (job, frame) in jobs.iter().zip(&frames) {
        let draw = |source: GlassViewError| Error::Draw {
            path: job.frame.clone(),
            source: source.into(),
        };
        let mut ready = match camera.take() {
            Some((size, ready)) if size == job.size => ready,
            _ => pollster::block_on(UnitCamera::new(&gpu.device, faces, job.size)).map_err(draw)?,
        };
        let picture = ready.picture(&gpu.device, &gpu.queue, frame);
        // The device's own error says more than what comes of it.
        gpu.check_device().map_err(|source| Error::Device {
            path: job.frame.clone(),
            source: source.into(),
        })?;
        write_blocking(&picture.map_err(draw)?, &unfinished(&job.out))?;
        camera = Some((job.size, ready));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
