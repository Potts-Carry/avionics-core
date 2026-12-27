// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The way over SimConnect's port, beside a stand-in for the simulator that reads the bytes.

use std::convert::Infallible;
use std::net::TcpListener;
use std::time::Instant;

use super::port::Port;
use super::*;
use crate::simulator::{Event, NotSent, Variable, Wanted};
use crate::{Broken, SimConnect};

/// Longer than anything here takes, even on a busy computer.
const LONG: Duration = Duration::from_secs(20);
const PATIENCE: Duration = Duration::from_millis(20);
const TUNE: Event = Event {
    name: "COM_RADIO_SET_HZ",
    value: 121_500_000,
};

/// The aircraft does not have the second.
fn wanted() -> Wanted {
    let variables = [
        ("AIRSPEED INDICATED", "knots"),
        ("TURB ENG ITT:1", "celsius"),
        ("PLANE PITCH DEGREES", "degrees"),
    ];
    let variables = variables.map(|(name, unit)| Variable {
        name: name.to_owned(),
        unit,
    });
    Wanted {
        variables: variables.into(),
        events: vec!["COM_STBY_RADIO_SET_HZ", TUNE.name],
        keys: vec!["HEADING_BUG_SET", "AP_ALT_VAR_SET_ENGLISH"],
    }
}

/// A deck and the simulator.
struct Together {
    port: Port,
    way: SimConnect,
}

impl Together {
    /// The simulator has let the deck in, and flies.
    fn met() -> Self {
        let port = Port::start();
        let mut way = SimConnect::at(port.address(), "Deck").unwrap();
        way.ask(wanted());
        let mut together = Self { port, way };
        assert_eq!(together.next(), Heard::Met);
        together.is_asked();
        together
    }

    /// The next thing that is heard.
    fn next(&mut self) -> Heard {
        let began = Instant::now();
        loop {
            self.port.attend();
            let Ok::<_, Infallible>(heard) = self.way.next_blocking(PATIENCE);
            if heard != Heard::Nothing {
                return heard;
            }
            assert!(began.elapsed() < LONG, "nothing came");
        }
    }

    fn is_asked(&mut self) {
        let began = Instant::now();
        while !self.port.is_asked() {
            assert!(began.elapsed() < LONG, "it never asked");
            self.port.attend();
        }
        let variables = [("AIRSPEED INDICATED", 100.0), ("PLANE PITCH DEGREES", -2.5)];
        let variables = variables.map(|(name, value)| (name.to_owned(), value));
        self.port.variables = variables.into();
    }

