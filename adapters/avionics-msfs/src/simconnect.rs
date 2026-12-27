// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The way to the simulator over its own protocol.

use std::convert::Infallible;
use std::fmt;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use crate::connection::{self, Connection};
use crate::line::Broken;
use crate::list::List;
use crate::names::CLOCK;
use crate::simulator::{Event, Frame, Heard, NotSent, Simulator, Wanted};
use crate::wire::{Data, HIGHEST, Kind, Message, Order, Period};

/// The lists of variables, and the requests for what is on them.
const FLIGHT: u32 = 1;
const NAMES: u32 = 2;
/// The system events.
const RUNNING: u32 = 1;
const PAUSED: u32 = 2;
/// The events that may be sent are numbered from here, and behind them those that are listened to.
const EVENTS: u32 = 3;
/// The group of the events that are listened to. It hears of them before anybody can take one away,
/// and takes none itself.
const KEYS: u32 = 1;
/// The title of the aircraft. It comes once a second with the clock, by which a simulator that sends
/// no frames is seen to fly on.
const TITLE: &str = "TITLE";
/// An event is waited for no longer.
const SENDING: Duration = Duration::from_millis(20);
/// So many messages that say nothing new are passed over in one go. So one that sends nothing else does
/// not hold anybody up.
const MOST_PASSED: usize = 1_024;

/// The way to the simulator over SimConnect's port.
///
/// It keeps to what [`simulator`](crate::simulator) says of a way. It has no error that would not pass by
/// itself: how a simulator says that it does not speak this version of the protocol is not known,
/// so that is waited out as if it were not there, and the log tells what came.
// What must not compile without the feature: every beginning of a way to the raw values.
#[cfg_attr(
    not(feature = "connection"),
    doc = "\n```compile_fail,E0432\nuse avionics_msfs::Connection;\n```"
)]
#[cfg_attr(
    not(feature = "connection"),
    doc = "\n```compile_fail,E0432\nuse avionics_msfs::call_blocking;\n```"
)]
#[cfg_attr(
    not(feature = "connection"),
    doc = "\n```compile_fail,E0432\nuse avionics_msfs::Inbox;\n```"
)]
pub struct SimConnect {
    address: SocketAddr,
    program: String,
    /// There is none until something is asked for.
    talk: Option<Talk>,
}

/// What is said over the connections, one after the other.
struct Talk {
    connection: Connection,
    flight: List,
    names: List,
    events: Vec<&'static str>,
    keys: Vec<(u32, &'static str)>,
    /// The simulator has let the program in.
    is_met: bool,
    runs: Option<bool>,
    paused: Option<bool>,
    aircraft: Option<String>,
}

/// It tells nothing of what came, as how the aircraft lies is in it.
impl fmt::Debug for SimConnect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let is_met = self.talk.as_ref().is_some_and(|talk| talk.is_met);
        f.debug_struct("SimConnect")
            .field("address", &self.address)
            .field("program", &self.program)
            .field("is_met", &is_met)
            .finish_non_exhaustive()
    }
}

impl SimConnect {
    /// The way to the simulator whose port is at `address`, for a program that calls itself `program`
    /// there. It calls nobody before something is asked for.
    ///
    /// # Errors
    ///
    /// [`Broken::Elsewhere`] when `address` is not on this computer.
    pub fn at(address: SocketAddr, program: impl Into<String>) -> Result<Self, Broken> {
        if !address.ip().is_loopback() {
            return Err(Broken::Elsewhere { address });
        }
        Ok(Self {
            address,
            program: program.into(),
            talk: None,
        })
    }
}

impl Simulator for SimConnect {
    type Error = Infallible;

    fn ask(&mut self, wanted: Wanted) {
        // The address was looked at already.
        self.talk = Talk::begin(self.address, &self.program, wanted).ok();
    }

    fn next_blocking(&mut self, patience: Duration) -> Result<Heard, Infallible> {
        let Some(talk) = &mut self.talk else {
            std::thread::sleep(patience);
            return Ok(Heard::Nothing);
        };
        Ok(talk.next_blocking(patience))
    }

    fn send(&mut self, event: Event) -> Result<(), NotSent> {
        self.talk.as_mut().ok_or(NotSent)?.send_blocking(event)
    }
}

