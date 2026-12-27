// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A deck and its browsers, over sockets of this computer.

mod browser;
mod letting_in;
mod script;
mod showing;
mod working;

use std::time::{Duration, Instant};

use cockpit_link::{Control, Key, Part, Place, Ring, TwoRings, Way};
use cockpit_screen::Shows;
use glass_pairing::Code;

use crate::{Button, Deck, Display, Pages};

const LEFT: Place = Place::LEFT;
const RIGHT: Place = Place::RIGHT;
const SIZE: [u16; 2] = [40, 30];
const BYTES: usize = 40 * 30 * 4;

fn button(place: Place, control: Control, way: Way, label: &str) -> Button {
    Button {
        place,
        part: Part { control, way },
        label: label.to_owned(),
    }
}

/// A made-up deck with two displays.
fn deck() -> Deck {
    let altitude = Control::Knob(TwoRings::Altitude, Ring::Large);
    let display = |place, name: &str, buttons| Display {
        place,
        name: name.to_owned(),
        size: SIZE,
        buttons,
    };
    let buttons = vec![
        button(LEFT, Control::Key(Key::Menu), Way::Press, "Menu"),
        button(LEFT, altitude, Way::Turn, "Altitude"),
    ];
    Deck {
        name: "A deck\nfor tests".to_owned(),
        displays: vec![
            display(LEFT, "Left display", buttons),
            display(RIGHT, "Right display", Vec::new()),
        ],
    }
}

fn pages() -> Pages {
    let code = Some(Code::new().unwrap());
    Pages::open("127.0.0.1:0".parse().unwrap(), deck(), code, || ()).unwrap()
}

/// The code that the deck shows.
fn code(pages: &Pages) -> String {
    pages.code().unwrap().figures()
}

/// Six figures that are not the code.
fn wrong(pages: &Pages) -> String {
    let wrong = if code(pages) == "000000" {
        "111111"
    } else {
        "000000"
    };
    wrong.to_owned()
}

fn shows(rgba: &[u8], number: u64) -> Option<Shows<'_>> {
    Some(Shows {
        number,
        rgba,
        steps: number,
        paused: false,
    })
}

/// Waits until something is so.
fn until(what: &str, is_so: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !is_so() {
        assert!(Instant::now() < end, "{what} did not come");
        std::thread::sleep(Duration::from_millis(5));
    }
}
