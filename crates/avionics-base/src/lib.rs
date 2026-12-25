// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What every part of the avionics builds on: places and courses over the ground, the calendar,
//! the sun, Morse code, the navigation data and the legs of a flight plan.
//!
//! It reads no sensor, file or clock, knows no display, and needs no operating system.
#![no_std]

extern crate alloc;
#[cfg(test)]
extern crate std;

pub mod calendar;
#[cfg(test)]
mod demo;
pub mod earth;
pub mod legs;
pub mod morse;
pub mod navdata;
pub mod sun;
