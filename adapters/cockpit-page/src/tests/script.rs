// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The page's script has numbers of the link in it. They are those of the crate that has the bytes.

use std::num::NonZeroU64;

use cockpit_link::{FromCockpit, FromDeck, Hand, MARK, Movement, OPENING, Phase, Reason};

use super::*;

const SCRIPT: &str = include_str!("../page.js");

/// The number that the script gives to a name.
fn number(name: &str) -> u8 {
    let begin = format!("{name} = ");
    let mut found = SCRIPT
        .lines()
        .filter(|line| line.trim().starts_with("const "));
    let rest = found.find_map(|line| {
        let at = line.match_indices(&begin).map(|(at, _)| at);
        let mut whole = at.filter(|at| line[..*at].ends_with([' ', ',']));
        whole.next().and_then(|at| line.get(at + begin.len()..))
    });
    let rest = rest.unwrap_or_else(|| panic!("{name} is not in the script"));
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().unwrap()
}

#[test]
fn the_script_has_the_numbers_of_the_link() {
    let one = NonZeroU64::MIN;
    let at = [0.0, 0.0];
    let hand = |movement| {
        FromCockpit::Hand(Hand {
            place: LEFT,
            control: Control::Key(Key::Menu),
            movement,
        })
    };
    let touch = |phase| FromCockpit::Touch {
        finger: 0,
        phase,
        at,
    };
    let up = Movement::Tilt(cockpit_link::Direction::Up);
    for (name, word) in [
        ("HERE", FromCockpit::Here),
        ("SHOWN", FromCockpit::Shown(one)),
        ("WHOLE", FromCockpit::WantsWhole),
        ("HAND", hand(Movement::Press)),
        ("TOUCH", touch(Phase::Down)),
        ("WHEEL", FromCockpit::Wheel { at, rows: 0.0 }),
        ("CLOSING", FromCockpit::Closing(Reason::Ends)),
    ] {
        assert_eq!(number(name), word.packet().as_bytes()[0], "{name}");
    }
    let picture = cockpit_link::Picture::whole(one, SIZE).unwrap();
    for (name, word) in [
        ("PICTURE", FromDeck::Picture(picture)),
        ("SAME", FromDeck::Same(one)),
        ("PAUSED", FromDeck::Paused(one)),
        ("DARK", FromDeck::Dark),
    ] {
        assert_eq!(number(name), word.packet().as_bytes()[0], "{name}");
    }
    // The place, two bytes of the control, then how it is moved.
    for (name, movement) in [
        ("PRESS", Movement::Press),
        ("RELEASE", Movement::Release),
        ("TURN", Movement::Turn(1)),
        ("TILT", up),
    ] {
        let packet = hand(movement).packet();
        assert_eq!(
            number(name),
            packet.as_bytes()[cockpit_link::HEAD + 3],
            "{name}"
        );
    }
    for (name, phase) in [
        ("DOWN", Phase::Down),
        ("MOVED", Phase::Moved),
        ("UP", Phase::Up),
        ("CANCELLED", Phase::Cancelled),
    ] {
        let packet = touch(phase).packet();
        assert_eq!(
            number(name),
            packet.as_bytes()[cockpit_link::HEAD + 1],
            "{name}"
        );
    }
    assert_eq!(usize::from(number("HEAD")), cockpit_link::HEAD);
    assert_eq!(usize::from(number("OPENING")), OPENING);
    assert_eq!(number("FINGERS"), crate::hands::FINGERS);
    let fields = FromDeck::Picture(picture).packet().as_bytes().len() - cockpit_link::HEAD;
    assert_eq!(usize::from(number("FIELDS")), fields);
    let mark = std::str::from_utf8(&MARK).unwrap();
    assert!(SCRIPT.contains(&format!("MARK = \"{mark}\"")));
    let stale = cockpit_screen::STALE.as_millis();
    assert!(SCRIPT.contains(&format!("STALE = {stale};")));
}

#[test]
fn the_script_puts_no_token_in_an_address_or_a_log() {
    for line in SCRIPT.lines().filter(|line| line.contains("token")) {
        for place in ["ws://", "location", "console", "cookie", "localStorage"] {
            assert!(!line.contains(place), "{line}");
        }
    }
}
