// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the deck sends.
//!
//! Its kinds have the numbers 1 to 63. Kept free for what is not written yet, all of it marked as
//! mattering: 7 to 9 for the forces and servos on the axes of the controls (claimed, moved, let go),
//! 10 and 11 for a sound (begun, with which one, when and how loud; stopped).

use core::num::NonZeroU64;

use avionics_base::memory::List;

use crate::bytes::{Fields, Packet};
use crate::picture::read_number;
use crate::{Fault, Head, Picture, Reason};

/// The most textures that are lent at a time.
pub const MOST_TEXTURES: usize = 4;

pub(crate) const PICTURE: u8 = 1;
const SAME: u8 = 2;
const PAUSED: u8 = 3;
const DARK: u8 = 4;
const OFFER: u8 = 5;
const READY: u8 = 6;
/// The same in both directions.
pub(crate) const CLOSING: u8 = 127;

pub(crate) const fn is_kind(kind: u8) -> bool {
    matches!(kind, PICTURE..=READY | CLOSING)
}

/// A texture on the graphics processor that another program can open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Texture {
    /// How many bytes of memory it has.
    pub bytes: u64,
    /// The handle of the memory, in the process of the deck.
    pub memory: u64,
    /// The handle of the semaphore that says who may use it.
    pub semaphore: u64,
}

/// Textures for the pictures to come, of the size that the cockpit asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The process that the handles belong to.
    pub process: u32,
    /// One to [`MOST_TEXTURES`] of them.
    pub textures: List<Texture, MOST_TEXTURES>,
}

/// A message of the deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FromDeck {
    /// A picture, whose pixels follow.
    Picture(Picture),
    /// The picture of this number is still what the unit has to show. It is said only when the unit
    /// has been stepped since.
    Same(NonZeroU64),
    /// The simulator is paused, so the unit is not stepped, and the picture of this number stays.
    Paused(NonZeroU64),
    /// There is nothing to show.
    Dark,
    /// Textures for the pictures to come.
    Offer(Offer),
    /// A picture is finished in a texture that was offered.
    Ready {
        /// Which one, from 0 in the order of the offer.
        texture: u8,
        /// The number of the picture.
        number: NonZeroU64,
    },
    /// The deck closes the link.
    Closing(Reason),
}

impl FromDeck {
    /// The message. After that of a picture come its pixels.
    #[must_use]
    pub fn packet(&self) -> Packet {
        let empty = Packet::EMPTY;
        let numbered = |number: &NonZeroU64| empty.with(&number.get().to_le_bytes());
        let (kind, body, more) = match self {
            Self::Picture(picture) => (PICTURE, picture.body(), picture.bytes()),
            Self::Same(number) => (SAME, numbered(number), 0),
            Self::Paused(number) => (PAUSED, numbered(number), 0),
            Self::Dark => (DARK, empty, 0),
            Self::Offer(offer) => (OFFER, offer.body(), 0),
            Self::Ready { texture, number } => (READY, numbered(number).with(&[*texture]), 0),
            Self::Closing(reason) => (CLOSING, empty.with(&[reason.number()]), 0),
        };
        Head::before(kind, true, &body, more)
    }

    /// Reads the fields of a message whose head has been read. None if it is not known here and is
    /// passed over.
    ///
    /// # Errors
    ///
    /// When it says what cannot be.
    pub fn read(head: &Head, fields: &[u8]) -> Result<Option<Self>, Fault> {
        let mut fields = Fields(fields);
        Ok(Some(match head.kind {
            PICTURE => Self::Picture(Picture::read(&mut fields, head.rest())?),
            SAME => Self::Same(read_number(&mut fields)?),
            PAUSED => Self::Paused(read_number(&mut fields)?),
            DARK => Self::Dark,
            OFFER => Self::Offer(Offer::read(&mut fields)?),
            READY => Self::Ready {
                number: read_number(&mut fields)?,
                texture: read_texture(&mut fields)?,
            },
            CLOSING => Self::Closing(Reason::of(fields.byte()?)),
            _ => return Ok(None),
        }))
    }
}

impl Offer {
    fn body(&self) -> Packet {
        // There are 4 at most.
        let count = u8::try_from(self.textures.len()).unwrap_or(u8::MAX);
        let mut body = Packet::EMPTY
            .with(&self.process.to_le_bytes())
            .with(&[count]);
        for texture in self.textures.iter() {
            for number in [texture.bytes, texture.memory, texture.semaphore] {
                body = body.with(&number.to_le_bytes());
            }
        }
        body
    }

    fn read(fields: &mut Fields<'_>) -> Result<Self, Fault> {
        const COUNT: Fault = Fault::Wrong("no such number of textures can be offered");
        let process = fields.u32()?;
        let mut textures = List::new();
        for _ in 0..fields.byte()? {
            let texture = Texture {
                bytes: fields.u64()?,
                memory: fields.u64()?,
                semaphore: fields.u64()?,
            };
            textures.push(texture).map_err(|_| COUNT)?;
        }
        if textures.is_empty() {
            return Err(COUNT);
        }
        Ok(Self { process, textures })
    }
}

/// Which texture of an offer.
pub(crate) fn read_texture(fields: &mut Fields<'_>) -> Result<u8, Fault> {
    let texture = fields.byte()?;
    (usize::from(texture) < MOST_TEXTURES)
        .then_some(texture)
        .ok_or(Fault::Wrong("there is no such texture"))
}
