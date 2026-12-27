// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What a page is told of the deck.

use std::fmt::Write as _;

use cockpit_link::{Hand, Movement, Part, Place, Way};

/// A deck, as its page shows it.
#[derive(Debug, Clone)]
pub struct Deck {
    /// Its name, above the pictures.
    pub name: String,
    /// The displays that can be chosen on the page, the one that is shown at first in front.
    pub displays: Vec<Display>,
}

/// A display of the deck.
#[derive(Debug, Clone)]
pub struct Display {
    /// Which one it is.
    pub place: Place,
    /// Its name on the page.
    pub name: String,
    /// The size of its pictures in pixels, across and down.
    pub size: [u16; 2],
    /// The keys and knobs below the picture. A page can move no others.
    pub buttons: Vec<Button>,
}

/// A key on the page, or one way to move a knob.
#[derive(Debug, Clone)]
pub struct Button {
    /// Where the control is built in. It need not be the place of the display.
    pub place: Place,
    /// The control, and how it is moved.
    pub part: Part,
    /// What is written on it.
    pub label: String,
}

impl Deck {
    pub(crate) fn display(&self, place: Place) -> Option<&Display> {
        self.displays.iter().find(|display| display.place == place)
    }

    /// The same for the page, one line for each thing with its name at the end.
    pub(crate) fn lines(&self) -> String {
        let mut lines = format!("deck {}\n", clean(&self.name));
        // Writing into memory does not fail.
        for display in &self.displays {
            let (place, [across, down]) = (display.place.0, display.size);
            let name = clean(&display.name);
            writeln!(lines, "display {place} {across} {down} {name}").ok();
            for button in &display.buttons {
                let (at, control) = (button.place.0, button.part.control.number());
                let label = clean(&button.label);
                let way = match button.part.way {
                    Way::Press => "press 0".to_owned(),
                    Way::Turn => "turn 0".to_owned(),
                    Way::Tilt(side) => format!("tilt {}", side as u8),
                };
                writeln!(lines, "button {at} {control} {way} {label}").ok();
            }
        }
        lines
    }
}

impl Display {
    /// Whether a hand on the page of this display can do this.
    pub(crate) fn has(&self, hand: &Hand) -> bool {
        self.buttons.iter().any(|button| {
            let fits = match (hand.movement, button.part.way) {
                (Movement::Press | Movement::Held, Way::Press)
                | (Movement::Release, Way::Press | Way::Tilt(_))
                | (Movement::Turn(_), Way::Turn) => true,
                (Movement::Tilt(to), Way::Tilt(side)) => to == side,
                _ => false,
            };
            fits && button.place == hand.place && button.part.control == hand.control
        })
    }
}

/// A name on a line of its own.
fn clean(name: &str) -> String {
    name.replace(char::is_control, " ")
}
