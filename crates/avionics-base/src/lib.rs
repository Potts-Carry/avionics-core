// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What every part of the avionics builds on: places and courses over the ground, the calendar,
//! the sun, Morse code, time, and what the units of an aircraft tell. The navigation data and the
//! legs of a flight plan still allocate; they come with the feature `alloc`.
//!
//! It reads no sensor, file or clock, knows no display, and needs no operating system.
#![no_std]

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
pub mod morse;
#[cfg(feature = "alloc")]
pub mod navdata;
pub mod readings;
pub mod sun;
pub mod time;
