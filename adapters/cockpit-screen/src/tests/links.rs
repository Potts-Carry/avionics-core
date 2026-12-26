// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Who is let in, what is heard of it, and how a link ends.

use std::io::{Read, Write};
use std::net::TcpStream;

use cockpit_link::{
    Control, Fault, FromCockpit, FromDeck, Hand, Key, Movement, Phase, Power, Reason, Versions,
};

use super::*;
use crate::CockpitError;

const fn arrived(heard: &Heard) -> bool {
    matches!(heard, Heard::Arrived(_))
}

fn closed(screen: &Screen, reason: Reason) {
    wait(
        "why the link is closed",
        || matches!(screen.take_news(), Some(CockpitError::Closed(why)) if why == reason),
    );
}

#[test]
fn another_run_is_refused_while_the_first_speaks() {
    let server = server();
    let first = screen(&server, Place::LEFT, 7);
    heard_until(&server, arrived);
    let other = screen(&server, Place::RIGHT, 8);
    closed(&other, Reason::OtherRun);
    closed(&other, Reason::OtherRun);
    let refused = Heard::Refused {
        greeting: greeting(Place::RIGHT, 8),
        reason: Reason::OtherRun,
    };
    // It called twice at least, and is told of once.
    assert_eq!(server.heard(), [refused]);
    assert!(first.is_linked());
    drop(first);
    let heard = heard_until(&server, arrived);
    let arrived = Heard::Arrived(greeting(Place::RIGHT, 8));
    assert_eq!(heard, [Heard::Left(Place::LEFT), arrived]);
}

#[test]
fn a_new_link_of_the_same_run_takes_over() {
    let mut server = server();
    let old = screen(&server, Place::LEFT, 7);
    next_picture(&old, || server.show(Place::LEFT, shows(1, &[1; BYTES], 1)));
    heard_until(&server, arrived);
    let new = screen(&server, Place::LEFT, 7);
    let heard = heard_until(&server, arrived);
    let arrived = Heard::Arrived(greeting(Place::LEFT, 7));
    assert_eq!(heard, [Heard::Left(Place::LEFT), arrived]);
    closed(&old, Reason::Replaced);
    drop(old);
    // It gets the picture that was sent to the one before, and over the link that it has.
    next_picture(&new, || server.show(Place::LEFT, shows(1, &[1; BYTES], 1)));
    assert_eq!(server.heard(), []);
}

#[test]
fn two_screens_of_one_place_do_not_throw_each_other_out_for_ever() {
    let server = server();
    let screens = [7, 7].map(|run| screen(&server, Place::LEFT, run));
    let mut arrivals = 0;
    // Far longer than the time between two calls.
    let calm = Duration::from_secs(4);
    let mut since = Instant::now();
    wait("an end of it", || {
        let new = server.heard().iter().filter(|heard| arrived(heard)).count();
        if new > 0 {
            (arrivals, since) = (arrivals + new, Instant::now());
        }
        since.elapsed() > calm
    });
    assert!((2..=4).contains(&arrivals), "{arrivals}");
    let linked = screens.iter().filter(|screen| screen.is_linked()).count();
    assert_eq!(linked, 1);
    // Only the one without a link says that it is for good.
    assert!(
        screens
            .iter()
            .all(|screen| screen.is_linked() != screen.has_given_way())
    );
    assert!(server.cockpit(Place::LEFT).is_some());
}

#[test]
fn a_run_that_nobody_knows_is_let_in() {
    let server = server();
    let known = screen(&server, Place::LEFT, 7);
    heard_until(&server, arrived);
    let unknown = screen(&server, Place::RIGHT, 0);
    heard_until(&server, arrived);
    assert_eq!(server.cockpit(Place::RIGHT).unwrap().run, None);
    // The server knows of a link a moment before the screen does.
    wait("both links", || known.is_linked() && unknown.is_linked());
}

#[test]
fn a_place_that_the_deck_has_not_is_refused() {
    let server = server();
    let screen = screen(&server, Place::YOKE, 7);
    closed(&screen, Reason::NoSuchPlace);
    assert_eq!(server.cockpit(Place::YOKE), None);
}

