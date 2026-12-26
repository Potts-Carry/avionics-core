// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! What each end says first.

use avionics_base::memory::List;

use super::*;
use crate::{CockpitGreeting, DeckGreeting, Form, OPENING, Opening, Place, Player, Versions};

fn cockpit() -> CockpitGreeting {
    CockpitGreeting {
        place: Place::RIGHT,
        size: Some([1_024, 768]),
        form: Form::Png,
        run: Some(n(0x0102_0304_0506_0708)),
        plays_sound: true,
        simulator: label("sim"),
    }
}

fn deck() -> DeckGreeting {
    let places: &[Place] = &[Place::LEFT, Place::RIGHT, Place::AUDIO];
    DeckGreeting {
        player: Player::Here,
        deck: label("deck"),
        places: List::try_from(places).unwrap(),
    }
}

/// The two parts of a greeting, the second as long as the first says.
fn parts(greeting: &[u8]) -> (Opening, &[u8]) {
    let (opening, body) = greeting.split_first_chunk::<OPENING>().unwrap();
    let opening = Opening::read(*opening).unwrap();
    assert_eq!(opening.length(), body.len());
    (opening, body)
}

#[test]
fn the_greetings_keep_their_bytes() {
    let mut expected = b"avncklnk\x01\0\x01\0\x13\0".to_vec();
    expected.extend([1, 0, 4, 0, 3, 1, 8, 7, 6, 5, 4, 3, 2, 1, 1, 3]);
    expected.extend(b"sim");
    assert_eq!(cockpit().packet(Versions::OURS).as_bytes(), expected);

    let mut expected = b"avncklnk\x01\0\x01\0\x0a\0\x01\x04deck".to_vec();
    expected.extend([3, 0, 1, 16]);
    assert_eq!(deck().packet(Versions::OURS).as_bytes(), expected);
}

#[test]
fn a_greeting_is_understood() {
    let without = CockpitGreeting {
        place: Place::AUDIO,
        size: None,
        form: Form::Pixels,
        run: None,
        plays_sound: false,
        simulator: label("12345678901234567890123456789012"),
    };
    for greeting in [cockpit(), without] {
        let packet = greeting.packet(Versions::OURS);
        let (opening, body) = parts(packet.as_bytes());
        assert_eq!(opening.agree(Versions::OURS), Ok(1));
        assert_eq!(CockpitGreeting::read(body), Ok(greeting));
    }
    let all: Vec<Place> = (0..16).map(Place).collect();
    let largest = DeckGreeting {
        player: Player::Elsewhere,
        deck: label("12345678901234567890123456789012"),
        places: List::try_from(all.as_slice()).unwrap(),
    };
    for greeting in [deck(), largest] {
        let packet = greeting.packet(Versions::OURS);
        let (_, body) = parts(packet.as_bytes());
        assert_eq!(DeckGreeting::read(body), Ok(greeting));
    }
}

#[test]
fn both_ends_come_to_the_highest_version_in_common() {
    let versions = |lowest, highest| Versions::new(lowest, highest).unwrap();
    for (one, other, common) in [
        (versions(1, 1), versions(1, 1), Some(1)),
        (versions(1, 4), versions(2, 9), Some(4)),
        (versions(3, 5), versions(1, 3), Some(3)),
        (versions(1, 2), versions(3, 4), None),
    ] {
        let packet = cockpit().packet(other);
        let (opening, _) = parts(packet.as_bytes());
        let none = Fault::NoVersion { own: one, other };
        assert_eq!(opening.agree(one), common.ok_or(none));
        assert_eq!(other.common(one), common);
    }
    let none = Fault::NoVersion {
        own: versions(1, 2),
        other: versions(3, 4),
    };
    let said = "this end speaks versions 1 to 2, the other 3 to 4";
    assert_eq!(std::format!("{none}"), said);
    assert_eq!(Versions::new(0, 1), None);
    assert_eq!(Versions::new(2, 1), None);
}

#[test]
fn what_is_no_greeting_is_refused() {
    let packet = cockpit().packet(Versions::OURS);
    let (good, body) = packet.as_bytes().split_first_chunk().unwrap();
    let with = |at: usize, byte: u8| {
        let mut opening: [u8; OPENING] = *good;
        opening[at] = byte;
        Opening::read(opening)
    };
    assert_eq!(with(0, b'A'), Err(Fault::Foreign));
    assert!(matches!(with(8, 0), Err(Fault::Wrong(_))));
    assert!(matches!(with(8, 2), Err(Fault::Wrong(_))));
    // 256 bytes may follow, and no more.
    assert!(matches!(with(13, 1), Err(Fault::Wrong(_))));
    let mut most = *good;
    most[12..].copy_from_slice(&[0, 1]);
    assert_eq!(Opening::read(most).unwrap().length(), 256);

    let body_with = |at: usize, byte: u8| {
        let mut body = body.to_vec();
        body[at] = byte;
        CockpitGreeting::read(&body)
    };
    // A size of 4352 or 0 pixels, a name without an end or that is no text, no flag, no form.
    for (at, byte) in [(2, 17), (2, 0), (15, 4), (16, 255), (14, 2), (5, 2)] {
        assert!(matches!(body_with(at, byte), Err(Fault::Wrong(_))), "{at}");
    }
    for end in 0..body.len() {
        assert!(CockpitGreeting::read(&body[..end]).is_err(), "{end}");
    }
    let many = [&[0, 0, 17][..], &[0; 17]].concat();
    assert!(matches!(DeckGreeting::read(&many), Err(Fault::Wrong(_))));
}
