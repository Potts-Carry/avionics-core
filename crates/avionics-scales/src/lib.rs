// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the scales of the flight instruments show, before anything is drawn: which values have a
//! mark, and which figures stand in the window of a counter.
//!
//! Every deck brings its own table of marks and its own list of scales. Nothing here allocates.
#![no_std]

#[cfg(test)]
extern crate std;

pub mod rolling;
pub mod scales;
pub mod table;
