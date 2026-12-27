// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! SimConnect's messages as the bytes that go over its pipe or its socket.
//!
//! Every number is little-endian. An order to the simulator begins with its own length, the
//! version of the protocol, the number of a function with the four highest bits set, and a
//! running number by which the simulator names the order when it cannot follow it. A message
//! from the simulator begins with its length, the version and its kind. Text has a fixed
//! length and is filled up with zeros.

#[cfg(test)]
mod tests;

use crate::error::WireError;

/// The version of the protocol that came with Microsoft Flight Simulator 2024.
pub(crate) const VERSION: u32 = 6;
/// What the simulator is told of the library a program was built with: the letters of the
/// release, its version and its build.
const LIBRARY: ([u8; 3], [u32; 4]) = (*b"RS\0", [12, 2, 282_174, 999]);
/// Set in the number of every function.
const FUNCTION: u32 = 0xF000_0000;
/// The object that is the aircraft the user flies.
pub(crate) const USER: u32 = 0;
/// Length of most texts.
const NAME: usize = 256;
/// The bytes before the body of a message from the simulator.
const HEADER: usize = 12;
/// No message is longer: the simulator sends 64 KiB at most.
const LONGEST: usize = 1 << 20;
/// The highest priority of a group of events: it hears of them before all others.
pub const HIGHEST: u32 = 1;
/// A priority below that and above the simulator's own.
#[cfg(any(test, feature = "connection"))]
pub const BELOW: u32 = 1_900_000_000;
/// An event is sent with a priority in place of its group.
const GROUP_IS_PRIORITY: u32 = 0x10;

/// How a value is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A number of 64 bits.
    Number,
    /// A text of 32 bytes.
    Text,
}

impl Kind {
    /// The number SimConnect has for it.
    const fn code(self) -> u32 {
        match self {
            Self::Number => 4,
            Self::Text => 6,
        }
    }

    /// The bytes it takes.
    pub(crate) const fn length(self) -> usize {
        match self {
            Self::Number => 8,
            Self::Text => 32,
        }
    }
}

/// How often data is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    /// With every step of the simulation.
    SimFrame = 3,
    /// Once a second.
    Second = 4,
}

/// Something the simulator is asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    function: u32,
    body: Vec<u8>,
    about: String,
}

impl Order {
    fn new(function: u32, about: impl Into<String>) -> Self {
        Self {
            function,
            body: Vec::new(),
            about: about.into(),
        }
    }

    fn number(mut self, number: u32) -> Self {
        self.body.extend(number.to_le_bytes());
        self
    }

    fn text(mut self, text: &str, length: usize) -> Self {
        // One zero at least ends it.
        let kept = text.bytes().take(length.saturating_sub(1));
        let end = self.body.len() + length;
        self.body.extend(kept);
        self.body.resize(end, 0);
        self
    }

    fn bytes(mut self, bytes: &[u8]) -> Self {
        self.body.extend(bytes);
        self
    }

    /// Asks to be let in, as the program `name`. It is the first of all orders.
    #[must_use]
    pub fn open(name: &str) -> Self {
        let (letters, version) = LIBRARY;
        let order = Self::new(0x01, "open")
            .text(name, NAME)
            .number(0)
            .bytes(&[0])
            .bytes(&letters);
        version.into_iter().fold(order, Self::number)
    }

    /// Gives the key event `name` the number `event` here.
    #[must_use]
    pub fn name_event(event: u32, name: &str) -> Self {
        Self::new(0x04, name).number(event).text(name, NAME)
    }

    /// Sends the event `event`, which is `name`, to the user's aircraft. The groups of this
    /// `priority` and of those below hear of it, be they this program's own.
    #[must_use]
    pub fn send_event(event: u32, name: &str, value: u32, priority: u32) -> Self {
        Self::new(0x05, name)
            .number(USER)
            .number(event)
            .number(value)
            .number(priority)
            .number(GROUP_IS_PRIORITY)
    }

    /// Asks to be told in the group `group` whenever the event `event`, which is `name`, comes
    /// to the simulator. It goes on to all others.
    #[cfg(any(test, feature = "connection"))]
    #[must_use]
    pub fn hear_event(group: u32, event: u32, name: &str) -> Self {
        const FOR_OTHERS_TOO: u32 = 0;
        Self::new(0x07, name)
            .number(group)
            .number(event)
            .number(FOR_OTHERS_TOO)
    }

    /// Gives the group `group` of events this `priority`.
    #[cfg(any(test, feature = "connection"))]
    #[must_use]
    pub fn rank_group(group: u32, priority: u32) -> Self {
        Self::new(0x09, "the priority of a group")
            .number(group)
            .number(priority)
    }

    /// Adds the variable `name` in `unit` to the list `list`, where it has the number `datum`.
    #[must_use]
    pub fn define(list: u32, datum: u32, (name, unit): (&str, &str), kind: Kind) -> Self {
        Self::new(0x0C, name)
            .number(list)
            .text(name, NAME)
            .text(unit, NAME)
            .number(kind.code())
            .bytes(&0.0_f32.to_le_bytes())
            .number(datum)
    }

    /// Asks for what is on the list `list`, each value after its number, of the user's
    /// aircraft.
    #[must_use]
    pub fn request(request: u32, list: u32, period: Period) -> Self {
        const TAGGED: u32 = 2;
        Self::new(0x0E, "the data")
            .number(request)
            .number(list)
            .number(USER)
            .number(period as u32)
            .number(TAGGED)
            .number(0)
            .number(0)
            .number(0)
    }