impl Talk {
    fn begin(address: SocketAddr, program: &str, wanted: Wanted) -> Result<Self, Broken> {
        let variables = wanted.variables.into_iter();
        let flight = List::of(variables.map(|variable| (variable.name, variable.unit)));
        let names = List::of([(CLOCK.0.to_owned(), CLOCK.1)]).with(TITLE, "", Kind::Text);
        let events = wanted.events;
        let mut greeting = vec![Order::open(program)];
        for (list, variables) in [(FLIGHT, &flight), (NAMES, &names)] {
            let define = |(datum, variable, kind)| Order::define(list, datum, variable, kind);
            greeting.extend(variables.iter().map(define));
        }
        let named = (EVENTS..).zip(&events);
        greeting.extend(named.map(|(number, name)| Order::name_event(number, name)));
        let numbered = (EVENTS..).skip(events.len());
        let keys: Vec<_> = numbered.zip(wanted.keys).collect();
        for (number, name) in &keys {
            greeting.push(Order::name_event(*number, name));
            greeting.push(Order::hear_event(KEYS, *number, name));
        }
        if !keys.is_empty() {
            greeting.push(Order::rank_group(KEYS, HIGHEST));
        }
        greeting.extend([
            Order::subscribe(RUNNING, "Sim"),
            Order::subscribe(PAUSED, "Pause_EX1"),
            Order::request(FLIGHT, FLIGHT, Period::SimFrame),
            Order::request(NAMES, NAMES, Period::Second),
        ]);
        Ok(Self {
            connection: Connection::at(address, greeting)?,
            flight,
            names,
            events,
            keys,
            is_met: false,
            runs: None,
            paused: None,
            aircraft: None,
        })
    }

    fn next_blocking(&mut self, patience: Duration) -> Heard {
        let began = Instant::now();
        for _ in 0..MOST_PASSED {
            let left = patience.saturating_sub(began.elapsed());
            let news = match self.connection.next_blocking(left) {
                connection::Heard::Nothing => return Heard::Nothing,
                connection::Heard::Gone => self.end(),
                connection::Heard::Message(message) => self.take(message),
            };
            if let Some(heard) = news {
                return heard;
            }
        }
        Heard::Nothing
    }

    /// The connection has ended. Nobody hears of one in which the program was never let in.
    fn end(&mut self) -> Option<Heard> {
        self.runs = None;
        self.paused = None;
        self.aircraft = None;
        std::mem::take(&mut self.is_met).then_some(Heard::Gone)
    }

    /// Goes by `message`, and gives what it is to those who listen.
    fn take(&mut self, message: Message) -> Option<Heard> {
        match message {
            Message::Open { .. } => {
                let is_first = !std::mem::replace(&mut self.is_met, true);
                return is_first.then_some(Heard::Met);
            }
            Message::Event { event, value } => match event {
                RUNNING => self.runs = Some(value != 0),
                PAUSED => self.paused = Some(value != 0),
                _ => {
                    let key = self.keys.iter().find(|(number, _)| *number == event);
                    let (_, name) = key.filter(|_| self.is_met)?;
                    let name = *name;
                    return Some(Heard::Key(Event { name, value }));
                }
            },
            Message::Data(data) if data.request == FLIGHT && self.is_met => {
                return Some(Heard::Frame(self.frame(&data)));
            }
            Message::Data(data) if data.request == NAMES => {
                let names = self.names.read(data.count, &data.values);
                self.aircraft = names.word(TITLE).map(str::to_owned);
                return names
                    .number(CLOCK.0)
                    .filter(|_| self.is_met)
                    .map(Heard::Clock);
            }
            _ => {}
        }
        None
    }

    fn frame(&self, data: &Data) -> Frame {
        let mut frame = Frame::new(self.flight.read_numbers(data.count, &data.values));
        frame.runs = self.runs;
        frame.paused = self.paused;
        frame.aircraft.clone_from(&self.aircraft);
        frame
    }

    fn send_blocking(&mut self, event: Event) -> Result<(), NotSent> {
        let mut named = (EVENTS..).zip(&self.events);
        let asked = named.find(|(_, name)| **name == event.name);
        let (number, name) = asked.filter(|_| self.is_met).ok_or(NotSent)?;
        let order = Order::send_event(number, name, event.value, HIGHEST);
        let is_sent = self.connection.send_blocking(&[order], SENDING);
        is_sent.then_some(()).ok_or(NotSent)
    }
}
