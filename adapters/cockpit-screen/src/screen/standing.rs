// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the cockpit has told that holds until it says otherwise.

use cockpit_link::FromCockpit;

/// The last word on each of these, which every new link begins with.
#[derive(Debug, Default)]
pub(super) struct Standing {
    said: [Option<FromCockpit>; 4],
}

impl Standing {
    /// Whether `message` holds until another of its kind comes.
    pub(super) const fn holds(message: &FromCockpit) -> bool {
        Self::place(message).is_some()
    }

    const fn place(message: &FromCockpit) -> Option<usize> {
        match message {
            FromCockpit::Power(_) => Some(0),
            FromCockpit::Paused(_) => Some(1),
            FromCockpit::Brightness(_) => Some(2),
            FromCockpit::Device(_) => Some(3),
            _ => None,
        }
    }

    /// Keeps `message` if it holds. Any other was meant for a deck that is gone.
    pub(super) fn note(&mut self, message: FromCockpit) {
        let place = Self::place(&message);
        if let Some(place) = place.and_then(|place| self.said.get_mut(place)) {
            *place = Some(message);
        }
    }

    /// All that holds.
    pub(super) fn all(&self) -> impl Iterator<Item = FromCockpit> {
        self.said.into_iter().flatten()
    }
}
