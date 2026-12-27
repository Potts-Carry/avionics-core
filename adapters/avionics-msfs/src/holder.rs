// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Which of several decks has the cockpit.
//!
//! Two programs that each show a deck in the same cockpit would fight for its displays, its keys and
//! its radios. So one has the cockpit, and the others wait. They agree over one variable of the
//! simulator, which each can read and write: who has it writes its mark there, twice a second. A
//! mark is the port of the program times ten, and a beat from 0 to 9. Two programs have to have
//! different ports, which two on one computer do.
//!
//! This part has no way to the simulator. Whoever has one calls [`Holder::step`] in every frame, writes
//! what it says, and acts only while it says that the cockpit is ours. What is written may come
//! late, and may overtake or overwrite what another writes. So nothing is taken for written before
//! it was read.
//!
//! - **Free** is a cockpit in which the variable has not changed for [`FREE_AFTER`], whatever it says.
//! - **Taking** it is to write, to wait for [`LOOKS_AGAIN`] and to read. Of two that write together only
//!   one finds its own mark.
//! - **Giving** it back begins with letting go: the step that is told says that the cockpit is not ours
//!   any more, and no beat is written. The next one writes zero, and again as long as the variable
//!   shows a mark of ours, which a late beat may do. It never writes over the mark of another.
//! - **Losing** it is to find the mark of another. Nothing is written over that, and the cockpit is not
//!   ours from that step on.
//! - **Zero** says nothing: a cockpit that was given back, or a variable that a new flight has wiped. So
//!   it does not free the cockpit at once, and who has it writes again.
//! - **What is no mark**, such as a fraction, a number below zero or one too large, was written by
//!   somebody who does not keep to this. The cockpit is taken for his, as with any other mark.
//!
//! **Time** is added up from frame to frame, by a clock that the simulator does not set: its own stands
//! in a pause and goes back with a new flight. Two rules are for the seconds in which it stops its
//! frames, or in which a program stands still. Neither is enough alone:
//!
//! - One gap counts for no more than [`LONGEST_GAP`]. So the waiting is made of many looks, also where
//!   each gap is just too short for the other rule, and who has the cockpit had as many frames to beat.
//! - After a gap of [`ANEW_AFTER`] all waiting begins anew. Else who had waited nearly long enough
//!   before the gap would judge at the first look after it, before the other could beat again.
//!
//! Who has the cockpit goes on after such a gap only when his own mark is still there. Another may have
//! taken it meanwhile, and a new flight wiped that. If both went on then, each could write just
//! before he looks, and neither would ever find out.

use std::num::NonZeroU16;
use std::time::Duration;

/// The variable stands still for so long in a cockpit that is free.
pub const FREE_AFTER: Duration = Duration::from_secs(3);
/// No gap between two frames counts for more.
pub const LONGEST_GAP: Duration = Duration::from_millis(250);
/// After such a gap or a longer one all waiting begins anew. It is shorter than [`LOOKS_AGAIN`] by as
/// much as a write may be on its way: so who has not looked while another asked has such a gap.
pub const ANEW_AFTER: Duration = Duration::from_millis(750);
/// From writing to the look whether it is there still.
pub const LOOKS_AGAIN: Duration = Duration::from_secs(1);
/// The time between two beats.
pub const BEAT: Duration = Duration::from_millis(500);

/// Beats that are told apart.
const BEATS: u8 = 10;

/// What a frame brings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    /// The time since the last step, by a clock that the simulator does not set.
    pub passed: Duration,
    /// The variable, as it is in the newest frame. Frames that came before and were left waiting are
    /// passed over: what stands in them may be another's by now. None when it cannot be read.
    pub says: Option<f64>,
    /// Whether this deck is to have the cockpit.
    pub wants: bool,
}

/// What is to be done after a step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Does {
    /// The cockpit is ours: only then a deck shows itself, takes keys, tunes radios and moves
    /// controls. When it is not, all that has ended before anything else is done.
    pub holds: bool,
    /// What the variable is to be set to, now.
    pub writes: Option<f64>,
    /// Another that has the cockpit.
    pub other: Option<Other>,
    /// Nothing is left to be given back. A program that ends says that it does not want the cockpit
    /// any more, and goes on with its steps until then.
    pub is_out: bool,
}

/// Another that has the cockpit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    /// A deck that is reached at this port.
    Port(NonZeroU16),
    /// Somebody whose mark says nothing.
    Unknown,
}

/// Where a deck is on its way to the cockpit and out of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Stage {
    /// Another has it, or nobody. The variable has stood still for so long.
    Waits(Duration),
    /// It has written its mark, so long ago.
    Asks(Duration),
    /// It has the cockpit, and wrote so long ago.
    Holds(Duration),
    /// It has let go. It has written zero, or seen that there is no need to, so long ago.
    Leaves(Option<Duration>),
}

/// What a deck knows of the cockpit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Holder {
    port: NonZeroU16,
    beat: u8,
    /// Beats that are told apart, and how long a cockpit stands still that is free. A test of all
    /// orders has smaller ones.
    beats: u8,
    free_after: Duration,
    stage: Stage,
    /// The bits of what stood in the variable last.
    seen: Option<u64>,
}

impl Holder {
    /// A deck that is reached at `port`, and does not have the cockpit.
    #[must_use]
    pub const fn new(port: NonZeroU16) -> Self {
        Self {
            port,
            beat: 0,
            beats: BEATS,
            free_after: FREE_AFTER,
            stage: Stage::Waits(Duration::ZERO),
            seen: None,
        }
    }

