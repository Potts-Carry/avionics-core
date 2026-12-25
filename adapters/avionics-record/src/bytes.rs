// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whole numbers and texts in bytes.

use crate::error::RecordError;

const CUT: RecordError = RecordError::Damaged("something ends too early");

/// Takes a body apart.
#[derive(Debug)]
pub(crate) struct Parts<'a>(pub &'a [u8]);

impl<'a> Parts<'a> {
    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], RecordError> {
        let (piece, rest) = self.0.split_first_chunk::<N>().ok_or(CUT)?;
        self.0 = rest;
        Ok(*piece)
    }

    pub(crate) fn byte(&mut self) -> Result<u8, RecordError> {
        let [byte] = self.array()?;
        Ok(byte)
    }

    pub(crate) fn two(&mut self) -> Result<u16, RecordError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    pub(crate) fn four(&mut self) -> Result<u32, RecordError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub(crate) fn eight(&mut self) -> Result<u64, RecordError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    pub(crate) fn text(&mut self) -> Result<String, RecordError> {
        let length = self.two()?;
        let (text, rest) = self.0.split_at_checked(length.into()).ok_or(CUT)?;
        self.0 = rest;
        let text = std::str::from_utf8(text);
        let text = text.map_err(|_| RecordError::Damaged("a text is none"))?;
        Ok(text.to_owned())
    }

    /// All that is left.
    pub(crate) const fn rest(&mut self) -> &'a [u8] {
        let rest = self.0;
        self.0 = &[];
        rest
    }

    /// Nothing may be left.
    pub(crate) const fn end(&self) -> Result<(), RecordError> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(RecordError::Damaged("a block is longer than what is in it"))
        }
    }
}

/// Writes a text after its length.
pub(crate) fn put_text(out: &mut Vec<u8>, text: &str) -> Result<(), RecordError> {
    let too_long = |_| RecordError::Unfit("a text is too long".to_owned());
    let length = u16::try_from(text.len()).map_err(too_long)?;
    out.extend(length.to_le_bytes());
    out.extend(text.as_bytes());
    Ok(())
}
