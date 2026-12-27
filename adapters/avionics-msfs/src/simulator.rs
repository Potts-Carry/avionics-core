// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The way to the simulator: what it has to do, and nothing of how.
//!
//! Whoever writes one needs this page and the facts of the way that he takes, and nothing else of
//! this crate. Two ways are thought of: a program that speaks to the simulator over its own
//! interface for programs, and a page in the simulator's cockpit that reads the variables and
//! hands them on. What is asked and what is told is the same for both.
//!
//! # The variables
//!
//! 1. [`Simulator::ask`] is called once, before anything else. The way keeps what is wanted and
//!    asks for it anew with every connection, without being told to.
//! 2. All variables are those of the aircraft that the user flies, never of another one.
//! 3. The simulator is asked to give each in the unit that stands beside its name. A name may end
//!    in a colon and an index, which belongs to it. Yes and no are one and zero.
//! 4. A frame of the simulator makes one [`Frame`]. Its values stand in the order in which they were
//!    asked for, and are all of the same moment. Values that came in several pieces are put
//!    together only when it is certain that they are of the same moment, and else thrown away.
//! 5. A variable that the simulator does not know, or whose unit it refuses, is `None` in every
//!    frame. It is never zero, never the value of before, and no reason to give up the others.
//!    A number is handed on as it came, also one that is infinite or none.
//! 6. The simulator goes on with its frames in a pause and in its menus. They are handed on too.
//! 7. Frames are handed on in the order in which they came. None is made up, repeated or changed.
//!    A way that holds more than 64 may throw away the oldest.
//!
//! # The state
//!
//! [`Frame::runs`], [`Frame::paused`] and [`Frame::aircraft`] are what the simulator said last
//! before the frame. What it has not said yet, or what the way cannot know, is `None`. It is
//! not guessed.
//!
//! Beside its frames the simulator tells its clock, about once a second, also while no frame comes:
//! that is [`Heard::Clock`]. A way that cannot tell it leaves it out.
//!
//! # The connection
//!
//! 1. The simulator is on this computer. Another address is refused when the way is made, and what
//!    comes from elsewhere is not read.
//! 2. The simulator may be started later than this program, be ended, and be started again. The
//!    way tries to reach it by itself, no more often than once a second. That it is not there is
//!    no error.
//! 3. The first thing that is told of a connection is [`Heard::Met`], once, when the simulator has
//!    taken what was asked. The frames come behind it. The last thing is [`Heard::Gone`], once, when
//!    it has ended or the connection has broken. What was held and not handed on is thrown
//!    away with it, and so is the state: the next connection begins with nothing.
//! 4. What is no message, or longer than one can be, breaks the connection off. Nothing is reserved by
//!    a length that was only told. No input makes the way panic or wait without end.
//! 5. An error is for what does not pass by itself, as a simulator that refuses this kind of
//!    connection. After one the way is not used again.
//!
//! # The events
//!
//! 1. [`Simulator::send`] sends one of the events that were asked for, with its value, to the user's
//!    aircraft: at once, once, and in the order of the calls. It waits no longer than 20 ms.
//! 2. Without a connection, or for an event that was not asked for, it sends nothing and says so.
//!    Nothing is kept for a later connection and nothing is sent twice.
//! 3. That it was sent does not say that the simulator took it. The variables show that.
//! 4. Besides the events, and what asks for the variables, nothing is sent and nothing is changed: no
//!    file, no setting, no position of the aircraft.
//!
//! # The keys
//!
//! 1. The simulator tells of every key event whose name is in [`Wanted::keys`], from whatever it comes: a
//!    knob in its cockpit, a keyboard, another program. [`Heard::Key`] hands it on with the value
//!    that came, in its place among the frames.
//! 2. It is taken from nobody: the simulator does with it what it always does.
//! 3. An event that the way itself has sent is told like any other, if it is listened to.
//!
//! # What nobody sees
//!
//! Among the values is how the aircraft really lies and moves. Only this crate reads them, and
//! hands on what an instrument would have measured. So a way neither writes a value into a log or
//! an error, nor lets anybody else have one. It may write names of variables.

use std::error::Error;
use std::fmt;
use std::time::Duration;

/// A variable of the simulator.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Variable {
    /// Its name, with its index if it has one, as `GENERAL ENG RPM:1`.
    pub name: String,
    /// The unit it is asked for in, as the simulator calls it.
    pub unit: &'static str,
}

/// What is wanted of the simulator.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Wanted {
    /// The variables, each once. The values of a frame are in this order.
    pub variables: Vec<Variable>,
    /// The names of the events that may be sent.
    pub events: Vec<&'static str>,
    /// The names of the events that are listened to.
    pub keys: Vec<&'static str>,
}

/// An event with its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// Its name.
    pub name: &'static str,
    /// The number that goes with it. One below zero is there in the two's complement.
    pub value: u32,
}

/// What the simulator told in one of its frames.
///
/// The values can be put in and not taken out, and [`Debug`](fmt::Debug) only counts them.
#[derive(Clone, PartialEq, Default)]
pub struct Frame {
    /// The simulator runs a flight, as it says itself. Not so while it loads one.
    pub runs: Option<bool>,
    /// The flight is paused in any way, as the simulator says itself.
    pub paused: Option<bool>,
    /// The title of the aircraft.
    pub aircraft: Option<String>,
    values: Vec<Option<f64>>,
}

impl Frame {
    /// A frame with `values` in the order of [`Wanted::variables`], and nothing known of the state.
    #[must_use]
    pub const fn new(values: Vec<Option<f64>>) -> Self {
        Self {
            runs: None,
            paused: None,
            aircraft: None,
            values,
        }
    }

    pub(crate) fn values(&self) -> &[Option<f64>] {
        &self.values
    }
}

impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Frame")
            .field("runs", &self.runs)
            .field("paused", &self.paused)
            .field("aircraft", &self.aircraft)
            .field("values", &self.values.len())
            .finish()
    }
}

/// What is heard of the simulator.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    /// Nothing new, in all the time that was to be waited.
    Nothing,
    /// The simulator is there. What was heard before belongs to another run of it, or to another
    /// connection.
    Met,
    /// One of its frames.
    Frame(Frame),
    /// How long it has run as its clock says, seconds, beside the frames.
    Clock(f64),
    /// One of the events that are listened to has come to the simulator.
    Key(Event),
    /// The simulator has ended, or the connection has.
    Gone,
}

/// Why an event was not sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("nothing was sent to the simulator")]
pub struct NotSent;

/// A way to the simulator, as this module describes it.
pub trait Simulator {
    /// Why it cannot go on.
    type Error: Error + Send + Sync + 'static;

    /// Says what is `wanted` of the simulator. It does not wait for the simulator.
    fn ask(&mut self, wanted: Wanted);

    /// The next thing that is heard. When something is waiting it comes at once; else this waits for it,
    /// for `patience` at most and not longer because the simulator is not there. With no
    /// patience at all it only looks.
    ///
    /// # Errors
    ///
    /// When the way cannot be used any more.
    fn next_blocking(&mut self, patience: Duration) -> Result<Heard, Self::Error>;

    /// Sends `event` once.
    ///
    /// # Errors
    ///
    /// When it was not sent, and never will be.
    fn send(&mut self, event: Event) -> Result<(), NotSent>;
}
