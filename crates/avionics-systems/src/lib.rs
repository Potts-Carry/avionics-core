// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the avionics work out beside the flight plan and the autopilot: timers and the time in
//! flight.
//!
//! It reads no sensor, file or clock, knows no display, and needs neither an operating system
//! nor a memory allocator.
#![no_std]
// As with the lints that `clippy.toml` turns off in tests: a sum that overflows there fails.
#![cfg_attr(test, allow(clippy::arithmetic_side_effects))]

pub mod timers;
