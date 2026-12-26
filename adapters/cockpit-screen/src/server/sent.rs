// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! When pictures were sent, for whoever measures.

use std::num::NonZeroU64;
use std::sync::Mutex;

use cockpit_link::Place;

use crate::{Stamp, locked};

/// So many are kept for a deck that does not fetch them. Later ones are not noted.
const MOST: usize = 1_024;

/// A picture that was sent to the cockpit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sent {
    /// Whose it is.
    pub place: Place,
    /// Its [number](crate::Shows::number) in the deck.
    pub deck: u64,
    /// Its number in the link, by which the [cockpit](crate::Image::number) knows it.
    pub link: NonZeroU64,
    /// When the link began with it. It is compared with the one before first.
    pub began: Stamp,
    /// When the last of it was given to the system.
    pub ended: Stamp,
}

/// Those that were sent, once somebody wants to know.
#[derive(Debug, Default)]
pub(super) struct Log(Mutex<Option<Vec<Sent>>>);

impl Log {
    /// Notes `sent` if that is wanted.
    pub(super) fn note(&self, sent: Sent) {
        if let Some(noted) = &mut *locked(&self.0)
            && noted.len() < MOST
        {
            noted.push(sent);
        }
    }

    /// Those since the last call. The first call says that they are wanted.
    pub(super) fn take(&self) -> Vec<Sent> {
        locked(&self.0).replace(Vec::new()).unwrap_or_default()
    }
}
