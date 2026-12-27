// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Fang Luo
//! The bytes of a greeting, which ends of other versions have to read.

use super::*;
use crate::wire::{self, Kind};

const CLOCK: Protocol = Protocol::new("clock", 0x0102);
const HEAD: &[u8] = b"GLASSLK2\x02\x02\x01\0\0\x05clock";

/// The greeting of a host with this tail.
fn with_tail(tail: &[u8]) -> Vec<u8> {
    let length = u32::try_from(tail.len()).unwrap().to_le_bytes();
    [HEAD, &length, tail].concat()
}

/// If one of these has to be changed, ends of two versions do not understand each other any
/// more, not even to say so.
#[test]
fn the_bytes_of_a_greeting_never_change() {
    let has = Greeting::has(CLOCK, "a host").unwrap();
    assert_eq!(has.bytes(), with_tail(b"\x01\0\x06\0a host"));
    let shows = Greeting::shows(CLOCK, &Pass::Nothing).unwrap();
    assert_eq!(shows.bytes(), b"GLASSLK2\x01\x02\x01\0\0\x05clock\0\0\0\0");
    assert_eq!(Greeting::looks().bytes(), b"GLASSLK2\0\0\0\0\0\0\0\0\0\0");
    for greeting in [has, shows, Greeting::looks()] {
        assert_eq!(Greeting::read(&greeting.bytes()).unwrap(), greeting);
    }

    let mut message = Vec::new();
    wire::write(&mut message, Kind::Hello, &[&[7; 258]]).unwrap();
    assert_eq!(message[..6], [2, 1, 0, 0, 1, 7]);
    message.clear();
    wire::write(&mut message, Kind::Welcome, &[]).unwrap();
    assert_eq!(message, [0, 0, 0, 0, 2]);
}

/// What lets a station in and what comes of it, in bytes.
#[test]
fn the_pass_and_the_answer_stand_in_the_tail() {
    const LETTERS: &str = "00112233445566778899aabbccddeeff";
    let token = Token::of(LETTERS).unwrap();
    let as_field = |kind: u8| [&[kind, 0, 32, 0], LETTERS.as_bytes()].concat();
    for (pass, tail) in [
        (Pass::Nothing, Vec::new()),
        (
            Pass::Code("012345".to_owned()),
            b"\x02\0\x06\x00012345".to_vec(),
        ),
        (Pass::Token(token.clone()), as_field(3)),
    ] {
        let shows = Greeting::shows(CLOCK, &pass).unwrap();
        assert!(shows.bytes().ends_with(&tail), "{pass:?}");
        assert_eq!(
            Greeting::read(&shows.bytes()).unwrap().pass().unwrap(),
            pass
        );
    }
    let has = || Greeting::has(CLOCK, "").unwrap();
    let admits = has().with(Ok(&token)).unwrap();
    assert!(admits.bytes().ends_with(&as_field(3)));
    assert_eq!(admits.admitted().unwrap(), token);
    for (refusal, body) in [
        (Refusal::NotPaired, [0, 0]),
        (Refusal::WrongCode, [1, 0]),
        (Refusal::Paused(60), [2, 60]),
        (Refusal::Closed, [3, 0]),
    ] {
        let refuses = has().with(Err(refusal)).unwrap();
        assert!(refuses.bytes().ends_with(&[4, 0, 2, 0, body[0], body[1]]));
        let said = refuses.admitted().unwrap_err().to_string();
        assert_eq!(said, refusal.error().to_string());
    }
    let silent = has().admitted().unwrap_err();
    assert!(matches!(silent, LinkError::Older), "{silent:?}");
}

#[test]
fn a_field_nobody_knows_is_passed_over() {
    let bytes = with_tail(b"\x09\x03\x02\0??\x01\0\x01\0a\x0a\x03\0\0");
    let greeting = Greeting::read(&bytes).unwrap();
    assert_eq!(greeting.host_name().unwrap(), "a");
    let silent = Greeting::read(&with_tail(b"\x09\x03\x02\0??")).unwrap();
    assert_eq!(silent.host_name().unwrap(), "");
}

#[test]
fn a_greeting_that_is_cut_or_goes_on_is_an_error() {
    let whole = Greeting::has(CLOCK, "a host").unwrap().bytes();
    for length in 0..whole.len() {
        assert!(Greeting::read(&whole[..length]).is_err(), "{length}");
    }
    let longer = [whole.as_slice(), &[0]].concat();
    assert!(Greeting::read(&longer).is_err());
}

/// The head is read all the same, so that the versions can be compared first.
#[test]
fn a_damaged_tail_is_an_error_of_its_own() {
    let damaged: [&[u8]; 4] = [
        b"\x01",
        b"\x01\0\x02\0a",
        b"\x01\0\x01\0a\x01\0\x01\0b",
        b"\x01\0\x01\0\xff",
    ];
    for tail in damaged {
        let greeting = Greeting::read(&with_tail(tail)).unwrap();
        assert_eq!(greeting.panel, CLOCK.spoken());
        assert!(greeting.host_name().is_err(), "{tail:?}");
    }
}

#[test]
fn only_one_that_looks_names_no_panel() {
    let of = |purpose, version: u8, name: &str| {
        let length = u8::try_from(name.len()).unwrap();
        let head = [purpose, version, 0, 0, 0, length];
        Greeting::read(&[MARK.as_slice(), &head, name.as_bytes(), &[0; 4]].concat())
    };
    assert!(of(0, 0, "").is_ok());
    assert!(of(0, 3, "clock").is_err());
    for purpose in [1, 2] {
        assert!(of(purpose, 3, "clock").is_ok());
        assert!(of(purpose, 0, "clock").is_err());
        assert!(of(purpose, 3, "").is_err());
    }
    assert!(of(3, 3, "clock").is_err(), "an unknown purpose");
}

#[test]
fn a_name_or_a_tail_has_a_greatest_length() {
    const LONG: &str = "0123456789012345678901234567890123456789012345678901234567890123";
    assert!(Greeting::shows(Protocol::new(LONG, 1), &Pass::Nothing).is_ok());
    const LONGER: &str = "01234567890123456789012345678901234567890123456789012345678901234";
    assert!(Greeting::shows(Protocol::new(LONGER, 1), &Pass::Nothing).is_err());
    let most = LONGEST_TAIL - 4;
    let longest = Greeting::has(Protocol::new(LONG, 1), &"a".repeat(most)).unwrap();
    assert_eq!(longest.bytes().len(), LONGEST);
    for length in [most + 1, 70_000] {
        assert!(Greeting::has(CLOCK, &"a".repeat(length)).is_err());
    }
}
