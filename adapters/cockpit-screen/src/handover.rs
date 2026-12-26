// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Handing the newest picture from the thread of the socket to the simulator's.
//!
//! Both only swap buffers under the lock, and the simulator's thread does not even wait for that.

#[cfg(test)]
mod tests;

use std::num::NonZeroU64;
use std::sync::{Mutex, TryLockError};
use std::time::{Duration, Instant};

use crate::locked;

/// A picture nobody has vouched for in this long is no longer shown.
pub const STALE: Duration = Duration::from_millis(1_500);

/// A whole picture: rows of pixels, the top one first, four bytes each: red, green, blue and one
/// that means nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Image {
    number: Option<NonZeroU64>,
    size: [u16; 2],
    rgba: Vec<u8>,
    /// When all of it had come.
    pub(crate) came: Option<Instant>,
}

impl Image {
    /// Width and height, pixels.
    #[must_use]
    pub const fn size(&self) -> [u16; 2] {
        self.size
    }

    /// Its bytes.
    #[must_use]
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// When all of it had come.
    #[must_use]
    pub const fn came(&self) -> Option<Instant> {
        self.came
    }

    /// Its number in this link.
    #[must_use]
    pub const fn number(&self) -> Option<NonZeroU64> {
        self.number
    }

    /// Becomes the picture `number` with these bytes, in the memory it has.
    pub(crate) fn become_copy(&mut self, number: NonZeroU64, size: [u16; 2], rgba: &[u8]) {
        self.number = Some(number);
        self.size = size;
        self.rgba.clear();
        self.rgba.extend_from_slice(rgba);
    }
}

/// What the screen in the cockpit is to show now.
#[derive(Debug, PartialEq, Eq)]
pub enum Glass {
    /// Nothing of ours: the simulator draws what it has.
    Dark,
    /// The picture that came last, in main memory or in a [texture](crate::Ready), which is still
    /// the present one.
    Same,
    /// What was shown before, for one more frame: the answer is just being changed.
    Busy,
    /// This one. Give it back with [`Screen::give_back`](crate::Screen::give_back) once it is on
    /// the screen: the deck is told so, and its memory is used again.
    New(Image),
}

#[derive(Debug, Default)]
struct Slot {
    /// A picture the simulator has not taken yet.
    waiting: Option<Image>,
    spare: Option<Image>,
    /// When it was last said that there is a picture and that it is the present one.
    vouched: Option<Instant>,
}

impl Slot {
    fn is_live(&self, now: Instant) -> bool {
        self.vouched
            .is_some_and(|at| now.saturating_duration_since(at) <= STALE)
    }
}

/// Where the newest picture lies.
#[derive(Debug, Default)]
pub(crate) struct Handover {
    slot: Mutex<Slot>,
}

impl Handover {
    fn with<T>(&self, work: impl FnOnce(&mut Slot) -> T) -> T {
        work(&mut locked(&self.slot))
    }

    /// Puts `image` there in place of one that still waits, and returns memory for the next.
    pub(crate) fn put(&self, image: Image, now: Instant) -> Image {
        self.with(|slot| {
            slot.vouched = Some(now);
            let missed = slot.waiting.replace(image);
            missed.or_else(|| slot.spare.take()).unwrap_or_default()
        })
    }

    /// Notes that a newer picture is in a texture. One that still waits here is not wanted any more.
    pub(crate) fn lend(&self, now: Instant) {
        self.with(|slot| {
            slot.vouched = Some(now);
            slot.spare = slot.waiting.take().or_else(|| slot.spare.take());
        });
    }

    /// Notes that the picture put there last is still the present one.
    pub(crate) fn vouch(&self, now: Instant) {
        self.with(|slot| slot.vouched = slot.vouched.map(|_| now));
    }

    /// Takes the picture away.
    pub(crate) fn darken(&self) {
        self.with(|slot| {
            slot.vouched = None;
            slot.spare = slot.waiting.take().or_else(|| slot.spare.take());
        });
    }

    /// What to show at `now`, without waiting.
    pub(crate) fn look(&self, now: Instant) -> Glass {
        let mut slot = match self.slot.try_lock() {
            Ok(slot) => slot,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            // It is held for no longer than a swap takes, so the next frame has the answer.
            Err(TryLockError::WouldBlock) => return Glass::Busy,
        };
        if !slot.is_live(now) {
            return Glass::Dark;
        }
        slot.waiting.take().map_or(Glass::Same, Glass::New)
    }

    /// Whether there is a present picture, without waiting or taking it.
    pub(crate) fn is_live(&self, now: Instant) -> bool {
        match self.slot.try_lock() {
            Ok(slot) => slot.is_live(now),
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner().is_live(now),
            // Only a link that is there keeps it busy.
            Err(TryLockError::WouldBlock) => true,
        }
    }

    /// Takes the memory of a picture that has been shown.
    pub(crate) fn give_back(&self, image: Image) {
        if let Ok(mut slot) = self.slot.try_lock() {
            slot.spare = Some(image);
        }
    }
}
