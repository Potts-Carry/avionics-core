// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What every part of the avionics builds on: places and courses over the ground, the calendar,
//! the sun, Morse code, time, the step, lists and names of a fixed greatest size, and what the
//! units of an aircraft tell. The navigation data still allocates; with the legs of a flight plan, which are
//! made of it, it comes with the feature `alloc`.
//!
//! It reads no sensor, file or clock, knows no display, and needs no operating system.
#![no_std]
// As with the lints that `clippy.toml` turns off in tests: a sum that overflows there fails.
#![cfg_attr(test, allow(clippy::arithmetic_side_effects))]

#[cfg(feature = "alloc")]
extern crate alloc;
#[cfg(test)]
extern crate std;

pub mod calendar;
#[cfg(test)]
mod demo;
pub mod earth;
#[cfg(feature = "alloc")]
pub mod legs;
pub mod memory;
pub mod morse;
#[cfg(feature = "alloc")]
pub mod navdata;
pub mod readings;
pub mod step;
pub mod sun;
pub mod time;
