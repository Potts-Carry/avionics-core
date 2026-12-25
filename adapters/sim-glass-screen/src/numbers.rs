// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The numbers of the pictures.

/// Numbers the pictures of all screens of a panel. A host that has a picture of some number does
/// not look at another one of that number, so there is one of these for as long as the panel
/// lives. It outlives the screens and does not go back with a flight, and it cannot be copied.
#[derive(Debug, Default)]
pub struct Numbers(u64);

impl Numbers {
    /// Before the first picture.
    #[must_use]
    pub const fn new() -> Self {
        Self(0)
    }

    /// The number of the next picture.
    pub(crate) const fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(1);
        self.0
    }
}