    /// The same with fewer beats and less waiting.
    #[cfg(test)]
    pub(crate) const fn hurried(port: NonZeroU16, beats: u8, free_after: Duration) -> Self {
        Self {
            beats,
            free_after,
            ..Self::new(port)
        }
    }

    /// Goes on by a frame.
    pub fn step(&mut self, seen: Seen) -> Does {
        let writes = match self.stage {
            Stage::Waits(still) => self.wait(still, seen),
            Stage::Asks(since) => self.look_again(since, seen),
            Stage::Holds(since) => self.hold(since, seen),
            Stage::Leaves(since) => self.leave(since, seen),
        };
        self.seen = seen.says.map(f64::to_bits);
        let waits = matches!(self.stage, Stage::Waits(still) if still < self.free_after);
        let is_taken = waits && !is_wiped(seen.says) && !self.is_mine(seen.says);
        let other = seen.says.filter(|_| is_taken);
        Does {
            holds: matches!(self.stage, Stage::Holds(_)),
            writes,
            other: other.map(|says| port_of(says).map_or(Other::Unknown, Other::Port)),
            is_out: matches!(self.stage, Stage::Waits(_)),
        }
    }

    fn wait(&mut self, still: Duration, seen: Seen) -> Option<f64> {
        let bits = seen.says.map(f64::to_bits);
        // What cannot be read cannot be known to stand still.
        let still = if bits.is_some() && bits == self.seen {
            waited(still, seen.passed)
        } else {
            Duration::ZERO
        };
        self.stage = Stage::Waits(still.min(self.free_after));
        (seen.wants && still >= self.free_after).then(|| {
            self.stage = Stage::Asks(Duration::ZERO);
            self.next_mark()
        })
    }

    fn look_again(&mut self, since: Duration, seen: Seen) -> Option<f64> {
        let since = waited(since, seen.passed);
        // What was written may still be on its way, also what another wrote.
        if since < LOOKS_AGAIN {
            self.stage = Stage::Asks(since);
            return None;
        }
        self.stage = match (self.is_mine(seen.says), seen.wants) {
            (true, true) => Stage::Holds(Duration::ZERO),
            (_, false) => Stage::Leaves(None),
            (false, true) => Stage::Waits(Duration::ZERO),
        };
        matches!(self.stage, Stage::Holds(_)).then(|| self.next_mark())
    }

    fn hold(&mut self, since: Duration, seen: Seen) -> Option<f64> {
        // Who stood still himself may have lost it, and then a zero is of another who has it now.
        let may_be_lost = seen.passed >= LOOKS_AGAIN * 9 && !self.is_mine(seen.says);
        if may_be_lost || self.is_others(seen.says) {
            self.stage = Stage::Waits(Duration::ZERO);
            return None;
        }
        if !seen.wants {
            self.stage = Stage::Leaves(None);
            return None;
        }
        // Here a gap counts in full: the beat is late already.
        let since = since.saturating_add(seen.passed);
        if since >= BEAT || is_wiped(seen.says) {
            self.stage = Stage::Holds(Duration::ZERO);
            return Some(self.next_mark());
        }
        self.stage = Stage::Holds(since);
        None
    }

    fn leave(&mut self, since: Option<Duration>, seen: Seen) -> Option<f64> {
        if self.is_others(seen.says) {
            self.stage = Stage::Waits(Duration::ZERO);
            return None;
        }
        let since = since.map(|since| waited(since, seen.passed));
        // One that was just written has time to come.
        let is_due = since.is_none_or(|since| since >= LONGEST_GAP);
        if is_due && self.is_mine(seen.says) {
            self.stage = Stage::Leaves(Some(Duration::ZERO));
            return Some(0.0);
        }
        self.stage = match since {
            Some(since) if since >= LOOKS_AGAIN => Stage::Waits(Duration::ZERO),
            since => Stage::Leaves(Some(since.unwrap_or_default())),
        };
        None
    }

    fn is_mine(&self, says: Option<f64>) -> bool {
        says.and_then(port_of) == Some(self.port)
    }

    /// What cannot be read is no other's.
    fn is_others(&self, says: Option<f64>) -> bool {
        says.is_some() && !is_wiped(says) && !self.is_mine(says)
    }

    fn next_mark(&mut self) -> f64 {
        self.beat = self.beat.wrapping_add(1) % self.beats;
        f64::from(self.port.get()) * f64::from(BEATS) + f64::from(self.beat)
    }
}

/// How long was waited, after a gap of `passed`.
fn waited(before: Duration, passed: Duration) -> Duration {
    if passed >= ANEW_AFTER {
        Duration::ZERO
    } else {
        before.saturating_add(passed.min(LONGEST_GAP))
    }
}

/// Whether the variable says nothing.
fn is_wiped(says: Option<f64>) -> bool {
    says == Some(0.0)
}

/// The port in a mark; none where there is no mark.
fn port_of(says: f64) -> Option<NonZeroU16> {
    let port = (says / f64::from(BEATS)).floor();
    // What is below one becomes zero, which is no port.
    let is_mark = says.fract() == 0.0 && port <= f64::from(u16::MAX);
    is_mark.then_some(port as u16).and_then(NonZeroU16::new)
}
