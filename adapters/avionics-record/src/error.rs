// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What goes wrong with a recording.

use std::io;

use crate::deck::DeckError;

/// Why something cannot be written down or flown again.
#[derive(Debug, thiserror::Error)]
pub enum RecordError {
    /// The file cannot be read or written.
    #[error("the recording cannot be read or written")]
    Io(#[from] io::Error),
    /// It is no recording.
    #[error("this is no recording")]
    Foreign,
    /// It is a recording of another format.
    #[error("the recording has format {0}, which this version does not know")]
    Format(u32),
    /// It is cut off, or something in it cannot be.
    #[error("the recording is damaged: {0}")]
    Damaged(&'static str),
    /// It has no place in a recording with this head.
    #[error("this cannot be recorded: {0}")]
    Unfit(String),
    /// A part of the deck says that a value is valid, and it is no finite number.
    #[error("the output {name}, entry {index}, is told to be valid and is no finite number")]
    NotFinite {
        /// The name of the output.
        name: String,
        /// Which entry, where it is a list.
        index: u16,
    },
    /// The recording has ended.
    #[error("the recording has ended")]
    Over,
    /// The deck cannot follow.
    #[error("the deck cannot follow the recording")]
    Deck(#[from] DeckError),
}
