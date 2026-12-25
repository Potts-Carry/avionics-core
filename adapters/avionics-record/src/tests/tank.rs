// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A tank that flows out, with doors and a low light.

use avionics_base::readings::State;
use avionics_base::step::{Clock, Event, Happening, Seed};
use avionics_base::time::Time;

use crate::{Body, Deck, DeckError, Form, Head, Input, Named, Output, Place};

/// How much flows in a second.
pub const FLOW: Place = Place::of(0);
/// How many doors there are.
pub const DOORS: Place = Place::of(1);
/// The list of them.
pub const DOOR: u16 = 2;
/// What somebody has written.
pub const NOTE: Place = Place::of(3);

const LEFT: u16 = 0;
const IS_LOW: u16 = 1;
const OPEN: u16 = 2;
const HEARD: u16 = 3;

pub fn names(names: &[(&str, Form)]) -> Vec<Named> {
    let names = names.iter();
    names
        .map(|(name, form)| Named {
            name: (*name).to_owned(),
            form: *form,
        })
        .collect()
}

pub fn head() -> Head {
    Head {
        deck: "tank".to_owned(),
        revision: "1".to_owned(),
        seed: Seed(7),
        step_micros: 20_000,
        data: vec![("doors".to_owned(), [9; 32])],
        inputs: names(&[
            ("flow_kg_s", Form::Number),
            ("doors", Form::Whole),
            ("door", Form::Flag),
            ("note", Form::Bytes),
        ]),
        outputs: names(&[
            ("left_kg", Form::Number),
            ("is_low", Form::Flag),
            ("open", Form::Flag),
            ("heard", Form::Whole),
        ]),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tank {
    clock: Clock,
    flow: f64,
    left: f64,
    doors: Vec<bool>,
    heard: u64,
}

impl Deck for Tank {
    fn start(head: &Head) -> Result<Self, DeckError> {
        // This one has its names in one order only.
        if head.outputs != self::head().outputs {
            return Err(DeckError("a name is not known".to_owned()));
        }
        Ok(Self {
            clock: Clock::new(),
            flow: 0.0,
            left: 100.0,
            doors: Vec::new(),
            heard: head.seed.0,
        })
    }

    fn event(&mut self, event: &Event) {
        if event.what == Happening::PowerOff {
            self.flow = 0.0;
        }
        self.heard = self.heard * 31 + event.number.get();
    }

    fn command(&mut self, command: &[u8]) -> Result<(), DeckError> {
        let text = String::from_utf8_lossy(command);
        let left = text.strip_prefix("set ").and_then(|left| left.parse().ok());
        self.left = left.ok_or_else(|| DeckError(format!("no command: {text}")))?;
        Ok(())
    }

    fn input(&mut self, input: &Input) -> Result<(), DeckError> {
        match &input.body {
            Body::Bytes(note) => self.heard += note.len() as u64,
            Body::Bits(bits) if input.place == FLOW => self.flow = f64::from_bits(*bits),
            Body::Bits(bits) if input.place == DOORS => self.doors.resize(*bits as usize, false),
            Body::Bits(bits) => self.doors[usize::from(input.place.index)] = *bits != 0,
        }
        Ok(())
    }

    fn step(&mut self, now: Time) -> Result<(), DeckError> {
        let tick = self.clock.tick(now);
        let tick = tick.map_err(|error| DeckError(error.to_string()))?;
        self.left -= self.flow * tick.since_last().unwrap_or_default().as_secs_f64();
        Ok(())
    }

    fn outputs(&self, each: &mut dyn FnMut(Output)) {
        let valid = State::Valid;
        // In another order than the head, which must not matter.
        each(Output::whole(Place::of(HEARD), valid, self.heard));
        for (index, is_open) in self.doors.iter().enumerate() {
            let place = Place::entry(OPEN, index).expect("a short list");
            each(Output::flag(place, valid, *is_open));
        }
        each(Output::flag(Place::of(IS_LOW), valid, self.left < 50.0));
        each(Output::number(Place::of(LEFT), valid, self.left));
    }
}
