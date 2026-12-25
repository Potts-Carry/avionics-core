// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a deck has to do to be recorded and flown again.

use avionics_base::step::Event;
use avionics_base::time::Time;

use crate::head::Head;
use crate::row::{Input, Output};

/// What a deck cannot make sense of, in words for whoever flies the recording again.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct DeckError(pub String);

/// A deck whose answers follow from what it is given. It asks no clock, draws no random number
/// and reads no file that the head does not name.
pub trait Deck: Sized {
    /// The deck when its power has just come on. The numbers of the names in inputs and
    /// outputs are their places in `head`, whose names are those of today. An error where the
    /// deck does not know one.
    fn start(head: &Head) -> Result<Self, DeckError>;

    /// Something happened to it from outside.
    fn event(&mut self, event: &Event);

    /// The crew or the host tells it something, in the written form that the deck defines for
    /// each of its commands. That it refuses to follow is no error; bytes that are no command
    /// are one.
    fn command(&mut self, command: &[u8]) -> Result<(), DeckError>;

    /// It is given something that was measured.
    fn input(&mut self, input: &Input) -> Result<(), DeckError>;

    /// One step.
    fn step(&mut self, now: Time) -> Result<(), DeckError>;

    /// Everything it shows and commands after a step, in any order.
    fn outputs(&self, each: &mut dyn FnMut(Output));
}
