// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The connection beside a stand-in for the simulator.

use std::net::TcpListener;
use std::time::{Duration, Instant};

use super::port::Port;
use crate::{Broken, Connection, HIGHEST, Heard, List, Message, Order, Period};

/// Longer than anything here takes, even on a busy computer.
const LONG: Duration = Duration::from_secs(20);
/// The wait for a message.
const PATIENCE: Duration = Duration::from_millis(20);
/// The numbers of the list and of its request, and of the events.
const FLIGHT: u32 = 1;
const TUNE: u32 = 1;
const PAUSED: u32 = 102;

/// What is asked for. The aircraft does not have the last one.
fn flight() -> List {
    let numbers = [
        ("SIMULATION TIME", "seconds"),
        ("AIRSPEED INDICATED", "knots"),
        ("TURB ENG ITT:1", "celsius"),
    ];
    List::of(numbers.map(|(name, unit)| (name.to_owned(), unit)))
}

fn greeting() -> Vec<Order> {
    let mut greeting = vec![Order::open("Deck")];
    let flight = flight();
    greeting.extend(
        flight
            .iter()
            .map(|(datum, variable, kind)| Order::define(FLIGHT, datum, variable, kind)),
    );
    greeting.extend([
        Order::name_event(TUNE, "COM_RADIO_SET_HZ"),
        Order::subscribe(PAUSED, "Pause_EX1"),
        Order::request(FLIGHT, FLIGHT, Period::SimFrame),
    ]);
    greeting
}

/// A deck and the simulator.
struct Together {
    port: Port,
    connection: Connection,
}

impl Together {
    fn at(port: Port) -> Self {
        let connection = Connection::at(port.address(), greeting()).unwrap();
        Self { port, connection }
    }

    fn connected() -> Self {
        let mut together = Self::at(Port::start());
        together.meet();
        together
    }

    /// Goes on until something is heard that is `wanted`, and gives it.
    fn until(&mut self, wanted: impl Fn(&Heard) -> bool) -> Heard {
        let began = Instant::now();
        loop {
            self.port.attend();
            let heard = self.connection.next_blocking(PATIENCE);
            if wanted(&heard) {
                return heard;
            }
            assert!(began.elapsed() < LONG, "it never came; last was {heard:?}");
        }
    }

    /// Goes on until the simulator has let the deck in and knows all that it wants.
    fn meet(&mut self) {
        let first = self.until(|heard| *heard != Heard::Nothing);
        let is_open =
            matches!(&first, Heard::Message(Message::Open { name, .. }) if name == "SunRise");
        assert!(is_open, "{first:?}");
        let began = Instant::now();
        while !self.port.is_asked() {
            assert!(began.elapsed() < LONG, "it never asked");
            self.port.attend();
        }
    }

    /// The airspeed that the simulator tells of in a frame.
    fn airspeed(&mut self, knots: f64) -> Option<f64> {
        let variables = [("SIMULATION TIME", 40.0), ("AIRSPEED INDICATED", knots)];
        let variables = variables.map(|(name, value)| (name.to_owned(), value));
        self.port.variables = variables.into();
        self.port.send();
        let heard = self.until(|heard| matches!(heard, Heard::Message(Message::Data(_))));
        let Heard::Message(Message::Data(data)) = heard else {
            panic!("{heard:?}");
        };
        assert_eq!(data.request, FLIGHT);
        let values = flight().read(data.count, &data.values);
        assert_eq!(values.number("SIMULATION TIME"), Some(40.0));
        assert_eq!(values.number("TURB ENG ITT:1"), None, "it is not there");
        values.number("AIRSPEED INDICATED")
    }
}

#[test]
fn what_was_asked_for_is_heard_in_every_frame() {
    let mut together = Together::connected();
    assert_eq!(together.airspeed(100.0), Some(100.0));
    assert_eq!(together.airspeed(101.5), Some(101.5));
}

#[test]
fn a_pause_is_heard_as_it_begins_and_as_it_ends() {
    let mut together = Together::connected();
    for (paused, value) in [(true, 1), (false, 0)] {
        together.port.pause(paused);
        let event = Heard::Message(Message::Event {
            event: PAUSED,
            value,
        });
        together.until(|heard| *heard == event);
    }
}

#[test]
fn a_simulator_may_be_started_later() {
    let address = Port::start().address();
    let mut connection = Connection::at(address, greeting()).unwrap();
    for _ in 0..3 {
        assert_eq!(connection.next_blocking(PATIENCE), Heard::Nothing);
    }
    let order = Order::send_event(TUNE, "tune", 1, HIGHEST);
    assert!(!connection.send_blocking(&[order], PATIENCE));
    let port = Port::on(TcpListener::bind(address).unwrap());
    let mut together = Together { port, connection };
    together.meet();
    assert_eq!(together.airspeed(100.0), Some(100.0));
}

#[test]
fn a_simulator_that_is_started_again_is_found_again() {
    for orderly in [true, false] {
        let mut together = Together::connected();
        together.port.start_again(orderly);
        together.until(|heard| *heard == Heard::Gone);
        // It is told once: the next that is heard is the new simulator.
        together.meet();
        assert_eq!(together.airspeed(90.0), Some(90.0));
    }
}

#[test]
fn a_connection_that_breaks_is_made_anew() {
    let mut together = Together::connected();
    together.port.cut_off();
    together.until(|heard| *heard == Heard::Gone);
    together.meet();
}

#[test]
fn a_simulator_on_another_computer_is_not_called() {
    let elsewhere = ([192, 0, 2, 1], 500).into();
    let refused = Connection::at(elsewhere, greeting());
    assert!(matches!(refused, Err(Broken::Elsewhere { address }) if address == elsewhere));
    let refused = crate::call_blocking(elsewhere, &[]);
    assert!(matches!(refused, Err(Broken::Elsewhere { address }) if address == elsewhere));
}

/// The program ends with frames unread.
#[test]
fn the_last_order_comes_to_the_simulator() {
    let mut together = Together::connected();
    together.airspeed(100.0);
    for _ in 0..50 {
        together.port.send();
    }
    let order = Order::send_event(TUNE, "COM_RADIO_SET_HZ", 121_500_000, HIGHEST);
    assert!(together.connection.send_blocking(&[order], LONG));
    let Together {
        mut port,
        connection,
    } = together;
    drop(connection);
    let began = Instant::now();
    while port.keys.is_empty() {
        assert!(began.elapsed() < LONG, "the order was lost");
        port.attend();
    }
    let tuned = ("COM_RADIO_SET_HZ".to_owned(), 121_500_000);
    assert_eq!(port.keys, [tuned]);
}
