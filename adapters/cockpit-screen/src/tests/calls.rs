// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A single screen that called several times while the deck was held up.
//!
//! It gives up a call that is not answered and calls again. All its calls wait for the deck, which
//! then attends to them together, each in a thread of its own and so in any order.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use cockpit_link::Versions;

use super::*;

/// The deck's way in, which lets nobody in by itself.
struct Held {
    listener: TcpListener,
    server: Server,
    calls: u64,
}

impl Held {
    fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        Self {
            listener,
            server: server(),
            calls: 0,
        }
    }

    /// What a screen sends that waits for an answer.
    fn call(&self) -> TcpStream {
        let mut stream = TcpStream::connect(self.listener.local_addr().unwrap()).unwrap();
        let greeting = greeting(Place::LEFT, 7).packet(Versions::OURS);
        stream.write_all(greeting.as_bytes()).unwrap();
        stream
    }

    /// The next call in the order in which they were made, if there is one.
    fn next(&mut self) -> Option<(TcpStream, u64)> {
        let (stream, _) = self.listener.accept().ok()?;
        self.calls += 1;
        Some((stream, self.calls))
    }

    fn wait_for_next(&mut self) -> (TcpStream, u64) {
        let mut next = None;
        wait("a call", || {
            next = self.next();
            next.is_some()
        });
        next.unwrap()
    }

    /// Lets the screen in whose call this is.
    fn let_in(&self, (stream, call): (TcpStream, u64)) {
        let _earlier = self.server.heard();
        self.server.take(stream, call);
        heard_until(&self.server, |heard| matches!(heard, Heard::Arrived(_)));
    }

    /// Lets the screen in again whenever it calls, until both ends have the link or it calls no more.
    fn until_linked(&mut self, screen: &Screen) {
        wait("the link", || {
            if let Some(next) = self.next() {
                self.let_in(next);
            }
            // The screen may take a while to see that it has none any more.
            let is_linked = self.server.cockpit(Place::LEFT).is_some() && screen.is_linked();
            is_linked || screen.has_given_way()
        });
    }
}

/// All orders of four.
fn orders() -> Vec<[usize; 4]> {
    let mut orders = Vec::new();
    for number in 0..256 {
        let order = [0, 2, 4, 6].map(|shift| number >> shift & 3);
        if (0..4).all(|call| order.contains(&call)) {
            orders.push(order);
        }
    }
    orders
}

/// What was before the living call.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Before {
    /// Calls that the screen gave up before the deck looked at them.
    Unread,
    /// Calls that the deck has greeted, and that the screen gives up before they are let in.
    Greeted,
    /// The same, and the deck holds the link of a plugin that was unloaded.
    Reloaded,
}

/// Three calls that were given up and the living one are let in as `order` says.
fn comes_back(order: [usize; 4], before: Before) {
    let mut held = Held::new();
    let unloaded = (before == Before::Reloaded).then(|| {
        let link = held.call();
        let (stream, call) = held.wait_for_next();
        held.server.take(stream, call);
        wait("the link before", || {
            held.server.cockpit(Place::LEFT).is_some()
        });
        link
    });
    let mut given_up = [0; 3].map(|_| Some(held.call()));
    if before == Before::Unread {
        given_up = [None, None, None];
    }
    let address = held.listener.local_addr().unwrap();
    let screen = Screen::open(address, greeting(Place::LEFT, 7)).unwrap();
    let mut calls = [0; 4].map(|_| Some(held.wait_for_next()));
    let mut deck_greeting = deck(&PLACES).packet(Versions::OURS).as_bytes().to_vec();
    for which in order {
        let (stream, call) = calls[which].take().unwrap();
        if which == 3 {
            held.let_in((stream, call));
        } else {
            let thread = held.server.take(stream, call);
            if let Some(mut dead) = given_up[which].take() {
                dead.read_exact(&mut deck_greeting).unwrap();
            }
            // Nobody is at its other end now, so it is over by itself.
            thread.join().unwrap();
        }
        if calls[3].is_none() {
            held.until_linked(&screen);
        }
    }
    assert!(!screen.has_given_way(), "{order:?} {before:?}: for good");
    assert!(screen.is_linked());
    // It did not even lose its link in between.
    assert!(screen.take_news().is_none(), "{order:?} {before:?}");
    assert!(held.server.cockpit(Place::LEFT).is_some());
    let heard = held.server.heard();
    let is_refused = |heard: &Heard| matches!(heard, Heard::Refused { .. });
    assert!(!heard.iter().any(is_refused), "{heard:?}: that is no news");
    drop(unloaded);
}

#[test]
fn a_single_screen_comes_back_in_whatever_order_its_calls_are_let_in() {
    let orders = orders();
    assert_eq!(orders.len(), 24);
    for order in orders {
        for before in [Before::Unread, Before::Greeted, Before::Reloaded] {
            comes_back(order, before);
        }
    }
}
