// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! A made-up deck for the trial with a real browser. It writes what it hears, a line for each word.
#![allow(
    missing_docs,
    clippy::disallowed_macros,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]
use std::time::Duration;

use cockpit_link::{Control, Key, Part, Place, Ring, TwoRings, Way};
use cockpit_page::{Button, Deck, Display, Pages};
use cockpit_screen::Shows;

fn main() {
    let button = |control, way, label: &str| Button {
        place: Place::LEFT,
        part: Part { control, way },
        label: label.to_owned(),
    };
    let knob = Control::Knob(TwoRings::Altitude, Ring::Large);
    let display = |place, name: &str, buttons| Display {
        place,
        name: name.to_owned(),
        size: [600, 400],
        buttons,
    };
    let deck = Deck {
        name: "Trial deck".to_owned(),
        displays: vec![
            display(
                Place::LEFT,
                "Left",
                vec![
                    button(Control::Key(Key::Menu), Way::Press, "Menu"),
                    button(knob, Way::Turn, "Altitude"),
                ],
            ),
            display(Place::RIGHT, "Right", vec![]),
        ],
    };
    let pages = Pages::open(
        "127.0.0.1:4680".parse().unwrap(),
        deck,
        Some(glass_pairing::Code::new().unwrap()),
        || (),
    )
    .unwrap();
    println!("code {}", pages.code().unwrap().figures());
    // Left: a field whose colour changes with a white square that wanders. Right: blue.
    let mut rgba = vec![0_u8; 600 * 400 * 4];
    for step in 0_u64.. {
        let square = (step / 5) as usize % 50;
        for (index, pixel) in rgba.chunks_mut(4).enumerate() {
            let (x, y) = (index % 600, index / 600);
            let is_square = x / 10 == square && y / 10 == 3;
            pixel.copy_from_slice(if is_square {
                &[255, 255, 255, 0]
            } else {
                &[200, 30, 40, 0]
            });
        }
        pages.show(
            Place::LEFT,
            Some(Shows {
                number: step / 5,
                rgba: &rgba,
                steps: step,
                paused: false,
            }),
        );
        let blue = [20, 40, 220, 0].repeat(600 * 400);
        pages.show(
            Place::RIGHT,
            Some(Shows {
                number: 1,
                rgba: &blue,
                steps: step,
                paused: false,
            }),
        );
        for heard in pages.heard() {
            println!("heard {heard:?}");
        }
        println!(
            "lookers {} {}",
            pages.lookers(Place::LEFT),
            pages.lookers(Place::RIGHT)
        );
        std::thread::sleep(Duration::from_millis(33));
    }
}
