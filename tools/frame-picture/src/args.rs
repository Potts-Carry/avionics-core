// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The command line.
use std::path::{Path, PathBuf};

use crate::error::Error;

/// One line that names every argument.
pub const USAGE: &str = "usage: frame-picture (--size WIDTHxHEIGHT --out PICTURE.png FRAME)..., one group for each frame";

/// One frame and the picture of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// The picture's width and height, pixels.
    pub size: [u32; 2],
    /// The picture.
    pub out: PathBuf,
    /// The frame.
    pub frame: PathBuf,
}

fn usage(what: impl std::fmt::Display) -> Error {
    Error::Usage(format!("{what}\n{USAGE}"))
}

fn is_png(path: &Path) -> bool {
    path.extension()
        .is_some_and(|end| end.eq_ignore_ascii_case("png"))
}

fn size(text: &str) -> Option<[u32; 2]> {
    let (width, height) = text.split_once('x')?;
    let size = [width.parse().ok()?, height.parse().ok()?];
    (!size.contains(&0)).then_some(size)
}

/// Reads the arguments after the program name.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Vec<Job>, Error> {
    let mut args = args.into_iter();
    let mut jobs: Vec<Job> = Vec::new();
    let (mut asked, mut out) = (None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--size" if asked.is_none() => {
                let text = args.next().unwrap_or_default();
                let read = size(&text);
                asked = Some(read.ok_or_else(|| usage(format!("`{text}` is no size")))?);
            }
            "--out" if out.is_none() => {
                let path = PathBuf::from(args.next().unwrap_or_default());
                // So a picture never takes the place of a frame.
                if !is_png(&path) {
                    return Err(usage(format!("`{}` is no name of a PNG", path.display())));
                }
                out = Some(path);
            }
            _ if arg.is_empty() || arg.starts_with("--") => {
                return Err(usage(format!("`{arg}` has no place here")));
            }
            _ => {
                let (Some(size), Some(out)) = (asked.take(), out.take()) else {
                    return Err(usage(format!("{arg} needs --size and --out before it")));
                };
                let frame = PathBuf::from(arg);
                if is_png(&frame) {
                    return Err(usage(format!("{} is a picture", frame.display())));
                }
                if jobs.iter().any(|job| job.out == out) {
                    return Err(usage(format!("{} is asked for twice", out.display())));
                }
                jobs.push(Job { size, out, frame });
            }
        }
    }
    if jobs.is_empty() || asked.is_some() || out.is_some() {
        return Err(usage("a frame is missing"));
    }
    Ok(jobs)
}

#[cfg(test)]
mod tests;
