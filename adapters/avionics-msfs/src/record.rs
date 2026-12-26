// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the simulator's variables were in one frame.

use std::fmt;

use crate::installation::Installation;
use crate::names::{self, Name};
use crate::simulator::Frame;

/// What the simulator says of a thing that can be out of order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Condition {
    /// It works.
    Works,
    /// It has failed.
    Failed,
    /// It shows nothing.
    Blank,
}

/// What the simulator told in one frame. The values cannot be read, since how the aircraft really
/// lies and moves is among them: [`Sensors`](crate::Sensors) make readings of it.
#[derive(Clone, PartialEq)]
pub struct Record {
    values: Vec<(String, Option<f64>)>,
    /// How long the flight had lasted, in microseconds.
    clock: Option<u64>,
    /// It is the first of another flight.
    begins: bool,
}

impl Record {
    /// Takes `frame`, whose values were asked for by what is `fitted`. A value that is not in it
    /// is as one that the simulator does not know.
    pub(crate) fn read(frame: &Frame, fitted: &Installation) -> Self {
        let asked = names::all(fitted).into_iter().map(|variable| variable.name);
        let told = frame
            .values()
            .iter()
            .copied()
            .chain(std::iter::repeat(None));
        Self {
            values: asked.zip(told).collect(),
            clock: None,
            begins: false,
        }
    }

    /// Says how long the flight had lasted, in microseconds, and whether it begins with this.
    pub(crate) const fn is_of(&mut self, clock: u64, begins: bool) {
        self.clock = Some(clock);
        self.begins = begins;
    }

    /// How long the flight had lasted, in microseconds.
    #[must_use]
    pub const fn clock(&self) -> Option<u64> {
        self.clock
    }

    pub(crate) const fn begins(&self) -> bool {
        self.begins
    }

    /// What was told for `name`, be it a number or not.
    pub(crate) fn value(&self, name: Name) -> Option<f64> {
        self.named(name.0)
    }

    /// What was told for `name` of the thing with this `number`.
    pub(crate) fn of(&self, name: Name, number: u32) -> Option<f64> {
        self.named(&names::of(name, number))
    }

    fn named(&self, name: &str) -> Option<f64> {
        let found = self.values.iter().find(|(asked, _)| asked == name);
        found.and_then(|(_, value)| *value)
    }

    /// What the fault `name` says. Where the simulator has no such variable nothing is known to
    /// be broken. A number without a meaning is a fault.
    pub(crate) fn condition(&self, name: Name) -> Condition {
        match self.value(name) {
            None | Some(0.0) => Condition::Works,
            Some(2.0) => Condition::Blank,
            Some(_) => Condition::Failed,
        }
    }
}

impl fmt::Debug for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let known = self.values.iter().filter(|(_, value)| value.is_some());
        f.debug_struct("Record")
            .field("asked", &self.values.len())
            .field("known", &known.count())
            .finish()
    }
}
