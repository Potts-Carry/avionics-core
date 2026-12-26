// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! Both ends together, over a real socket.

mod calls;
mod lending;
mod links;
mod parts;
mod pictures;
mod yokes;

use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use avionics_base::memory::{List, Name};
use cockpit_link::{CockpitGreeting, DeckGreeting, Form, Place, Player};

use crate::{Glass, Heard, Image, Screen, Server, Shows};

const SIZE: [u16; 2] = [4, 2];
const BYTES: usize = 32;
const PLACES: [Place; 3] = [Place::LEFT, Place::RIGHT, Place::AUDIO];

/// Waits for `done`, and fails with `what` when it does not come.
fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "{what} does not come");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn server() -> Server {
    Server::listen("127.0.0.1:0".parse().unwrap(), deck(&PLACES), || {}).unwrap()
}

fn list<T: Copy, const N: usize>(items: &[T]) -> List<T, N> {
    let mut list = List::new();
    for item in items {
        list.push(*item).unwrap();
    }
    list
}

fn deck(places: &[Place]) -> DeckGreeting {
    DeckGreeting {
        player: Player::Here,
        deck: Name::new("a deck").unwrap(),
        places: list(places),
    }
}

fn greeting(place: Place, run: u64) -> CockpitGreeting {
    CockpitGreeting {
        place,
        size: Some(SIZE),
        form: Form::Pixels,
        run: NonZeroU64::new(run),
        plays_sound: false,
        simulator: Name::new("a simulator").unwrap(),
    }
}

fn screen(server: &Server, place: Place, run: u64) -> Screen {
    Screen::open(server.address(), greeting(place, run)).unwrap()
}

/// A picture of one shade, after so many steps.
const fn shows(number: u64, rgba: &[u8], steps: u64) -> Option<Shows<'_>> {
    Some(Shows {
        number,
        rgba,
        steps,
        paused: false,
    })
}

/// The next picture on `screen`, while `show` goes on.
fn next_picture(screen: &Screen, mut show: impl FnMut()) -> Image {
    let mut found = None;
    wait("a picture", || {
        show();
        if let Glass::New(image) = screen.look() {
            found = Some(image);
        }
        found.is_some()
    });
    found.unwrap()
}

/// All that `server` hears until it has heard what `is_last` takes.
fn heard_until(server: &Server, is_last: impl Fn(&Heard) -> bool) -> Vec<Heard> {
    let mut heard = Vec::new();
    wait("what is to be heard", || {
        heard.extend(server.heard());
        heard.iter().any(&is_last)
    });
    heard
}
