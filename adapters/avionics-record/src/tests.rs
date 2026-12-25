// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A made-up deck that is recorded, damaged and flown again.

mod file;
mod flown;
mod names;
mod tank;

use avionics_base::readings::State;
use avionics_base::step::{Event, Events, Happening, Of};
use avionics_base::time::{STEP, Time};

use crate::{Body, Deck, Input, Names, Output, Place, RecordError, Recorder, Report, replay};
use tank::{Tank, head};

/// The deck and its recorder, as a host has them.
struct Flight {
    tank: Tank,
    recorder: Recorder<Vec<u8>>,
    events: Events,
    now: Time,
    /// The state after each step, the first one that in which it started.
    states: Vec<(Tank, Time)>,
}

impl Flight {
    fn begin() -> Self {
        let tank = Tank::start(&head()).expect("a deck");
        let recorder = Recorder::begin(Vec::new(), head()).expect("a recording");
        Self {
            states: vec![(tank.clone(), Time::START)],
            tank,
            recorder,
            events: Events::new(),
            now: Time::START,
        }
    }

    fn input(&mut self, place: Place, body: Body) {
        let input = Input {
            place,
            at: self.now,
            under: self.events.last(),
            state: State::Valid,
            body,
        };
        self.recorder.input(&input).expect("written");
        self.tank.input(&input).expect("taken");
    }

    fn flow(&mut self, per_s: f64) {
        self.input(tank::FLOW, Body::Bits(per_s.to_bits()));
    }

    /// The list of the doors, and how many there are.
    fn doors(&mut self, doors: &[bool]) {
        self.input(tank::DOORS, Body::Bits(doors.len() as u64));
        for (index, is_open) in doors.iter().enumerate() {
            let place = Place::entry(tank::DOOR, index).expect("a short list");
            self.input(place, Body::Bits(u64::from(*is_open)));
        }
    }

    fn command(&mut self, command: &str) {
        self.recorder.command(command.as_bytes()).expect("written");
        self.tank.command(command.as_bytes()).expect("a command");
    }

    fn event(&mut self, what: Happening) -> Event {
        self.events.happen(self.now, Of::Deck, what)
    }

    fn outputs(&self) -> Vec<Output> {
        let mut outputs = Vec::new();
        self.tank.outputs(&mut |output| outputs.push(output));
        outputs
    }

    fn step(&mut self) -> Result<u64, RecordError> {
        self.now = self.now.after(STEP);
        self.tank.step(self.now).expect("a step");
        let number = self.recorder.step(self.now, &self.outputs())?;
        self.states.push((self.tank.clone(), self.now));
        Ok(number)
    }

    fn steps(&mut self, count: usize) {
        for _ in 0..count {
            self.step().expect("written");
        }
    }

    /// Goes back to the state after the step `to`.
    fn rewind(&mut self, to: usize) {
        self.states.truncate(to + 1);
        (self.tank, self.now) = self.states[to].clone();
        let event = self.event(Happening::Rewind);
        let goes_on = self.recorder.rewind(event, Some(to as u64));
        assert!(goes_on.expect("written"));
        self.tank.event(&event);
    }

    fn end(self) -> Vec<u8> {
        self.recorder.finish().expect("written")
    }
}

/// Flies `file` again on the deck as it is.
fn again(file: &[u8]) -> Result<Report, RecordError> {
    let none = Names::default();
    replay::<Tank>(file, &head(), &none, &none)
}

/// The blocks of a file behind its mark: kind and body.
fn blocks(file: &[u8]) -> Vec<(u8, Vec<u8>)> {
    let mut rest = &file[12..];
    let mut blocks = Vec::new();
    while let [kind, a, b, c, d, behind @ ..] = rest {
        let length = u32::from_le_bytes([*a, *b, *c, *d]) as usize;
        blocks.push((*kind, behind[..length].to_vec()));
        rest = &behind[length..];
    }
    blocks
}
