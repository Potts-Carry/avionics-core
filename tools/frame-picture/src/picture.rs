// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Writes pictures as PNG files.
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use png::{BitDepth, ColorType, Encoder, SrgbRenderingIntent};
use sim_glass_view::UnitPicture;

use crate::error::Error;

/// The name a picture has until all of them are there.
#[must_use]
pub fn unfinished(out: &Path) -> PathBuf {
    let mut name = out.as_os_str().to_owned();
    name.push(".part");
    name.into()
}

/// Deletes the file if it is there.
pub fn remove_blocking(path: &Path) -> Result<(), Error> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(Error::io(path)(error)),
        _ => Ok(()),
    }
}

/// Writes `picture` to `path`: eight bits each of red, green, blue and alpha, marked as sRGB.
pub fn write_blocking(picture: &UnitPicture, path: &Path) -> Result<(), Error> {
    let png = |source| Error::Png {
        path: path.to_owned(),
        source,
    };
    let mut file = BufWriter::new(File::create(path).map_err(Error::io(path))?);
    let mut encoder = Encoder::new(&mut file, picture.width(), picture.height());
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    encoder.set_source_srgb(SrgbRenderingIntent::Perceptual);
    let mut writer = encoder.write_header().map_err(png)?;
    writer.write_image_data(picture.rgba()).map_err(png)?;
    writer.finish().map_err(png)?;
    file.flush().map_err(Error::io(path))
}
