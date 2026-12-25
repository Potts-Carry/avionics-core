// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A name of a fixed greatest length.

use core::cmp::Ordering;
use core::fmt::{self, Write};
use core::hash::{Hash, Hasher};
use core::ops::Deref;

use serde::de::{Deserialize, Deserializer, Error, Visitor};
use serde::ser::{Serialize, Serializer};

use super::Full;

/// Text of up to `N` bytes. Longer text is refused and never cut: half an identifier may be
/// that of another place.
#[derive(Clone, Copy)]
pub struct Name<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> Name<N> {
    /// No text.
    pub const EMPTY: Self = Self {
        bytes: [0; N],
        len: 0,
    };

    /// The whole of `text`.
    pub fn new(text: &str) -> Result<Self, Full> {
        Self::written(format_args!("{text}"))
    }

    /// The whole of what `format_args!` gives. There is no way to write into a name that is
    /// there already: text is written piece by piece, and the first ones would stay when a
    /// later one does not fit.
    pub fn written(text: fmt::Arguments<'_>) -> Result<Self, Full> {
        let mut begun = Begun(Self::EMPTY);
        begun.write_fmt(text).map_err(|_| Full)?;
        Ok(begun.0)
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        let bytes = self.bytes.get(..self.len).unwrap_or_default();
        // Only whole pieces of text are put in, so it is always text.
        core::str::from_utf8(bytes).unwrap_or_default()
    }
}

/// A name that is being written. Nobody sees it before all of it is there.
struct Begun<const N: usize>(Name<N>);

impl<const N: usize> Write for Begun<N> {
    fn write_str(&mut self, piece: &str) -> fmt::Result {
        let Name { bytes, len } = &mut self.0;
        let end = len.checked_add(piece.len()).ok_or(fmt::Error)?;
        let room = bytes.get_mut(*len..end).ok_or(fmt::Error)?;
        room.copy_from_slice(piece.as_bytes());
        *len = end;
        Ok(())
    }
}

impl<const N: usize> Default for Name<N> {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl<const N: usize> Deref for Name<N> {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl<const N: usize> fmt::Display for Name<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self)
    }
}

impl<const N: usize> fmt::Debug for Name<N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl<const N: usize> PartialEq for Name<N> {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const N: usize> Eq for Name<N> {}

impl<const N: usize> PartialEq<str> for Name<N> {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl<const N: usize> PartialEq<&str> for Name<N> {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl<const N: usize> PartialOrd for Name<N> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<const N: usize> Ord for Name<N> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl<const N: usize> Hash for Name<N> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

/// Written as text of any length is, so a stored one can still be read.
impl<const N: usize> Serialize for Name<N> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self)
    }
}

/// A stored name that is too long is an error.
impl<'de, const N: usize> Deserialize<'de> for Name<N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_str(Text)
    }
}

struct Text<const N: usize>;

impl<const N: usize> Visitor<'_> for Text<N> {
    type Value = Name<N>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "text of {N} bytes at most")
    }

    fn visit_str<E: Error>(self, text: &str) -> Result<Self::Value, E> {
        Name::new(text).map_err(E::custom)
    }
}

#[cfg(test)]
mod tests;
