// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Steps for a host whose frames come at other times than the steps.

use core::time::Duration;

use super::{Event, Events, Happening, Of};
use crate::time::{STEP, Time};

/// The most steps in one frame. For a frame that asks for more, below about five in a second,
/// there is one step, and that is a gap. While all frames are so long, no condition is ever seen to hold and no rate is
/// known: the crew sees values that jump, no trend, and no alert that waits for something to
/// last. Basis: assumed.
pub const MOST_STEPS: u32 = 10;

/// Tells a host when to step, and gives the clock of its simulator as [`Time`]. Nothing else does
/// that. It is told how long a frame was and never what time it is, so it goes on when the
/// simulator goes back.
#[derive(Debug)]
pub struct Pacer {
    /// How far the frames have come.
    come: Time,
    /// The instant of the last step.
    stepped: Time,
    /// What the simulator's clock showed at an instant, in microseconds.
    clock: (u64, Time),
}

impl Pacer {
    /// At the start of a run, when the simulator's clock shows `micros`.
    #[must_use]
    pub const fn new(micros: u64) -> Self {
        Self {
            come: Time::START,
            stepped: Time::START,
            clock: (micros, Time::START),
        }
    }

    /// The instants to step at now that a frame has taken `elapsed`. What is left of it, less
    /// than a step, counts for the next one.
    pub fn frame(&mut self, elapsed: Duration) -> Steps {
        self.come = self.come.after(elapsed);
        let waiting = self.come.since(self.stepped).unwrap_or_default();
        if waiting >= STEP.saturating_mul(MOST_STEPS.saturating_add(1)) {
            self.stepped = self.come;
            return Steps {
                next: self.come,
                left: 1,
            };
        }
        let mut steps = Steps {
            next: self.stepped.after(STEP),
            left: 0,
        };
        for _ in 0..MOST_STEPS {
            let next = self.stepped.after(STEP);
            if next > self.come {
                break;
            }
            self.stepped = next;
            steps.left = steps.left.saturating_add(1);
        }
        steps
    }

    /// The instant at which the simulator's clock showed `micros`. None before the start.
    #[must_use]
    pub fn time_of(&self, micros: u64) -> Option<Time> {
        let (shown, at) = self.clock;
        if let Some(later) = micros.checked_sub(shown) {
            return Some(at.after(Duration::from_micros(later)));
        }
        let earlier = shown.saturating_sub(micros);
        at.micros().checked_sub(earlier).map(Time::from_micros)
    }

    /// The simulator's clock now shows `micros`, which does not follow from what it showed
    /// before.
    #[must_use]
    pub const fn set_clock(&mut self, micros: u64, events: &mut Events) -> Event {
        self.clock = (micros, self.come);
        events.happen(self.come, Of::Deck, Happening::ClockSet)
    }

    /// Whether the step at `now` is the one to give a measurement of `at` to, or one behind it:
    /// the first one that is no more than a step earlier. In an earlier step its unit would
    /// seem to be ahead of the clock.
    #[must_use]
    pub fn is_for(now: Time, at: Time) -> bool {
        at <= now.after(STEP)
    }
}

/// The instants of the steps of a frame.
#[derive(Debug, Clone)]
pub struct Steps {
    next: Time,
    left: u32,
}

impl Iterator for Steps {
    type Item = Time;

    fn next(&mut self) -> Option<Time> {
        self.left = self.left.checked_sub(1)?;
        let now = self.next;
        self.next = now.after(STEP);
        Some(now)
    }
}
