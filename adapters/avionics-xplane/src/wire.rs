// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The datagrams that X-Plane takes and sends, as its own `Exchanging Data with X-Plane`
//! describes them. Numbers are little-endian, which is X-Plane's own order on every computer
//! it runs on today.

/// Bytes of the path in a request.
const ASKED: usize = 400;
/// Bytes of the path in what is written.
const WRITTEN: usize = 500;
/// Bytes before the first value, and of a value with its number.
const HEAD: usize = 5;
const PAIR: usize = 8;

/// Asks for the dataref `path` so many times a second, to come as number `index`. None at all
/// ends it.
pub(crate) fn ask(path: &str, index: usize, per_s: u32) -> Vec<u8> {
    let mut datagram = b"RREF\0".to_vec();
    datagram.extend(per_s.to_le_bytes());
    datagram.extend(u32::try_from(index).unwrap_or(u32::MAX).to_le_bytes());
    pad(&mut datagram, path, ASKED);
    datagram
}

/// Gives the dataref `path` a `value`.
pub(crate) fn write(path: &str, value: f32) -> Vec<u8> {
    let mut datagram = b"DREF\0".to_vec();
    datagram.extend(value.to_le_bytes());
    pad(&mut datagram, path, WRITTEN);
    datagram
}

/// Runs the `command`. This datagram is not filled up to a length, unlike the others.
pub(crate) fn command(command: &str) -> Vec<u8> {
    let mut datagram = b"CMND\0".to_vec();
    datagram.extend(command.as_bytes());
    datagram.push(0);
    datagram
}

fn pad(datagram: &mut Vec<u8>, path: &str, length: usize) {
    let end = datagram.len() + length;
    datagram.extend(path.as_bytes());
    datagram.resize(end, 0);
}

/// The numbers and values in a datagram of datarefs, if it is one. X-Plane writes a comma
/// after the four letters, where its description has a zero.
pub(crate) fn values(datagram: &[u8]) -> Option<impl Iterator<Item = (usize, f32)>> {
    let (pairs, rest) = datagram.get(HEAD..)?.as_chunks::<PAIR>();
    if !datagram.starts_with(b"RREF") || pairs.is_empty() || !rest.is_empty() {
        return None;
    }
    let pair = |[a, b, c, d, value @ ..]: &[u8; PAIR]| {
        let index = u32::from_le_bytes([*a, *b, *c, *d]);
        let index = usize::try_from(index).ok()?;
        Some((index, f32::from_le_bytes(*value)))
    };
    Some(pairs.iter().filter_map(pair))
}
