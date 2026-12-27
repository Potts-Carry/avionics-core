// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A picture for a page: what has changed, in a few parts, each a PNG, packed side by side.
//!
//! A browser takes time for every part, every byte and every pixel. So the parts are few, and as small
//! as what has changed in them. In a part of a picture that builds on another, a pixel without colour
//! is as before.

use std::io::Error;
use std::num::NonZeroU64;

use cockpit_link::{FromDeck, Packet, Picture};
use png::{BitDepth, ColorType, Compression, Encoder, Filter};

/// The most that a part spans, pixels.
const PART: [u16; 2] = [512, 384];
/// So many threads pack at once.
const PACKERS: usize = 4;

/// Where a part is in the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    left: u16,
    top: u16,
    width: u16,
    height: u16,
}

impl Area {
    /// Its rows of the picture `rgba`, which is `across` pixels wide.
    fn rows(self, rgba: &[u8], across: u16) -> impl Iterator<Item = &[[u8; 4]]> {
        let (left, width) = (usize::from(self.left), usize::from(self.width));
        rgba.as_chunks::<4>()
            .0
            .chunks_exact(usize::from(across.max(1)))
            .skip(usize::from(self.top))
            .take(usize::from(self.height))
            .filter_map(move |row| row.get(left..)?.get(..width))
    }

    /// The smallest area in it with all that is different in `rgba` from `before`.
    fn changed(self, before: &[u8], rgba: &[u8], across: u16) -> Option<Self> {
        let rows = self.rows(before, across).zip(self.rows(rgba, across));
        let mut edges: Option<[usize; 4]> = None;
        for (row, (old, new)) in rows.enumerate().filter(|(_, (old, new))| old != new) {
            let differs = || old.iter().zip(new).map(|(old, new)| old != new);
            let first = differs().position(|is| is).unwrap_or(0);
            let last = differs().rposition(|is| is).unwrap_or(first);
            let [left, top, right, _] = edges.unwrap_or([first, row, last, row]);
            edges = Some([left.min(first), top, right.max(last), row]);
        }
        // They lie in this area, whose sides are of the same kind of number.
        let [left, top, right, bottom] = edges?.map(|edge| u16::try_from(edge).unwrap_or(u16::MAX));
        Some(Self {
            left: self.left.saturating_add(left),
            top: self.top.saturating_add(top),
            width: right.saturating_sub(left).saturating_add(1),
            height: bottom.saturating_sub(top).saturating_add(1),
        })
    }

    /// Its PNG, in which what is as in `before` has no colour. Without one all of it has its colour.
    fn png(self, before: Option<&[u8]>, rgba: &[u8], across: u16) -> Result<Vec<u8>, Error> {
        let mut colours = Vec::new();
        let kind = if let Some(before) = before {
            let rows = self.rows(before, across).zip(self.rows(rgba, across));
            for (old, new) in rows.flat_map(|(old, new)| old.iter().zip(new)) {
                let [red, green, blue, _] = *new;
                let sent = [red, green, blue, u8::MAX];
                colours.extend(if old == new { [0; 4] } else { sent });
            }
            ColorType::Rgba
        } else {
            for [red, green, blue, _] in self.rows(rgba, across).flatten() {
                colours.extend([red, green, blue]);
            }
            ColorType::Rgb
        };
        let mut file = Vec::new();
        let mut encoder = Encoder::new(&mut file, self.width.into(), self.height.into());
        encoder.set_color(kind);
        encoder.set_depth(BitDepth::Eight);
        encoder.set_compression(Compression::Fast);
        encoder.set_filter(Filter::Up);
        let mut writer = encoder.write_header().map_err(Error::other)?;
        writer.write_image_data(&colours).map_err(Error::other)?;
        writer.finish().map_err(Error::other)?;
        Ok(file)
    }
}

/// The areas of a picture of `size`.
fn areas([width, height]: [u16; 2]) -> impl Iterator<Item = Area> {
    let [across, down] = PART;
    (0..height).step_by(down.into()).flat_map(move |top| {
        (0..width).step_by(across.into()).map(move |left| Area {
            left,
            top,
            width: across.min(width.saturating_sub(left)),
            height: down.min(height.saturating_sub(top)),
        })
    })
}

/// The messages for the picture `number` of `size`: the fields of each part, and its PNG. If the page
/// has the picture `before`, only what is different is in them; there are none when nothing is.
pub(crate) fn messages(
    number: NonZeroU64,
    size: [u16; 2],
    before: Option<(NonZeroU64, &[u8])>,
    rgba: &[u8],
) -> Result<Vec<(Packet, Vec<u8>)>, Error> {
    let across = size[0];
    let before = before.filter(|(_, pixels)| pixels.len() == rgba.len());
    let under = before.map(|(_, pixels)| pixels);
    let changed: Vec<Area> = areas(size)
        .filter_map(|area| match under {
            Some(under) => area.changed(under, rgba, across),
            None => Some(area),
        })
        .collect();
    let share = changed.len().div_ceil(PACKERS).max(1);
    let pack = |areas: &[Area]| -> Result<Vec<Vec<u8>>, Error> {
        let files = areas.iter().map(|area| area.png(under, rgba, across));
        files.collect()
    };
    let files = std::thread::scope(|scope| {
        let packing: Vec<_> = changed
            .chunks(share)
            .map(|areas| scope.spawn(move || pack(areas)))
            .collect();
        let mut files = Vec::new();
        for packed in packing {
            let packed = packed.join();
            files.extend(packed.map_err(|_| Error::other("a part could not be packed"))??);
        }
        Ok::<_, Error>(files)
    })?;
    let builds_on = before.map(|(number, _)| number);
    let mut messages = Vec::new();
    for ((area, file), more) in changed.iter().zip(files).zip((0..changed.len()).rev()) {
        let more = u16::try_from(more).unwrap_or(u16::MAX);
        let at = ([area.left, area.top], [area.width, area.height]);
        let picture = Picture::part_of((number, builds_on), size, at, more)
            .and_then(|picture| picture.as_png(file.len()))
            .ok_or_else(|| Error::other("there is no such picture"))?;
        messages.push((FromDeck::Picture(picture).packet(), file));
    }
    Ok(messages)
}

#[cfg(test)]
mod tests;
