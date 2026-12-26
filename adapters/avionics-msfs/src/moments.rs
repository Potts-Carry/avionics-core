// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! How long a flight has lasted, by the simulator's clock from one frame to the next.

use std::time::Duration;

/// The time that was flown.
///
/// The simulator's clock may go on in the menus and in some pauses, in which nothing is flown. So the
/// flight has a time of its own, which grows by what passed between two frames, and only when the
/// later one was flown.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Flown {
    /// The clock in the last frame, seconds.
    clock_s: Option<f64>,
    micros: u64,
}

/// What a frame says of the time since the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Went {
    /// There was none before.
    First,
    /// So much has passed. It may be nothing.
    On(Duration),
    /// The clock went back: it is another flight.
    Anew,
}

impl Flown {
    /// How long the flight has lasted, microseconds.
    pub(crate) const fn micros(&self) -> u64 {
        self.micros
    }

    /// Goes on to a frame whose clock shows `clock_s`, a number that is not below zero.
    pub(crate) fn hear(&mut self, clock_s: f64) -> Went {
        let Some(before_s) = self.clock_s.replace(clock_s) else {
            return Went::First;
        };
        if clock_s < before_s {
            self.begin();
            return Went::Anew;
        }
        // Both are finite, but their difference may be more than a duration holds.
        let passed = Duration::try_from_secs_f64(clock_s - before_s);
        Went::On(passed.unwrap_or(Duration::MAX))
    }

    /// Another flight begins.
    pub(crate) const fn begin(&mut self) {
        self.micros = 0;
    }

    /// The time that passed was flown.
    pub(crate) fn fly(&mut self, passed: Duration) {
        let passed = u64::try_from(passed.as_micros()).unwrap_or(u64::MAX);
        self.micros = self.micros.saturating_add(passed);
    }
}
