// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a deck asks of the transponder.

use std::net::UdpSocket;
use std::time::Instant;

use avionics_base::readings::{Unit, UnitKind};
use avionics_base::time::Time;
use avionics_base::transponder::{Code, Mode, Squawk};

use super::installation;
use super::tuning::{started, until};
use crate::{Installation, LATE, Sensors, Simulation, SquawkError, StandIn, StandInError, wire};

const CODE: &str = "sim/cockpit2/radios/actuators/transponder_code";
const MODE: &str = "sim/cockpit2/radios/actuators/transponder_mode";
const IDENTIFY: &str = "sim/transponder/transponder_ident";
const REPLAY: &str = "sim/time/is_in_replay";

const TRANSPONDER: Unit = Unit {
    kind: UnitKind::Transponder,
    number: 1,
};

/// All that can be asked, at once.
fn everything() -> Squawk {
    Squawk {
        code: Code::from_digits([0, 4, 2, 1]),
        mode: Some(Mode::Altitude),
        ident: true,
        ..Squawk::nothing(TRANSPONDER)
    }
}

#[test]
fn a_transponder_is_set_and_says_so() {
    let mut both = started(installation());
    until(Simulation::Flies, &mut both);
    let (mut stand_in, mut xplane) = both;
    stand_in.set(MODE, 1.0);
    let done = xplane.squawk(&everything(), Instant::now());
    assert_eq!(done, Ok(()));
    stand_in.take().unwrap();
    let written = [(CODE.to_owned(), 421.0), (MODE.to_owned(), 3.0)];
    assert_eq!(stand_in.written, written);
    assert_eq!(stand_in.commands, [IDENTIFY]);

    stand_in.fly(0.02);
    stand_in.send().unwrap();
    let turn = xplane.turn_blocking(Instant::now()).unwrap();
    let at = Time::from_micros(5_000_000);
    let sensed = Sensors::new(installation()).sense_at(&turn.record.unwrap(), at);
    let says = sensed.readings().transponders[0].read_at(at);
    assert_eq!(says.code.known(), Code::new(0o0421));
    assert_eq!(says.mode.known(), Some(Mode::Altitude));
    // Turns of the link write nothing by themselves, and the press is not run again.
    stand_in.take().unwrap();
    assert_eq!((stand_in.written.len(), stand_in.commands.len()), (2, 1));
}

#[test]
fn only_what_is_asked_is_written() {
    let mut both = started(installation());
    until(Simulation::Flies, &mut both);
    let (mut stand_in, mut xplane) = both;
    let nothing = Squawk::nothing(TRANSPONDER);
    let mode = |mode| Squawk {
        mode: Some(mode),
        ..nothing
    };
    for (asked, written, commands) in [
        (nothing, None, 0),
        (mode(Mode::Standby), Some((MODE, 1.0)), 0),
        (mode(Mode::On), Some((MODE, 2.0)), 0),
        (mode(Mode::Altitude), Some((MODE, 3.0)), 0),
        (
            Squawk {
                code: Some(Code::VISUAL),
                ..nothing
            },
            Some((CODE, 1_200.0)),
            0,
        ),
        (
            Squawk {
                ident: true,
                ..nothing
            },
            None,
            1,
        ),
    ] {
        stand_in.written.clear();
        stand_in.commands.clear();
        assert_eq!(xplane.squawk(&asked, Instant::now()), Ok(()));
        stand_in.take().unwrap();
        let written: Vec<_> = written
            .into_iter()
            .map(|(path, value)| (path.to_owned(), value))
            .collect();
        assert_eq!(stand_in.written, written, "{asked:?}");
        assert_eq!(stand_in.commands.len(), commands, "{asked:?}");
    }
}

#[test]
fn another_transponder_or_none_is_refused_whole() {
    let without = Installation {
        transponder: false,
        ..installation()
    };
    let radio = Unit {
        kind: UnitKind::Com,
        number: 1,
    };
    let second = Unit {
        number: 2,
        ..TRANSPONDER
    };
    for (fitted, transponder) in [
        (without, TRANSPONDER),
        (installation(), radio),
        (installation(), second),
    ] {
        let mut both = started(fitted);
        until(Simulation::Flies, &mut both);
        let (mut stand_in, mut xplane) = both;
        let asked = Squawk {
            transponder,
            ..everything()
        };
        let done = xplane.squawk(&asked, Instant::now());
        assert_eq!(done, Err(SquawkError::NoTransponder), "{transponder:?}");
        stand_in.take().unwrap();
        assert!(stand_in.written.is_empty() && stand_in.commands.is_empty());
    }
}

#[test]
fn nothing_is_asked_while_x_plane_does_not_fly() {
    let refused = Err(SquawkError::NoFlight);
    let mut both = started(installation());
    let now = Instant::now();
    assert_eq!(both.1.squawk(&everything(), now), refused, "never heard");
    until(Simulation::Flies, &mut both);
    let late = Instant::now() + LATE * 2;
    assert_eq!(both.1.squawk(&everything(), late), refused, "silent since");
    both.0.set(REPLAY, 1.0);
    until(Simulation::Replays, &mut both);
    let now = Instant::now();
    assert_eq!(both.1.squawk(&everything(), now), refused, "it is past");
    both.0.set(REPLAY, 0.0);
    both.0.set("sim/time/paused", 1.0);
    until(Simulation::Paused, &mut both);
    assert!(both.0.written.is_empty() && both.0.commands.is_empty());
    let paused = both.1.squawk(&everything(), Instant::now());
    assert_eq!(paused, Ok(()), "a pilot sets it in a pause too");
}

/// So a program that writes or runs anything else is found out by its tests.
#[test]
fn the_stand_in_lets_nothing_else_of_it_be_changed() {
    let mut stand_in = StandIn::start().unwrap();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let fails = "sim/operation/failures/rel_xpndr";
    let quits = "sim/operation/quit";
    for (path, datagram) in [
        (fails, wire::write(fails, 6.0)),
        (IDENTIFY, wire::write(IDENTIFY, 1.0)),
        (quits, wire::command(quits)),
        (CODE, wire::command(CODE)),
    ] {
        socket.send_to(&datagram, stand_in.address()).unwrap();
        let refused = stand_in.take();
        assert!(matches!(refused, Err(StandInError::NotWritten { path: its }) if its == path));
    }
    assert!(stand_in.written.is_empty() && stand_in.commands.is_empty());
}
