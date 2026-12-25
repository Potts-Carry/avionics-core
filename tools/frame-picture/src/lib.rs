// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Draws the frames of display units into PNG files, for the tests and documents of a deck.
//!
//! A deck writes a frame as `postcard::to_stdvec(&UnitFrame)` and runs this program at the
//! revision it takes the rest of this repository from. It does not have to build what draws.

pub mod args;
pub mod error;
pub mod job;
pub mod picture;

pub use error::Error;
