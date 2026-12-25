// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What happens to the deck from outside: power that goes and comes, a rewind, another clock.

use crate::readings::Unit;
use crate::time::Time;

/// The number of an event. It only grows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct EventNumber(u64);

impl EventNumber {
    /// Before the first event.
    pub const NONE: Self = Self(0);

    /// The number itself, for a recording or a link.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    /// The number that a recording or a link gives.
    #[must_use]
    pub const fn from_recorded(number: u64) -> Self {
        Self(number)
    }
}

/// To whom it happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Of {
    /// To all of the deck.
    Deck,
    /// To one unit.
    Unit(Unit),
}

/// What happens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Happening {
    /// It gets power.
    PowerOn,
    /// It loses its power. No step belongs to that.
    PowerOff,
    /// The simulator has gone back, and the state of the avionics with it.
    Rewind,
    /// The clock of the simulator counts from elsewhere.
    ClockSet,
}

/// An event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Event {
    /// Its number.
    pub number: EventNumber,
    /// When it happened.
    pub at: Time,
    /// To whom.
    pub of: Of,
    /// What.
    pub what: Happening,
}

/// Numbers the events. The host has it outside of what a rewind puts back, or a number would
/// come twice.
#[derive(Debug, Default)]
pub struct Events {
    last: EventNumber,
}

impl Events {
    /// Before the first event.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last: EventNumber::NONE,
        }
    }

    /// The next event.
    #[must_use]
    pub const fn happen(&mut self, at: Time, of: Of, what: Happening) -> Event {
        self.last = EventNumber(self.last.0.saturating_add(1));
        Event {
            number: self.last,
            at,
            of,
            what,
        }
    }

    /// The number of the last one, under which an adapter hands over what it measures.
    #[must_use]
    pub const fn last(&self) -> EventNumber {
        self.last
    }
}

/// What an adapter hands over, with the number of the event it knew last. The instant alone does
/// not tell what is too old: after a rewind from 100 s to 40 s a message of 100 s would look
/// like one to come.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandedOver<T> {
    under: EventNumber,
    body: T,
}

impl<T> HandedOver<T> {
    /// `body`, measured after the event `under` and before the next.
    #[must_use]
    pub const fn new(under: EventNumber, body: T) -> Self {
        Self { under, body }
    }
}

/// A hand-over or an event whose number does not fit the last event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OtherNumber {
    /// Its number.
    pub under: EventNumber,
    /// The number of the last event.
    pub last: EventNumber,
}

impl core::fmt::Display for OtherNumber {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let Self { under, last } = self;
        write!(f, "number {} does not fit event {}", under.0, last.0)
    }
}

impl core::error::Error for OtherNumber {}

/// Lets in what was measured after the last event.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gate {
    last: EventNumber,
}

impl Gate {
    /// Before the first event.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last: EventNumber::NONE,
        }
    }

    /// Hears of an event. One that is not newer than the last is refused.
    pub fn hear(&mut self, event: &Event) -> Result<(), OtherNumber> {
        if event.number <= self.last {
            return Err(OtherNumber {
                under: event.number,
                last: self.last,
            });
        }
        self.last = event.number;
        Ok(())
    }

    /// What was handed over, unless there was an event in between.
    pub fn take<T>(&self, handed: HandedOver<T>) -> Result<T, OtherNumber> {
        if handed.under != self.last {
            return Err(OtherNumber {
                under: handed.under,
                last: self.last,
            });
        }
        Ok(handed.body)
    }
}