    fn frame(&mut self) -> Frame {
        self.port.send();
        match self.next() {
            Heard::Frame(frame) => frame,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_frame_has_the_values_in_the_order_in_which_they_were_asked_for() {
    let mut together = Together::met();
    let frame = together.frame();
    assert_eq!(frame.values(), [Some(100.0), None, Some(-2.5)]);
    // It is one frame for each of the simulator's.
    let Ok(heard) = together.way.next_blocking(PATIENCE);
    assert_eq!(heard, Heard::Nothing);
}

#[test]
fn a_number_is_handed_on_as_it_came() {
    let mut together = Together::met();
    for value in [f64::INFINITY, f64::NAN] {
        let name = "AIRSPEED INDICATED".to_owned();
        together.port.variables.insert(name, value);
        let told = together.frame().values()[0].unwrap();
        assert_eq!(told.to_bits(), value.to_bits());
    }
}

#[test]
fn a_frame_has_the_state_that_was_told_last_before_it() {
    let mut together = Together::met();
    let frame = together.frame();
    assert_eq!((frame.runs, frame.paused), (Some(true), Some(false)));
    assert_eq!(frame.aircraft, None, "it was not told of yet");
    together.port.pause(true);
    together.port.name("A light single");
    let frame = together.frame();
    assert_eq!((frame.runs, frame.paused), (Some(true), Some(true)));
    assert_eq!(frame.aircraft.as_deref(), Some("A light single"));
    together.port.system_event("Sim", 0);
    assert_eq!(together.frame().runs, Some(false));
}

#[test]
fn the_clock_is_told_once_a_second_beside_the_frames() {
    let mut together = Together::met();
    let clock = "SIMULATION TIME".to_owned();
    together.port.variables.insert(clock, 40.5);
    together.port.name("A light single");
    assert_eq!(together.next(), Heard::Clock(40.5));
    assert!(together.frame().aircraft.is_some());
}

#[test]
fn another_simulator_begins_with_nothing_of_the_one_before() {
    for orderly in [true, false] {
        let mut together = Together::met();
        together.port.name("A light single");
        assert!(together.frame().aircraft.is_some());
        together.port.start_again(orderly);
        assert_eq!(together.next(), Heard::Gone);
        assert_eq!(together.next(), Heard::Met);
        together.is_asked();
        assert_eq!(together.frame().aircraft, None);
    }
}

/// Something takes the calls and ends them without a word.
#[test]
fn nobody_is_told_of_a_connection_in_which_he_was_not_let_in() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut way = SimConnect::at(listener.local_addr().unwrap(), "Deck").unwrap();
    way.ask(wanted());
    let calls = std::thread::spawn(move || {
        for _ in 0..2 {
            drop(listener.accept().unwrap());
        }
    });
    let began = Instant::now();
    while !calls.is_finished() {
        assert!(began.elapsed() < LONG, "it does not call again");
        let Ok(heard) = way.next_blocking(PATIENCE);
        assert_eq!(heard, Heard::Nothing);
    }
}

#[test]
fn a_key_is_heard_with_the_value_that_came() {
    let mut together = Together::met();
    for (name, value) in [("AP_ALT_VAR_SET_ENGLISH", 5_500), ("HEADING_BUG_SET", 271)] {
        together.port.press(name, value);
        assert_eq!(together.next(), Heard::Key(Event { name, value }));
    }
    // Between two frames it stays there.
    together.port.send();
    together.port.press("HEADING_BUG_SET", 272);
    together.port.send();
    assert!(matches!(together.next(), Heard::Frame(_)));
    assert!(matches!(together.next(), Heard::Key(_)));
    assert!(matches!(together.next(), Heard::Frame(_)));
}

#[test]
fn an_event_is_sent_once_and_only_when_it_was_asked_for() {
    let mut together = Together::met();
    assert_eq!(together.way.send(TUNE), Ok(()));
    let other = Event {
        name: "AUTOPILOT_ON",
        value: 1,
    };
    assert_eq!(together.way.send(other), Err(NotSent));
    let began = Instant::now();
    while together.port.keys.is_empty() {
        assert!(began.elapsed() < LONG, "it never came");
        together.port.attend();
    }
    // Whatever is behind it would be there with the answer to this.
    assert_eq!(together.way.send(TUNE), Ok(()));
    while together.port.keys.len() < 2 {
        assert!(began.elapsed() < LONG, "it never came");
        together.port.attend();
    }
    let tuned = (TUNE.name.to_owned(), TUNE.value);
    assert_eq!(together.port.keys, [tuned.clone(), tuned]);
}

#[test]
fn an_event_without_a_simulator_is_not_kept_for_later() {
    let mut together = Together::met();
    together.port.start_again(true);
    assert_eq!(together.next(), Heard::Gone);
    assert_eq!(together.way.send(TUNE), Err(NotSent));
    assert_eq!(together.next(), Heard::Met);
    together.is_asked();
    together.frame();
    assert_eq!(together.port.keys, []);
    let mut unasked = SimConnect::at(together.port.address(), "Deck").unwrap();
    assert_eq!(unasked.send(TUNE), Err(NotSent));
}

#[test]
fn a_simulator_on_another_computer_is_refused_at_once() {
    let elsewhere = ([192, 0, 2, 1], 500).into();
    let refused = SimConnect::at(elsewhere, "Deck");
    assert!(matches!(refused, Err(Broken::Elsewhere { address }) if address == elsewhere));
}

/// Frames that were not read yet are inside.
#[test]
fn the_way_prints_nothing_of_what_was_told() {
    let mut together = Together::met();
    together.port.name("A light single");
    together.frame();
    together.port.send();
    let printed = format!("{:?}", together.way);
    assert!(printed.contains("is_met: true"), "{printed}");
    for told in ["2.5", "[", "single"] {
        assert!(!printed.contains(told), "{printed}");
    }
}
