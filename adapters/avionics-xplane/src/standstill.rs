// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Whether X-Plane's simulation goes on from one record to the next.

use crate::link::Heard;
use crate::record::Record;

/// What the records tell of a standstill.
///
/// Only X-Plane's word makes a pause. Its clock does not: it is a number of four bytes, with steps of 8 ms after 18 hours, so that two
/// frames may have the same time.
#[derive(Debug, Default)]
pub(crate) struct Standstill {
    /// The clock of the last record.
    clock_s: Option<f64>,
}

impl Standstill {
    /// What `record` is for the avionics. `deaf` is whether they have heard nothing of use for
    /// longer than a frame may take.
    pub(crate) fn hear(&mut self, record: Record, deaf: bool) -> Heard {
        let clock_s = record.clock_s();
        let stands = self.clock_s == clock_s;
        self.clock_s = clock_s;
        // In a pause the sensors go on reading, once somebody listens again; in a replay they
        // would read what is past.
        if record.is_replay() || (record.is_paused() && !deaf) {
            Heard::Paused
        } else if stands && !record.is_paused() {
            // No time has gone by that can be told. It comes with the next record.
            Heard::Nothing
        } else {
            Heard::Record(record)
        }
    }
}
