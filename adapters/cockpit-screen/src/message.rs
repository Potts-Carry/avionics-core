// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Messages from a stream.

use std::io::{Error, ErrorKind, Read};

use cockpit_link::{End, Fault, HEAD, Head, LONGEST_BODY, OPENING, Opening};

use crate::CockpitError;

/// Room for the fields of a message.
pub(crate) type Body = [u8; LONGEST_BODY];

/// Waits for the next message that `sender` sends, and reads its fields.
pub(crate) fn next<'a>(
    from: &mut impl Read,
    sender: End,
    into: &'a mut Body,
) -> Result<(Head, &'a [u8]), CockpitError> {
    let mut head = [0; HEAD];
    from.read_exact(&mut head)?;
    let head = Head::read(head, sender)?;
    Ok((head, filled(from, head.fields(), into)?))
}

/// Reads the beginning of a greeting.
pub(crate) fn opening(from: &mut impl Read) -> Result<Opening, CockpitError> {
    let mut opening = [0; OPENING];
    from.read_exact(&mut opening)?;
    Ok(Opening::read(opening)?)
}

/// Reads the first `length` bytes of the room.
pub(crate) fn filled<'a>(
    from: &mut impl Read,
    length: usize,
    into: &'a mut Body,
) -> Result<&'a [u8], CockpitError> {
    let room = into.get_mut(..length);
    let room = room.ok_or(Fault::Wrong("a message has no room"))?;
    from.read_exact(room)?;
    Ok(room)
}

/// Reads so many `bytes` that nobody needs.
pub(crate) fn pass_over(from: &mut impl Read, bytes: usize) -> std::io::Result<()> {
    let bytes = bytes as u64;
    if std::io::copy(&mut from.take(bytes), &mut std::io::sink())? < bytes {
        return Err(Error::from(ErrorKind::UnexpectedEof));
    }
    Ok(())
}
