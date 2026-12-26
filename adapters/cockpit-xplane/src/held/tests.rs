// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What the deck takes it takes whole, and what it does not take stays X-Plane's.

use cockpit_link::{Control, Direction, Key};

use super::*;
use crate::Commands;

/// The place of a command among all, and itself.
fn find(place: Place, control: Key, does: Does) -> (usize, Command) {
    let commands = Commands::chosen(None, &[]).unwrap();
    let control = Control::Key(control);
    let mut all = commands.all().iter().enumerate();
    let found = all.find(|(_, command)| {
        (command.place, command.control, command.does) == (place, control, does)
    });
    let (index, command) = found.unwrap();
    (index, command.clone())
}

fn told(command: &Command, movement: Movement) -> Taken {
    Taken::Yes(Some(hand(command, movement)))
}

#[test]
fn a_key_is_taken_from_its_begin_to_its_end() {
    let (index, menu) = find(Place::LEFT, Key::Menu, Does::Press);
    let mut held = Held::default();
    assert_eq!(held.begin(index, &menu, |_| false), Taken::No);
    assert_eq!(held.go_on(index), Taken::No);
    assert_eq!(held.end(index, &menu), Taken::No);
    let left = |place| place == Place::LEFT;
    assert_eq!(held.begin(index, &menu, left), told(&menu, Movement::Press));
    assert_eq!(held.go_on(index), Taken::Yes(None));
    assert_eq!(held.go_on(index + 1), Taken::No);
    assert_eq!(held.end(index, &menu), told(&menu, Movement::Release));
    assert_eq!(held, Held::default());
}

#[test]
fn a_key_that_two_inputs_press_is_let_go_with_the_last() {
    let (index, menu) = find(Place::LEFT, Key::Menu, Does::Press);
    let mut held = Held::default();
    let pressed = told(&menu, Movement::Press);
    assert_eq!(held.begin(index, &menu, |_| true), pressed);
    // The display has gone dark, and still the command is the deck's.
    assert_eq!(held.begin(index, &menu, |_| false), Taken::Yes(None));
    assert_eq!(held.end(index, &menu), Taken::Yes(None));
    assert_eq!(held.end(index, &menu), told(&menu, Movement::Release));
    assert_eq!(held.end(index, &menu), Taken::No);
}

#[test]
fn a_knob_turns_with_every_begin_and_is_never_let_go() {
    let (index, knob) = find(Place::RIGHT, Key::Heading, Does::Turn(-1));
    let mut held = Held::default();
    let turned = told(&knob, Movement::Turn(-1));
    for _ in 0..2 {
        assert_eq!(held.begin(index, &knob, |_| true), turned);
    }
    for _ in 0..2 {
        assert_eq!(held.end(index, &knob), Taken::Yes(None));
    }
    assert_eq!(held, Held::default());
}

#[test]
fn a_stick_is_pushed_and_let_go() {
    let side = Direction::DownLeft;
    let (index, stick) = find(Place::LEFT, Key::Stick, Does::Tilt(side));
    let mut held = Held::default();
    let pushed = told(&stick, Movement::Tilt(side));
    assert_eq!(held.begin(index, &stick, |_| true), pushed);
    assert_eq!(held.end(index, &stick), told(&stick, Movement::Release));
}

#[test]
fn a_key_belongs_to_its_own_display_and_one_of_the_autopilot_to_any() {
    let mut held = Held::default();
    let left = |place| place == Place::LEFT;
    let (index, menu) = find(Place::RIGHT, Key::Menu, Does::Press);
    assert_eq!(held.begin(index, &menu, left), Taken::No);
    for (place, key) in [
        (Place::RIGHT, Key::HeadingMode),
        (Place::RIGHT, Key::YawDamper),
        (Place::AUDIO, Key::Backup),
    ] {
        let (index, command) = find(place, key, Does::Press);
        assert_eq!(held.begin(index, &command, |_| false), Taken::No);
        let pressed = told(&command, Movement::Press);
        assert_eq!(held.begin(index, &command, left), pressed);
    }
}
