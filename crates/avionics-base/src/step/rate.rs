// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How fast a measured value changes.

use core::time::Duration;

use libm::exp;

use super::Tick;
use crate::earth::wrap_180;
use crate::readings::{Message, Source, Told};
use crate::time::Time;

/// The rate between two measurements of one source, by the time between them and not between
/// the steps.
///
/// It begins anew after a gap, when another source measures, when a measurement is missing or
/// older than the one before, and when two lie farther apart than a message of their kind may
/// be old. Until there are two again it has none.
///
/// [`smoothed`](Self::smoothed) it is steady enough for a trend that is carried on for some
/// seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rate {
    /// The value comes round again after 360.
    is_angle: bool,
    over: Duration,
    last: Option<Measured>,
    so_far: Option<SoFar>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Measured {
    at: Time,
    from: Source,
    value: f64,
}

/// The rates since it began, each with its weight.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SoFar {
    sum: f64,
    /// All the weights together, which come near to one with time. To divide by them makes the
    /// first rates right, which a filter that begins at rest tells too small.
    weight: f64,
    lasted: Duration,
}

impl Rate {
    /// Of a value on a straight scale.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            is_angle: false,
            over: Duration::ZERO,
            last: None,
            so_far: None,
        }
    }

    /// Of an angle in degrees, which goes the shorter way round.
    #[must_use]
    pub const fn of_angle() -> Self {
        Self {
            is_angle: true,
            ..Self::new()
        }
    }

    /// The same, smoothed by a filter of the first order: the weight of a rate falls to 1/e in
    /// the time `over`. That goes by the time between the measurements, so a deck shows the same
    /// at any pace of its source.
    ///
    /// It has no rate until it has measured for the time `over`, since before that it is little
    /// more than the noise. Basis: assumed; nothing that a display is made after speaks of the
    /// start.
    #[must_use]
    pub const fn smoothed(self, over: Duration) -> Self {
        Self { over, ..self }
    }

    /// How much what `value` takes from `message` changes in a second.
    pub fn step<T: Told>(
        &mut self,
        tick: &Tick,
        message: &Message<T>,
        value: impl FnOnce(T) -> Option<f64>,
    ) -> Option<f64> {
        // An old message has no value, so a rate grows old with its measurement.
        let new = value(message.read_at(tick.now())).map(|value| Measured {
            at: message.at(),
            from: message.from(),
            value,
        });
        let last = self.last.filter(|_| !tick.is_gap());
        let is_told_again =
            |(new, last): (Measured, Measured)| new.at == last.at && new.from == last.from;
        if !new.zip(last).is_some_and(is_told_again) {
            let pair = new.zip(last);
            self.so_far = pair.and_then(|(new, last)| self.between::<T>(new, last));
            self.last = new;
        }
        let known = self.so_far.filter(|so_far| so_far.lasted >= self.over)?;
        Some(known.sum / known.weight)
    }

    fn between<T: Told>(&self, new: Measured, last: Measured) -> Option<SoFar> {
        let apart = new.at.since(last.at).filter(|_| new.from == last.from)?;
        if apart > T::KIND.limits().no_data_after {
            return None;
        }
        let change = new.value - last.value;
        let change = if self.is_angle {
            wrap_180(change)
        } else {
            change
        };
        let per_s = change / apart.as_secs_f64();
        // Not smoothed, nothing stays of the rates before.
        let stays = exp(-apart.as_secs_f64() / self.over.as_secs_f64());
        let before = self.so_far.unwrap_or(SoFar {
            sum: 0.0,
            weight: 0.0,
            lasted: Duration::ZERO,
        });
        let so_far = SoFar {
            sum: before.sum * stays + per_s * (1.0 - stays),
            weight: before.weight * stays + (1.0 - stays),
            lasted: before.lasted.saturating_add(apart),
        };
        so_far.sum.is_finite().then_some(so_far)
    }
}

impl Default for Rate {
    fn default() -> Self {
        Self::new()
    }
}
