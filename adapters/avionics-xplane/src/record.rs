// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What X-Plane's datarefs were in one frame.

use std::num::NonZeroU64;

use crate::datarefs::{CLOCK, PAUSED, REPLAY, RUN, all};
use crate::error::RecordError;
use crate::installation::Installation;
use crate::wire;

/// How many records a second X-Plane is asked for. It sends one with the first frame that is
/// late enough after the last record, and so fewer than it is asked for: 12.4.4, held to 60
/// frames a second and asked for 60 records, sent 30. Asked for this many it sent one with
/// every frame at 60 and 75 frames a second and with 88 of 90, and 110 a second at 210.
const PER_S: u32 = 150;
/// Up to here a value of 32 bits holds every whole number.
const GREATEST_RUN: f64 = 16_777_215.0;
/// What X-Plane writes for a failure that is there. The numbers below it say how it may come.
const HAS_FAILED: f64 = 6.0;

/// The most values that X-Plane 12.4.4 sends in one datagram. It sends the rest in another, and
/// nothing says that the two are of the same frame.
pub(crate) const MOST: usize = 183;

/// The datagrams that ask X-Plane for a record a frame of what is `fitted`, in the order of
/// their numbers. It is
/// to be given some of them at a time: it takes about 140 a frame, and loses what comes faster
/// than it reads.
#[must_use]
pub fn requests(fitted: &Installation) -> Vec<Vec<u8>> {
    ask(PER_S, fitted)
}

/// The datagrams that end it.
#[must_use]
pub fn silences(fitted: &Installation) -> Vec<Vec<u8>> {
    ask(0, fitted)
}

fn ask(per_s: u32, fitted: &Installation) -> Vec<Vec<u8>> {
    let numbered = all(fitted).into_iter().enumerate();
    numbered
        .map(|(index, path)| wire::ask(&path, index, per_s))
        .collect()
}

/// What X-Plane's datarefs were in one frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    paths: Vec<String>,
    values: Vec<f32>,
}

impl Record {
    /// Reads the `datagram` that X-Plane sent of what is `fitted`.
    ///
    /// # Errors
    ///
    /// Returns [`RecordError`] when it is not all that was asked for. Nothing of it can be used
    /// then, since the rest would be of another moment.
    pub fn read(datagram: &[u8], fitted: &Installation) -> Result<Self, RecordError> {
        let length = datagram.len();
        let sent = wire::values(datagram).ok_or(RecordError::Foreign { length })?;
        let paths = all(fitted);
        let mut found: Vec<Option<f32>> = vec![None; paths.len()];
        for (index, value) in sent {
            if let Some(place) = found.get_mut(index) {
                *place = Some(value);
            }
        }
        let missing: Vec<usize> = (0..)
            .zip(&found)
            .filter_map(|(index, value)| value.is_none().then_some(index))
            .collect();
        if !missing.is_empty() {
            return Err(RecordError::Incomplete { missing });
        }
        Ok(Self {
            paths,
            values: found.into_iter().flatten().collect(),
        })
    }

    /// How long the flight has lasted, microseconds. None when X-Plane tells no time.
    #[must_use]
    pub fn clock(&self) -> Option<u64> {
        let clock_s = self.number(CLOCK).filter(|clock_s| *clock_s >= 0.0)?;
        Some((clock_s * 1e6).round() as u64)
    }

    /// The simulation stands still.
    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.flag(PAUSED)
    }

    /// What is told is of the past, which the crew looks at again.
    #[must_use]
    pub fn is_replay(&self) -> bool {
        self.flag(REPLAY)
    }

    /// The number of this run of X-Plane, by which two connections are known to be with the
    /// same one. None when no plugin tells it, or what it tells is no such number.
    #[must_use]
    pub fn run(&self) -> Option<NonZeroU64> {
        let run = self.number(RUN)?;
        let whole = run.fract() == 0.0 && (1.0..=GREATEST_RUN).contains(&run);
        whole.then_some(run as u64).and_then(NonZeroU64::new)
    }

    /// What was sent for `path`, be it a number or not.
    pub(crate) fn value(&self, path: &str) -> Option<f64> {
        let index = self.paths.iter().position(|sent| sent == path)?;
        self.values.get(index).copied().map(f64::from)
    }

    /// The number at `path`, if it is one.
    pub(crate) fn number(&self, path: &str) -> Option<f64> {
        self.value(path).filter(|number| number.is_finite())
    }

    /// Whether the failure at `path` is there.
    pub(crate) fn has_failed(&self, path: &str) -> bool {
        self.number(path) == Some(HAS_FAILED)
    }

    /// Whether the dataref at `path` is set.
    pub(crate) fn flag(&self, path: &str) -> bool {
        self.number(path).is_some_and(|number| number != 0.0)
    }
}
