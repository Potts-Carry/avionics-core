// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What of a picture is sent: only what has changed since the one before, if the cockpit has that.

#[cfg(test)]
mod tests;

use std::num::NonZeroU64;

use cockpit_link::{FromDeck, Picture};

/// So many rows are looked at together. Each such band is sent as wide as what has changed in it.
const BAND: u16 = 16;
/// The bytes of a pixel.
const PIXEL: usize = 4;

/// Where a rectangle begins, from the top left, and its size.
type Part = ([u16; 2], [u16; 2]);

/// The messages for the picture `number` of `size` with its pixels `now`, or none if it has to be sent
/// whole. The cockpit has the picture `older` with the pixels `before`.
pub(super) fn message(
    (number, now): (NonZeroU64, &[u8]),
    (older, before): (NonZeroU64, &[u8]),
    size: [u16; 2],
) -> Option<Vec<u8>> {
    if before.len() != now.len() {
        return None;
    }
    let mut parts = changed(before, now, size);
    if parts.is_empty() {
        // A picture has at least one part, also if it is as the one before.
        parts.push(([0, 0], [1, 1]));
    }
    let row = usize::from(size[0]) * PIXEL;
    let bytes = |(_, part): &Part| part.map(usize::from).iter().product::<usize>() * PIXEL;
    let all: usize = parts.iter().map(bytes).sum();
    if all >= now.len() {
        return None;
    }
    let mut message = Vec::with_capacity(all);
    let mut more = u16::try_from(parts.len()).ok()?;
    for part in parts {
        more = more.checked_sub(1)?;
        let picture = Picture::part_of((number, Some(older)), size, part, more)?;
        message.extend_from_slice(FromDeck::Picture(picture).packet().as_bytes());
        let ([left, top], [width, height]) = part;
        let [left, top, width, height] = [left, top, width, height].map(usize::from);
        for line in now.chunks_exact(row).skip(top).take(height) {
            message.extend_from_slice(line.get(left * PIXEL..(left + width) * PIXEL)?);
        }
    }
    Some(message)
}

/// The rectangles outside of which `now` is as `before`.
fn changed(before: &[u8], now: &[u8], [width, _]: [u16; 2]) -> Vec<Part> {
    let row = usize::from(width) * PIXEL;
    let band = row * usize::from(BAND);
    let mut parts: Vec<Part> = Vec::new();
    let bands = before.chunks(band).zip(now.chunks(band));
    for (top, (before, now)) in (0_u16..).step_by(usize::from(BAND)).zip(bands) {
        let rows = before.chunks_exact(row).zip(now.chunks_exact(row));
        // The first pixel that has changed, and the one after the last.
        let mut across: Option<(u16, u16)> = None;
        let mut down: Option<(u16, u16)> = None;
        for (at, (before, now)) in (top..).zip(rows) {
            let Some((from, to)) = changed_in_row(before, now) else {
                continue;
            };
            across =
                Some(across.map_or((from, to), |(left, right)| (left.min(from), right.max(to))));
            down = Some((down.map_or(at, |(first, _)| first), at.saturating_add(1)));
        }
        let Some(((left, right), (first, end))) = across.zip(down) else {
            continue;
        };
        parts.push((
            [left, first],
            [right.saturating_sub(left), end.saturating_sub(first)],
        ));
    }
    parts
}

/// The first pixel of a row that has changed, and the one after the last.
fn changed_in_row(before: &[u8], now: &[u8]) -> Option<(u16, u16)> {
    // Most rows are as they were, and this is by far the fastest way to see it.
    if before == now {
        return None;
    }
    let differs = |(before, now): (&[u8; PIXEL], &[u8; PIXEL])| before != now;
    let (before, now) = (before.as_chunks().0, now.as_chunks().0);
    let mut pixels = before.iter().zip(now);
    let first = pixels.clone().position(differs)?;
    let last = pixels.rposition(differs)?;
    Some((
        u16::try_from(first).ok()?,
        u16::try_from(last).ok()?.checked_add(1)?,
    ))
}
