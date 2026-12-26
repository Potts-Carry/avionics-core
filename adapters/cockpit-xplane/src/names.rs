// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The names that X-Plane itself demands for what it has. They hold the name of a product, which
//! stands nowhere else in this repository: this file is left out of that check, and holds nothing
//! but these names.

/// What the commands of the keys around each display begin with.
pub(crate) const LEFT_KEYS: &str = "sim/GPS/g1000n1_";
pub(crate) const RIGHT_KEYS: &str = "sim/GPS/g1000n3_";
/// The command of the red key of the audio panel.
pub(crate) const BACKUP_KEY: &str = "sim/GPS/G1000_display_reversion";
/// The displays in the files of an aircraft.
pub(crate) const LEFT_SCREEN: &str = "G1000_PFD1";
pub(crate) const RIGHT_SCREEN: &str = "G1000_MFD";
