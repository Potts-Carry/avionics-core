// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a recording is made of, besides its head.

use std::collections::BTreeMap;

use avionics_base::readings::State;
use avionics_base::step::{Event, EventNumber};
use avionics_base::time::Time;

use crate::digest::Digest;
use crate::error::RecordError;

/// Where a value belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Place {
    /// The number of its name, which is the place of the name in the head, from 0.
    pub name: u16,
    /// Which entry it is where the name is a list, from 0. How many entries there are is a
    /// value of its own.
    pub index: u16,
}

impl Place {
    /// Of a name that is no list.
    #[must_use]
    pub const fn of(name: u16) -> Self {
        Self { name, index: 0 }
    }

    /// Entry `index` of a list. One that has no number of two bytes is an error.
    pub fn entry(name: u16, index: usize) -> Result<Self, RecordError> {
        let too_long = |_| RecordError::Unfit(format!("a list has an entry {index}"));
        let index = u16::try_from(index).map_err(too_long)?;
        Ok(Self { name, index })
    }
}

/// What an input holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// A value of up to eight bytes; of a number the bits of an `f64`.
    Bits(u64),
    /// Anything else, in a written form that the deck defines.
    Bytes(Vec<u8>),
}

/// Something that was measured and given to the deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// What it is.
    pub place: Place,
    /// When it was measured.
    pub at: Time,
    /// The last event that whoever measured it knew of.
    pub under: EventNumber,
    /// Whether it can be trusted.
    pub state: State,
    /// The value.
    pub body: Body,
}

/// The state and the bits of an output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// Whether it can be trusted.
    pub state: State,
    /// The value; of a number the bits of an `f64`.
    pub bits: u64,
}

/// Something that the deck shows or commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Output {
    /// What it is.
    pub place: Place,
    /// Its state and value.
    pub cell: Cell,
}

impl Output {
    /// A number.
    #[must_use]
    pub const fn number(place: Place, state: State, value: f64) -> Self {
        Self::whole(place, state, value.to_bits())
    }

    /// A whole number, or the number of a choice.
    #[must_use]
    pub const fn whole(place: Place, state: State, bits: u64) -> Self {
        let cell = Cell { state, bits };
        Self { place, cell }
    }

    /// Yes or no.
    #[must_use]
    pub const fn flag(place: Place, state: State, is_on: bool) -> Self {
        Self::whole(place, state, is_on as u64)
    }
}

/// All outputs of a step, in the order of the names in the head and then of the entries.
pub type Cells = BTreeMap<Place, Cell>;

/// One step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Step {
    pub now: Time,
    /// Of all outputs.
    pub digest: Digest,
    /// It holds all outputs, not only those that have changed.
    pub is_whole: bool,
    /// The outputs; none for one that is not there any more.
    pub cells: Vec<(Place, Option<Cell>)>,
}

/// What happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Row {
    Event(Event),
    Input(Input),
    Command(Vec<u8>),
    Step(Step),
    /// The event, and the step after which the state was that which came back.
    Rewind(Event, u64),
    End,
}
