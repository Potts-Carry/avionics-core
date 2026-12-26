// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is read of the transponder.

/// Its code as a number with four decimal digits: 1200 is the code 1200.
pub(crate) const CODE: &str = "sim/cockpit2/radios/actuators/transponder_code";
/// Off, standby, on, altitude, test, ground, and two of a system against collisions, from zero.
pub(crate) const MODE: &str = "sim/cockpit2/radios/actuators/transponder_mode";
/// Whether its light is lit, which it is when it answers a radar.
pub(crate) const LIGHT: &str = "sim/cockpit/radios/transponder_light";
/// Whether it identifies the aircraft now.
pub(crate) const IDENTIFIES: &str = "sim/cockpit2/radios/indicators/transponder_id";
pub(crate) const FAILS: &str = "sim/operation/failures/rel_xpndr";

/// All of them.
pub(super) const ALL: [&str; 5] = [CODE, MODE, LIGHT, IDENTIFIES, FAILS];