#[test]
fn what_the_crew_does_is_heard_in_order() {
    let server = server();
    let screen = screen(&server, Place::LEFT, 7);
    heard_until(&server, arrived);
    let hand = |movement| {
        FromCockpit::Hand(Hand {
            place: Place::LEFT,
            control: Control::Key(Key::Enter),
            movement,
        })
    };
    let touch = FromCockpit::Touch {
        finger: 0,
        phase: Phase::Down,
        at: [1.5, 0.5],
    };
    wait("the link", || screen.is_linked());
    let done = [hand(Movement::Press), hand(Movement::Release), touch];
    for said in done {
        screen.tell(said);
    }
    drop(screen);
    let heard = heard_until(&server, |heard| *heard == Heard::Left(Place::LEFT));
    let mut expected = done.map(|said| Heard::Said(Place::LEFT, said)).to_vec();
    expected.push(Heard::Left(Place::LEFT));
    assert_eq!(heard, expected);
}

#[test]
fn what_holds_is_told_again_when_the_deck_comes_back() {
    let first = server();
    let address = first.address();
    let screen = screen(&first, Place::LEFT, 7);
    heard_until(&first, arrived);
    screen.tell(FromCockpit::Power(Power::Volts(28.0)));
    screen.tell(FromCockpit::Paused(true));
    let knows = |server: &Server| {
        let known = server.cockpit(Place::LEFT);
        known.is_some_and(|known| known.power == Power::Volts(28.0) && known.paused)
    };
    wait("the power", || knows(&first));
    drop(first);
    closed(&screen, Reason::Ends);
    assert_eq!(screen.look(), Glass::Dark);
    let mut second = None;
    wait("the address", || {
        second = Server::listen(address, deck(&[Place::LEFT]), || {}).ok();
        second.is_some()
    });
    wait("the power once more", || knows(second.as_ref().unwrap()));
}

#[test]
fn what_is_told_before_there_is_a_deck_holds() {
    let address = server().address();
    let screen = Screen::open(address, greeting(Place::LEFT, 7)).unwrap();
    wait("word that nobody is there", || screen.take_news().is_some());
    screen.tell(FromCockpit::Brightness(0.5));
    let mut server = None;
    wait("the address", || {
        server = Server::listen(address, deck(&[Place::LEFT]), || {}).ok();
        server.is_some()
    });
    wait("the brightness", || {
        let known = server.as_ref().unwrap().cockpit(Place::LEFT);
        known.is_some_and(|known| known.brightness == Some(0.5))
    });
}

#[test]
fn a_stranger_is_told_of_and_changes_nothing() {
    let server = server();
    let screen = screen(&server, Place::LEFT, 7);
    heard_until(&server, arrived);
    let mut stranger = TcpStream::connect(server.address()).unwrap();
    stranger.write_all(&[b'x'; 64]).unwrap();
    let heard = heard_until(&server, |heard| matches!(heard, Heard::Unfit(_)));
    assert_eq!(heard, [Heard::Unfit(Fault::Foreign)]);
    // One of us that then says what cannot be is told why its link ends.
    let mut stream = TcpStream::connect(server.address()).unwrap();
    let ours = greeting(Place::RIGHT, 7).packet(Versions::OURS);
    stream.write_all(ours.as_bytes()).unwrap();
    heard_until(&server, arrived);
    stream.write_all(&[200, 1, 0, 0, 0, 0]).unwrap();
    let mut said = Vec::new();
    stream.read_to_end(&mut said).unwrap();
    let farewell = FromDeck::Closing(Reason::Fault).packet();
    assert!(said.ends_with(farewell.as_bytes()));
    drop(stream);
    let heard = heard_until(&server, |heard| matches!(heard, Heard::Unfit(_)));
    let unknown = Heard::Unfit(Fault::Unknown { kind: 200 });
    assert_eq!(heard, [Heard::Left(Place::RIGHT), unknown]);
    assert!(screen.is_linked());
}

#[test]
fn nobody_can_call_from_outside() {
    let outside = Server::listen("0.0.0.0:0".parse().unwrap(), deck(&[]), || {});
    assert!(matches!(outside, Err(CockpitError::NotLocal(_))));
}
