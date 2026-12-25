// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What is added up from a measured rate, such as the fuel that has been used.

use core::time::Duration;

use super::Tick;
use crate::readings::{Message, Told};
use crate::time::Time;

/// A sum goes on with its last rate for this long after the last valid measurement.
/// Basis: assumed.
const GOES_ON: Duration = Duration::from_secs(2);

/// A sum of what flows. Without a measurement it goes on with the last rate for two seconds,
/// over a gap as over a missing reading. Then it is lost until it is set.
#[derive(Debug, Clone, PartialEq)]
pub struct Sum {
    /// None when it is lost.
    total: Option<f64>,
    /// The last measurement since the power came on or the sum was set. Before the first one
    /// nothing is missed.
    last: Option<(Time, f64)>,
}

impl Sum {
    /// One that stands at `total`, or that is lost: what was kept without power.
    #[must_use]
    pub const fn kept(total: Option<f64>) -> Self {
        Self { total, last: None }
    }

    /// The crew sets it.
    pub const fn set(&mut self, total: f64) {
        *self = Self::kept(Some(total));
    }

    /// Where it stands, which is what is kept without power. None when it is lost.
    #[must_use]
    pub const fn total(&self) -> Option<f64> {
        self.total
    }

    /// Goes on by what `per_s` takes from `message`, in a second. Where nothing `flows`
    /// nothing is added, and no measurement is missed.
    pub fn step<T: Told>(
        &mut self,
        tick: &Tick,
        flows: bool,
        message: &Message<T>,
        per_s: impl FnOnce(T) -> Option<f64>,
    ) -> Option<f64> {
        let now = tick.now();
        if !flows {
            self.last = self.last.map(|(_, rate)| (now, rate));
            return self.total;
        }
        let new = per_s(message.read_at(now)).map(|rate| (message.at(), rate));
        let is_missed = self
            .last
            .and_then(|(at, _)| now.since(at))
            .is_some_and(|without| without > GOES_ON);
        if is_missed {
            self.total = None;
        }
        // The rate before is that of the time that has passed.
        if let Some((_, rate)) = self.last.or(new) {
            let passed_s = tick.since_last().unwrap_or_default().as_secs_f64();
            let total = self.total.map(|total| total + rate * passed_s);
            self.total = total.filter(|total| total.is_finite());
        }
        self.last = new.or(self.last);
        self.total
    }
}
