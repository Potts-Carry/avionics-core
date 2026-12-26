// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What stands before every message.

use crate::bytes::{Fields, Packet};
use crate::picture::{LONGEST_PICTURE, PICTURE_FIELDS};
use crate::{Fault, cockpit, deck};

/// The bytes of a head: the kind, a mark, and four bytes for the length of the body.
pub const HEAD: usize = 6;
/// The longest body without the pixels of a picture.
pub const LONGEST_BODY: usize = 256;

/// The bit of the mark that says that the message matters. The others mean nothing yet.
const MATTERS: u8 = 1;

/// One of the two ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The deck, which sends the pictures.
    Deck,
    /// The cockpit, which shows them.
    Cockpit,
}

/// What stands before a message. It has been checked, so there can be room for what follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Head {
    pub(crate) kind: u8,
    fields: usize,
    rest: usize,
}

impl Head {
    /// Reads the head of a message that `from` sent.
    ///
    /// # Errors
    ///
    /// When the message is too long, or is not known here and matters.
    pub fn read(bytes: [u8; HEAD], from: End) -> Result<Self, Fault> {
        let mut fields = Fields(&bytes);
        let [kind, mark] = fields.array()?;
        let length = fields.u32()?;
        let too_long = Fault::TooLong { kind, length };
        let body = usize::try_from(length).map_err(|_| too_long)?;
        let known = match from {
            End::Deck => deck::is_kind(kind),
            End::Cockpit => cockpit::is_kind(kind),
        };
        if !known && mark & MATTERS != 0 {
            return Err(Fault::Unknown { kind });
        }
        let pixels = from == End::Deck && kind == deck::PICTURE;
        let (longest, fields) = match (known, pixels) {
            (true, false) => (LONGEST_BODY, body),
            (true, true) => (LONGEST_PICTURE, body.min(PICTURE_FIELDS)),
            (false, _) => (LONGEST_PICTURE, 0),
        };
        if body > longest {
            return Err(too_long);
        }
        Ok(Self {
            kind,
            fields,
            rest: body.saturating_sub(fields),
        })
    }

    /// How many bytes follow that say what the message is, [`LONGEST_BODY`] at most. They are what
    /// [`FromDeck::read`](crate::FromDeck::read) and
    /// [`FromCockpit::read`](crate::FromCockpit::read) take.
    #[must_use]
    pub const fn fields(&self) -> usize {
        self.fields
    }

    /// How many bytes come after those: the pixels of a picture, or all of a message that is not
    /// known here and is passed over.
    #[must_use]
    pub const fn rest(&self) -> usize {
        self.rest
    }

    /// A message of `kind` with `body`, before which its head is set. `more` bytes will follow it.
    pub(crate) fn before(kind: u8, matters: bool, body: &Packet, more: usize) -> Packet {
        let body = body.as_bytes();
        // The longest picture has less than 2^27 bytes.
        let length = u32::try_from(body.len().saturating_add(more)).unwrap_or(u32::MAX);
        Packet::EMPTY
            .with(&[kind, if matters { MATTERS } else { 0 }])
            .with(&length.to_le_bytes())
            .with(body)
    }
}
