// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A timer that the crew sets, starts and stops.

use core::time::Duration;

use avionics_base::step::Tick;
use serde::{Deserialize, Serialize};

/// Which way a timer counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Counts {
    /// Up from where it begins.
    #[default]
    Up,
    /// Down to zero, and up from there.
    Down,
}

/// What the crew does with a timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TimerCommand {
    /// Sets where it begins and which way it counts. It stands there until it is started.
    Set {
        /// Where it begins.
        from: Duration,
        /// Which way it counts.
        counts: Counts,
    },
    /// Starts it where it stands.
    Start,
    /// Stops it where it stands.
    Stop,
    /// Stops it and puts it back to where it begins, or to zero once it has run out.
    Reset,
}

/// What a timer shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Shown {
    /// The time.
    pub time: Duration,
    /// It has counted down to zero, and the time is that since then.
    pub has_run_out: bool,
    /// It is running.
    pub runs: bool,
}

/// A timer of the crew. A new one stands at zero and counts up.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CrewTimer {
    from: Duration,
    counts: Counts,
    time: Duration,
    has_run_out: bool,
    runs: bool,
}

impl CrewTimer {
    /// One that stands at `from`.
    #[must_use]
    pub const fn new(from: Duration, counts: Counts) -> Self {
        Self {
            from,
            counts,
            time: from,
            has_run_out: false,
            runs: false,
        }
    }

    /// Goes on by the true difference, over a gap too. Whether it has run out at this step;
    /// one that counts down from zero does so at the first step after its start.
    pub fn step(&mut self, tick: &Tick) -> bool {
        let passed = tick.since_last().filter(|_| self.runs).unwrap_or_default();
        if passed.is_zero() {
            return false;
        }
        if self.counts == Counts::Up || self.has_run_out {
            self.time = self.time.saturating_add(passed);
            return false;
        }
        if self.time > passed {
            self.time = self.time.saturating_sub(passed);
            return false;
        }
        self.time = passed.saturating_sub(self.time);
        self.has_run_out = true;
        true
    }

    /// Does what the crew asks for.
    pub fn command(&mut self, command: TimerCommand) {
        match command {
            TimerCommand::Set { from, counts } => *self = Self::new(from, counts),
            TimerCommand::Start => self.runs = true,
            TimerCommand::Stop => self.runs = false,
            TimerCommand::Reset => {
                self.runs = false;
                self.time = if self.has_run_out {
                    Duration::ZERO
                } else {
                    self.from
                };
            }
        }
    }

    /// What it shows.
    #[must_use]
    pub const fn shown(&self) -> Shown {
        Shown {
            time: self.time,
            has_run_out: self.has_run_out,
            runs: self.runs,
        }
    }
}
