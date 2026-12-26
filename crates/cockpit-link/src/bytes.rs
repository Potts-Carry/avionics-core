// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Fields written into bytes and read from them.

use avionics_base::memory::Name;

use crate::{Fault, HEAD, LONGEST_BODY, Label};

/// The longest message without the pixels of a picture.
const ROOM: usize = HEAD + LONGEST_BODY;

/// A message or a greeting, ready to be sent. The pixels of a picture follow after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packet {
    bytes: [u8; ROOM],
    len: usize,
}

impl Packet {
    pub(crate) const EMPTY: Self = Self {
        bytes: [0; ROOM],
        len: 0,
    };

    /// Its bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.bytes.get(..self.len).unwrap_or_default()
    }

    /// The same with `more` behind it. All that is ever written has a fixed greatest size, and a
    /// test writes the longest of each.
    pub(crate) fn with(mut self, more: &[u8]) -> Self {
        let end = self.len.saturating_add(more.len());
        let room = self.bytes.get_mut(self.len..end);
        debug_assert!(room.is_some(), "a message has no room");
        if let Some(room) = room {
            room.copy_from_slice(more);
            self.len = end;
        }
        self
    }

    /// The same with two sides or places behind it, across first.
    pub(crate) fn with_pair(self, [across, down]: [u16; 2]) -> Self {
        self.with(&across.to_le_bytes()).with(&down.to_le_bytes())
    }

    /// The same with a text behind it, its length first.
    pub(crate) fn with_label(self, label: &Label) -> Self {
        // It has 32 bytes at most.
        let len = u8::try_from(label.len()).unwrap_or(u8::MAX);
        self.with(&[len]).with(label.as_bytes())
    }
}

/// What is left to read. Fields that a later version has added stay unread at the end.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fields<'a>(pub(crate) &'a [u8]);

impl Fields<'_> {
    const SHORT: Fault = Fault::Wrong("a message ends too soon");

    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], Fault> {
        let (first, rest) = self.0.split_first_chunk::<N>().ok_or(Self::SHORT)?;
        self.0 = rest;
        Ok(*first)
    }

    pub(crate) fn byte(&mut self) -> Result<u8, Fault> {
        self.array().map(u8::from_le_bytes)
    }

    pub(crate) fn u16(&mut self) -> Result<u16, Fault> {
        self.array().map(u16::from_le_bytes)
    }

    pub(crate) fn u32(&mut self) -> Result<u32, Fault> {
        self.array().map(u32::from_le_bytes)
    }

    pub(crate) fn u64(&mut self) -> Result<u64, Fault> {
        self.array().map(u64::from_le_bytes)
    }

    /// Two sides or places, across first.
    pub(crate) fn pair(&mut self) -> Result<[u16; 2], Fault> {
        Ok([self.u16()?, self.u16()?])
    }

    /// 0 or 1.
    pub(crate) fn flag(&mut self) -> Result<bool, Fault> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Fault::Wrong("a flag is neither 0 nor 1")),
        }
    }

    pub(crate) fn number(&mut self) -> Result<f32, Fault> {
        let number = self.array().map(f32::from_le_bytes)?;
        number
            .is_finite()
            .then_some(number)
            .ok_or(Fault::Wrong("a number is not finite"))
    }

    pub(crate) fn label(&mut self) -> Result<Label, Fault> {
        let len = usize::from(self.byte()?);
        let (text, rest) = self.0.split_at_checked(len).ok_or(Self::SHORT)?;
        self.0 = rest;
        let text = core::str::from_utf8(text).map_err(|_| Fault::Wrong("a name is no text"))?;
        Name::new(text).map_err(|_| Fault::Wrong("a name is too long"))
    }
}
