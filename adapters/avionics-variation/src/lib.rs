// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How far magnetic north lies from true north at any place, by the published model of the field.
//!
//! A sensor tells it where the aircraft is. A plan needs it at places far from there as well.
//!
//! Everything in one cockpit asks for the same date. With another one the course of a leg would
//! not agree with the heading of an aircraft that flies along it.
#![no_std]

mod field;

pub use field::east_deg;
