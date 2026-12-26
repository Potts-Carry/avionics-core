// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! X-Plane's clock from one record to the next.

use std::num::NonZeroU64;
use std::time::Duration;

use crate::record::Record;

/// The clock and the run of the last record.
///
/// Only X-Plane's word makes a pause. Its clock does not: it is a number of four bytes, with
/// steps of 8 ms after 18 hours, so that two frames may have the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Moments {
    clock: Option<u64>,
    run: Option<NonZeroU64>,
}

/// What a record says of the time since the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Went {
    /// There was none before.
    First,
    /// So much has passed. It may be nothing that the clock can tell.
    On(Duration),
    /// The clock went back, or another X-Plane speaks: it is another flight.
    Anew,
}

impl Moments {
    /// The number of the run that was heard last.
    pub(crate) const fn run(&self) -> Option<NonZeroU64> {
        self.run
    }

    /// Goes on to `record`, whose clock shows `clock` microseconds.
    pub(crate) fn hear(&mut self, record: &Record, clock: u64) -> Went {
        let run = record.run();
        let is_other = self.run.zip(run).is_some_and(|(before, run)| before != run);
        self.run = run;
        let Some(before) = self.clock.replace(clock) else {
            return Went::First;
        };
        match clock.checked_sub(before) {
            Some(passed) if !is_other => Went::On(Duration::from_micros(passed)),
            _ => Went::Anew,
        }
    }
}