    /// Asks once for what is on the list `list` of every aircraft within `metres`. Unlike the
    /// other requests this one has no room for flags, so the values come without numbers:
    /// [`List::read_in_order`](crate::List::read_in_order) reads them.
    #[cfg(any(test, feature = "connection"))]
    #[must_use]
    pub fn request_aircraft(request: u32, list: u32, metres: u32) -> Self {
        const AIRCRAFT: u32 = 2;
        Self::new(0x0F, "the aircraft around")
            .number(request)
            .number(list)
            .number(metres)
            .number(AIRCRAFT)
    }

    /// Puts the variables of the list `list`, which are `about` something, where `values` says. All
    /// of the list are set, in its order.
    #[cfg(any(test, feature = "connection"))]
    #[must_use]
    pub fn set(list: u32, values: &[f64], about: &str) -> Self {
        let bytes: Vec<u8> = values
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        Self::new(0x10, about)
            .number(list)
            .number(USER)
            .number(0)
            .number(1)
            .number(length_of(&bytes) / 8)
            .bytes(&bytes)
    }

    /// Asks to be told of the system event `name`, as `event`.
    #[must_use]
    pub fn subscribe(event: u32, name: &str) -> Self {
        Self::new(0x17, name).number(event).text(name, NAME)
    }

    /// What it is about, for a log.
    #[must_use]
    pub fn about(&self) -> &str {
        &self.about
    }

    /// The bytes that are sent, with the running number `sequence`.
    #[must_use]
    pub fn packet(&self, sequence: u32) -> Vec<u8> {
        let length = length_of(&self.body).saturating_add(16);
        let header = [length, VERSION, FUNCTION | self.function, sequence];
        let mut packet: Vec<u8> = header.iter().flat_map(|word| word.to_le_bytes()).collect();
        packet.extend(&self.body);
        packet
    }
}

fn length_of(bytes: &[u8]) -> u32 {
    u32::try_from(bytes.len()).unwrap_or(u32::MAX)
}

/// What came from the simulator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// It has let the program in.
    Open {
        /// The simulator, by its name.
        name: String,
        /// Its version and its build.
        version: [u32; 4],
    },
    /// It is being closed.
    Quit,
    /// It could not follow an order.
    Refused {
        /// Why, as SimConnect numbers it.
        reason: u32,
        /// The running number of the order.
        sequence: u32,
    },
    /// Something has happened.
    Event {
        /// The number the event has here.
        event: u32,
        /// What is told of it.
        value: u32,
    },
    /// The values of the variables on a list.
    Data(Data),
    /// A message that is of no use here, by its kind.
    Other(u32),
}

/// The values of the variables on a list, of one object.
#[cfg_attr(
    not(feature = "connection"),
    allow(
        dead_code,
        reason = "which object it is matters to those who ask for others"
    )
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Data {
    /// Which request it answers.
    pub request: u32,
    /// The object.
    pub object: u32,
    /// Its place among the objects that are told of, from one, and how many those are.
    pub entry: [u32; 2],
    /// How many values there are.
    pub count: u32,
    /// The values, each after its number, but for those of the aircraft around.
    pub values: Vec<u8>,
}

/// Bytes that are read from their beginning.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reader<'a>(pub(crate) &'a [u8]);

impl<'a> Reader<'a> {
    pub(crate) fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(taken)
    }

    pub(crate) fn number(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    pub(crate) fn real(&mut self) -> Option<f64> {
        Some(f64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }

    /// A text in a field of `length` bytes, which a zero ends.
    pub(crate) fn text(&mut self, length: usize) -> Option<String> {
        let field = self.take(length)?;
        let text = field.split(|byte| *byte == 0).next().unwrap_or_default();
        Some(String::from_utf8_lossy(text).into_owned())
    }
}

impl Message {
    /// Reads the message of this `kind` with this `body`; none when it is too short.
    fn read(kind: u32, body: &[u8]) -> Option<Self> {
        let mut body = Reader(body);
        Some(match kind {
            1 => Self::Refused {
                reason: body.number()?,
                sequence: body.number()?,
            },
            2 => {
                let name = body.text(NAME)?;
                let mut part = || body.number();
                let version = [part()?, part()?, part()?, part()?];
                Self::Open { name, version }
            }
            3 => Self::Quit,
            4 | 6 => {
                // The group comes first. The events of all have numbers of their own here.
                body.number()?;
                Self::Event {
                    event: body.number()?,
                    value: body.number()?,
                }
            }
            8 | 9 => {
                let (request, object) = (body.number()?, body.number()?);
                // The list and the flags are those that were asked for.
                body.take(8)?;
                Self::Data(Data {
                    request,
                    object,
                    entry: [body.number()?, body.number()?],
                    count: body.number()?,
                    values: body.0.to_vec(),
                })
            }
            other => Self::Other(other),
        })
    }
}

/// Puts together the messages, which come in pieces.
#[derive(Debug, Clone, Default)]
pub struct Inbox {
    waiting: Vec<u8>,
}

impl Inbox {
    /// Takes the `bytes` that came.
    pub fn receive(&mut self, bytes: &[u8]) {
        self.waiting.extend(bytes);
    }

    /// The next message that is there as a whole.
    ///
    /// # Errors
    ///
    /// When what came is not SimConnect's. Nothing that follows can be read then.
    pub fn next_message(&mut self) -> Result<Option<Message>, WireError> {
        let Some(length) = Reader(&self.waiting).number() else {
            return Ok(None);
        };
        let length = length as usize;
        if !(HEADER..=LONGEST).contains(&length) {
            return Err(WireError::Length { length });
        }
        // The version follows the length.
        let Some(packet) = self.waiting.get(8..length) else {
            return Ok(None);
        };
        let mut packet = Reader(packet);
        let kind = packet.number().unwrap_or_default();
        let message = Message::read(kind, packet.0).ok_or(WireError::CutOff { kind, length })?;
        self.waiting.drain(..length);
        Ok(Some(message))
    }
}
