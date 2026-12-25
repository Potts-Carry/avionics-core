// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Writes a recording.

use std::io::Write;

use avionics_base::step::{Event, Happening};
use avionics_base::time::Time;

use crate::code::{write_head, write_row};
use crate::digest::digest_of;
use crate::error::RecordError;
use crate::head::Head;
use crate::row::{Cells, Input, Output, Row, Step};

/// Every step whose number is a multiple of this holds all outputs.
const WHOLE_EVERY: u64 = 50;

/// Writes down what a deck is given and what it answers. The host calls it beside the deck, in
/// the same order.
#[derive(Debug)]
pub struct Recorder<W> {
    out: W,
    head: Head,
    /// The steps up to here, without those that a rewind took back.
    steps: u64,
    /// The outputs of the last step. None at the start and after a rewind.
    last: Option<Cells>,
    is_over: bool,
}

impl<W: Write> Recorder<W> {
    /// Begins a recording when the deck gets its power.
    pub fn begin(mut out: W, head: Head) -> Result<Self, RecordError> {
        write_head(&mut out, &head)?;
        Ok(Self {
            out,
            head,
            steps: 0,
            last: None,
            is_over: false,
        })
    }

    fn put(&mut self, row: &Row) -> Result<(), RecordError> {
        if self.is_over {
            return Err(RecordError::Over);
        }
        write_row(&mut self.out, row)
    }

    /// Something happened. A rewind goes to [`rewind`](Self::rewind).
    pub fn event(&mut self, event: Event) -> Result<(), RecordError> {
        if event.what == Happening::Rewind {
            let unfit = "a rewind has to say which step it goes to";
            return Err(RecordError::Unfit(unfit.to_owned()));
        }
        self.put(&Row::Event(event))
    }

    /// The deck was given a command, in its written form.
    pub fn command(&mut self, command: &[u8]) -> Result<(), RecordError> {
        self.put(&Row::Command(command.to_vec()))
    }

    /// The deck was given what was measured.
    pub fn input(&mut self, input: &Input) -> Result<(), RecordError> {
        self.head.check_input(input)?;
        self.put(&Row::Input(input.clone()))
    }

    /// The deck was stepped at `now` and has these `outputs`. The number of the step, from 1,
    /// which a rewind names.
    pub fn step(&mut self, now: Time, outputs: &[Output]) -> Result<u64, RecordError> {
        let cells = self.head.cells(outputs)?;
        let number = self.steps.saturating_add(1);
        let last = self.last.take();
        let last = last.filter(|_| !number.is_multiple_of(WHOLE_EVERY));
        let is_whole = last.is_none();
        let last = last.unwrap_or_default();
        let changed = cells
            .iter()
            .filter(|(place, cell)| last.get(place) != Some(cell));
        let changed = changed.map(|(place, cell)| (*place, Some(*cell)));
        let gone = last.keys().filter(|place| !cells.contains_key(place));
        let gone = gone.map(|place| (*place, None));
        self.put(&Row::Step(Step {
            now,
            digest: digest_of(&cells),
            is_whole,
            cells: changed.chain(gone).collect(),
        }))?;
        self.steps = number;
        self.last = Some(cells);
        Ok(number)
    }

    /// The deck has got back the state it had after the step `to`; 0 is the state in which it
    /// started. None is a state from before the recording, which ends it. Whether it goes on.
    pub fn rewind(&mut self, event: Event, to: Option<u64>) -> Result<bool, RecordError> {
        let Some(to) = to else {
            self.put(&Row::End)?;
            self.is_over = true;
            return Ok(false);
        };
        if to > self.steps || event.what != Happening::Rewind {
            let unfit = format!("a rewind to step {to} of {}", self.steps);
            return Err(RecordError::Unfit(unfit));
        }
        self.put(&Row::Rewind(event, to))?;
        self.steps = to;
        self.last = None;
        Ok(true)
    }

    /// Ends the recording and gives back what it was written to.
    pub fn finish(mut self) -> Result<W, RecordError> {
        if !self.is_over {
            self.put(&Row::End)?;
        }
        self.out.flush()?;
        Ok(self.out)
    }
}
