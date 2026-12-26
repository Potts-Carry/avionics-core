// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What stands before the pixels of a picture.

use core::num::NonZeroU64;

use crate::Fault;
use crate::bytes::{Fields, Packet};

/// The most pixels of a picture, across or down.
pub const LARGEST: u16 = 4_096;

/// The bytes of a picture before its pixels.
pub(crate) const PICTURE_FIELDS: usize = 31;
/// The most bytes that the pixels of a picture have.
const MOST_BYTES: usize = LARGEST as usize * LARGEST as usize * 4;
/// The bytes of a picture with the most pixels.
pub(crate) const LONGEST_PICTURE: usize = PICTURE_FIELDS + MOST_BYTES;

/// In what form pixels are sent. The cockpit says in its greeting which one it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// Rows from the top left, four bytes for each pixel: red, green, blue, and one that says
    /// nothing. All of them are opaque.
    Pixels,
    /// A PNG file, for the page of an instrument, which can draw nothing else. A pixel without
    /// colour is as in the picture before; every other is opaque.
    Png,
}

impl Form {
    pub(crate) const fn number(self) -> u8 {
        match self {
            Self::Pixels => 0,
            Self::Png => 1,
        }
    }

    pub(crate) fn read(fields: &mut Fields<'_>) -> Result<Self, Fault> {
        match fields.byte()? {
            0 => Ok(Self::Pixels),
            1 => Ok(Self::Png),
            _ => Err(Fault::Wrong("pixels cannot be sent in this form")),
        }
    }
}

/// A picture, or a part of one.
///
/// Parts with the same number belong together and are shown at once, when the last has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picture {
    number: NonZeroU64,
    builds_on: Option<NonZeroU64>,
    size: [u16; 2],
    at: [u16; 2],
    part: [u16; 2],
    more: u16,
    form: Form,
    bytes: usize,
}

impl Picture {
    /// All of a picture of `size` pixels, across and down, or none if there is no such size.
    #[must_use]
    pub fn whole(number: NonZeroU64, size: [u16; 2]) -> Option<Self> {
        Self::part_of((number, None), size, ([0, 0], size), 0)
    }

    /// A rectangle of the picture `number`, whose whole has `size` pixels. It begins at the first
    /// place from the top left and has the second as its size. `more` parts of it are still to come.
    ///
    /// What none of the parts covers is as in the picture that this one builds on, or black without
    /// one. A cockpit that does not have that picture asks for a whole one.
    ///
    /// None if the rectangle does not lie in the picture, or the older one has no lower number.
    #[must_use]
    pub fn part_of(
        (number, builds_on): (NonZeroU64, Option<NonZeroU64>),
        size: [u16; 2],
        (at, part): ([u16; 2], [u16; 2]),
        more: u16,
    ) -> Option<Self> {
        let lies_in = |(size, (at, part)): (u16, (u16, u16))| {
            let end = at.checked_add(part);
            (1..=LARGEST).contains(&size) && part > 0 && end.is_some_and(|end| end <= size)
        };
        let fits = size.into_iter().zip(at.into_iter().zip(part)).all(lies_in)
            && builds_on.is_none_or(|older| older < number);
        let [across, down] = part.map(usize::from);
        fits.then_some(Self {
            number,
            builds_on,
            size,
            at,
            part,
            more,
            form: Form::Pixels,
            bytes: across.saturating_mul(down).saturating_mul(4),
        })
    }

    /// The same, sent as a PNG file of so many bytes. None if no picture has as many.
    #[must_use]
    pub fn as_png(self, bytes: usize) -> Option<Self> {
        (1..=MOST_BYTES).contains(&bytes).then_some(Self {
            form: Form::Png,
            bytes,
            ..self
        })
    }

    /// Its number. Every other picture of a link has a higher one than those before.
    #[must_use]
    pub const fn number(&self) -> NonZeroU64 {
        self.number
    }

    /// The number of the picture in which it changes something, or none if it stands alone.
    #[must_use]
    pub const fn builds_on(&self) -> Option<NonZeroU64> {
        self.builds_on
    }

    /// The size of the whole, across and down.
    #[must_use]
    pub const fn size(&self) -> [u16; 2] {
        self.size
    }

    /// Where this part begins, from the top left.
    #[must_use]
    pub const fn at(&self) -> [u16; 2] {
        self.at
    }

    /// The size of this part, across and down.
    #[must_use]
    pub const fn part(&self) -> [u16; 2] {
        self.part
    }

    /// How many parts of the same picture are still to come.
    #[must_use]
    pub const fn more(&self) -> u16 {
        self.more
    }

    /// In what form its pixels are.
    #[must_use]
    pub const fn form(&self) -> Form {
        self.form
    }

    /// How many bytes its pixels have in this form.
    #[must_use]
    pub const fn bytes(&self) -> usize {
        self.bytes
    }

    pub(crate) fn body(&self) -> Packet {
        Packet::EMPTY
            .with(&self.number.get().to_le_bytes())
            .with(&self.builds_on.map_or(0, NonZeroU64::get).to_le_bytes())
            .with_pair(self.size)
            .with_pair(self.at)
            .with_pair(self.part)
            .with(&self.more.to_le_bytes())
            .with(&[self.form.number()])
    }

    /// Reads what stands before so many `bytes`.
    pub(crate) fn read(fields: &mut Fields<'_>, bytes: usize) -> Result<Self, Fault> {
        const NONE: Fault = Fault::Wrong("there is no such picture");
        let numbers = (read_number(fields)?, NonZeroU64::new(fields.u64()?));
        let (size, part) = (fields.pair()?, (fields.pair()?, fields.pair()?));
        let picture = Self::part_of(numbers, size, part, fields.u16()?).ok_or(NONE)?;
        match Form::read(fields)? {
            Form::Png => picture.as_png(bytes).ok_or(NONE),
            Form::Pixels if picture.bytes == bytes => Ok(picture),
            Form::Pixels => Err(Fault::Wrong(
                "a picture has more or fewer pixels than it says",
            )),
        }
    }
}

/// The number of a picture.
pub(crate) fn read_number(fields: &mut Fields<'_>) -> Result<NonZeroU64, Fault> {
    NonZeroU64::new(fields.u64()?).ok_or(Fault::Wrong("a picture has no number"))
}
