// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Recordings of an avionics deck.
//!
//! A host writes down everything it gives a deck, in the order it happens, and what the deck
//! answers at every step: a [`Recorder`]. Later [`replay`] gives a deck the same again and
//! names the first step and the first output that differ. That works for every deck whose
//! answers follow from what it is given alone: a [`Deck`].
//!
//! # The file
//!
//! All numbers are whole, the lowest byte first. The file begins with the eight bytes
//! `AVRECORD` and the number of the format in four. Then come blocks: the kind in one byte, the
//! length of the body in four, and the body.
//!
//! | Kind | Block | Body |
//! |---|---|---|
//! | 1 | head, the first one and only once | see [`Head`] |
//! | 2 | event | number 8, instant 8, of whom 3, what 1 |
//! | 3 | input | name 2, index 2, instant 8, event number 8, state 1, then 0 and bits 8, or 1 and bytes |
//! | 4 | command | the bytes that the deck defines |
//! | 5 | step | instant 8, digest 32, whether it is whole 1, count 4, then the outputs: name 2, index 2, state 1, bits 8 |
//! | 6 | rewind | an event as above, then the step it goes to 8 |
//! | 7 | end | nothing |
//!
//! Instants are in microseconds, and a text has its length in two bytes before it. A step
//! holds the outputs that have changed; every fiftieth, and the first after a rewind, holds
//! all. The digest is always that of all, see [`digest_of`].

mod bytes;
mod code;
mod deck;
mod digest;
mod error;
mod head;
mod names;
mod recorder;
mod replay;
mod row;
#[cfg(test)]
mod tests;

pub use deck::{Deck, DeckError};
pub use digest::{Digest, digest_of, digest_of_rows};
pub use error::RecordError;
pub use head::{Form, Head, HeadDifference, Named};
pub use names::{Names, NamesError};
pub use recorder::Recorder;
pub use replay::{Difference, Report, replay};
pub use row::{Body, Cell, Cells, Input, Output, Place};
