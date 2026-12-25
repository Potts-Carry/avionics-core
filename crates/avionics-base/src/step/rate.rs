// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How fast a measured value changes.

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
#[derive(Debug, Clone, PartialEq)]
pub struct Rate {
    /// The value comes round again after 360.
    is_angle: bool,
    last: Option<Measured>,
    per_s: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Measured {
    at: Time,
    from: Source,
    value: f64,
}

impl Rate {
    /// Of a value on a straight scale.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            is_angle: false,
            last: None,
            per_s: None,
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
            self.per_s = pair.and_then(|(new, last)| self.between::<T>(new, last));
            self.last = new;
        }
        self.per_s
    }

    fn between<T: Told>(&self, new: Measured, last: Measured) -> Option<f64> {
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
        Some(change / apart.as_secs_f64()).filter(|per_s| per_s.is_finite())
    }
}

impl Default for Rate {
    fn default() -> Self {
        Self::new()
    }
}
